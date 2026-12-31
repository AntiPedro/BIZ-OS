//! Per-slot page tables. Only the upper, supervisor-only half is shared.
use crate::memory::{Frames, PAGE};
use core::arch::{asm, global_asm};

pub const SPACE_PAGES: usize = 7;
const DATA: usize = CODE + 4096;
const CODE: usize = 0x400000;
const TOP: usize = CODE + 4 * 4096;
const NX: u64 = 1 << 63;
const ADDRESS: u64 = 0x000f_ffff_ffff_f000;
#[derive(Clone, Copy)]
pub struct Space {
    root: u64,
    code: u64,
    stack: u64,
    offset: u64,
    data_entry: u64,
    private: u64,
    zero: u64,
}

pub fn root() -> u64 {
    let value: u64;
    // SAFETY: read the active four-level root in kernel mode.
    unsafe {
        asm!("mov {}, cr3",out(reg)value);
    }
    value
}

impl Space {
    pub const EMPTY: Self = Self {
        root: 0,
        code: 0,
        stack: 0,
        offset: 0,
        data_entry: 0,
        private: 0,
        zero: 0,
    };
    pub fn reserve(frames: &mut Frames, kernel: u64, zero: u64) -> Self {
        let offset = frames.offset;
        let mut take = || frames.take().expect("user slot frames").address();
        let [pml4, pdpt, pd, pt, code, stack, private]: [u64; SPACE_PAGES] =
            core::array::from_fn(|_| take());
        let page = |p: u64| (offset + p) as *mut u64;
        // SAFETY: seven distinct owned frames in the Limine direct map. The new
        // root is inactive. User pages are not global. Only the immutable zero page is shared.
        unsafe {
            for p in [pml4, pdpt, pd, pt] {
                page(p).write_bytes(0, 512);
            }
            for n in 256..512 {
                let entry = page(kernel & ADDRESS).add(n).read_volatile();
                page(pml4).add(n).write(entry & !4);
            }
            page(pml4).write(pdpt | 7);
            page(pdpt).write(pd | 7);
            page(pd).add(2).write(pt | 7);
            page(pt).write(code | 5);
            page(pt).add(3).write(stack | 7 | NX);
        }
        Self {
            root: pml4,
            code: offset + code,
            stack: offset + stack,
            offset,
            data_entry: offset + pt + 8,
            private,
            zero,
        }
    }

    pub fn prepare(self, mode: usize, image: Option<&crate::biz::Image<'_>>) -> [usize; 5] {
        extern "C" {
            static user_begin: u8;
            static user_end: u8;
        }
        let start = core::ptr::addr_of!(user_begin);
        let len = core::ptr::addr_of!(user_end) as usize - start as usize;
        assert!(self.root != 0 && len <= PAGE as usize);
        // SAFETY: only called on a suspended, unpublished slot. Scrub code and stack
        // before reuse. The linked payload contains no kernel references.
        unsafe {
            // Reset the data mapping on slot reuse. The zero page is shared read-only.
            (self.data_entry as *mut u64).write_volatile(self.zero | 5 | NX);
            let code = self.code as *mut u8;
            code.write_bytes(0, PAGE as usize);
            (self.stack as *mut u8).write_bytes(0, PAGE as usize);
            if let Some(app) = image {
                // Parser caps code at 4076 bytes and entry inside the RX page.
                let bytes = app.code();
                assert!(bytes.len() <= PAGE as usize && app.entry() < bytes.len());
                code.copy_from_nonoverlapping(bytes.as_ptr(), bytes.len());
                return [CODE + app.entry(), 0x23, 0x202, TOP, 0x1b];
            }
            code.copy_from_nonoverlapping(start, len);
            #[cfg(feature = "scheduler-tests")]
            if mode != 0 {
                let probe: &[u8] = match mode {
                    // Read supervisor heap, write RX code, execute NX stack, CLI.
                    1 => &[0x48, 0xa1, 0, 0x10, 0, 0, 0, 0xc0, 0xff, 0xff],
                    2 => &[0xc6, 0x05, 0xf9, 0xff, 0xff, 0xff, 0],
                    3 => &[0x50, 0xff, 0xe4],
                    4 => &[0xfa],
                    _ => unreachable!(),
                };
                code.copy_from_nonoverlapping(probe.as_ptr(), probe.len());
                code.add(probe.len()).write(0x0f);
                code.add(probe.len() + 1).write(0x0b);
            }
            #[cfg(not(feature = "scheduler-tests"))]
            assert_eq!(mode, 0);
        }
        [CODE, 0x23, 0x202, TOP, 0x1b]
    }

    pub fn resolve_zero_write(self, addr: usize) -> bool {
        if !(DATA..DATA + 4096).contains(&addr) || root() != self.root {
            return false;
        }
        // SAFETY: only the active user task on the BSP owns this PTE. IRQs are
        // masked. Ignore hardware access bits, never upgrade arbitrary mappings.
        unsafe {
            let entry = self.data_entry as *mut u64;
            let old = entry.read_volatile();
            if old & (ADDRESS | 7 | NX) != (self.zero | 5 | NX) {
                return false;
            }
            let offset = self.offset;
            ((offset + self.private) as *mut u8).write_bytes(0, PAGE as usize);
            entry.write_volatile(self.private | 7 | NX);
            asm!("invlpg [{}]",in(reg)DATA,options(nostack,preserves_flags));
        }
        true
    }
    pub fn activate(self, kernel: u64, user: bool) {
        let next = if user { self.root } else { kernel };
        if next != root() {
            // SAFETY: IF clear; both roots map the active kernel stack, IDT,
            // TSS and kernel identically. CR3 reload flushes non-global entries.
            unsafe {
                asm!("mov cr3, {}",in(reg)next);
            }
        }
    }
}

// Linked position-independent demo. Each process stores its PID at the
// same virtual address and checks it after interrupts and a blocking call.
global_asm!(
    r#"
.section .rodata
.global user_begin
.global user_end
user_begin:
    cmp qword ptr [rsp-8], 0
    jne .Lbad_user
    mov eax, 1
    int 0x80
    push rax
    mov r12, rax
    mov rbx, 0x401000
    cmp qword ptr [rbx], 0
    jne .Lbad_user
    mov [rbx], r12
    test r14, r14
    jz .Llocal_demo
    mov rdi, r14
    mov esi, r12d
    mov eax, 5
    int 0x80
    test rax, rax
    jne .Lbad_user
    mov eax, 5
    int 0x80
    cmp rax, -13
    jne .Lbad_user
.Lwait_peer:
    pause
    mov eax, 6
    int 0x80
    cmp rax, -11
    je .Lwait_peer
    cmp rax, r14
    jne .Lbad_user
    mov eax, 11
    int 0x80
    cmp rax, r14
    jne .Lbad_user
.Llocal_demo:
    mov edi, 1
    mov esi, 123
    mov eax, 5
    int 0x80
    cmp rax, -3
    jne .Lbad_user
    mov rdi, r12
    mov esi, r12d
    mov eax, 5
    int 0x80
    test rax, rax
    jne .Lbad_user
    mov eax, 6
    int 0x80
    cmp eax, r12d
    jne .Lbad_user
    mov eax, 6
    int 0x80
    cmp rax, -11
    jne .Lbad_user
    mov edi, 3
    mov eax, 8
    int 0x80
    test rax, rax
    jne .Lbad_user
    mov eax, 7
    int 0x80
    mov edx, 3
    shl rdx, 32
    cmp rax, rdx
    jne .Lbad_user
    mov eax, 11
    int 0x80
    cmp rax, r12
    jne .Lbad_user
    mov eax, 9
    int 0x80
    test rax, rax
    jne .Lbad_user
    mov eax, 10
    mov rdi, 1
    mov esi, 2
    int 0x80
    cmp rax, -3
    jne .Lbad_user
    mov eax, 99
    int 0x80
    cmp rax, -38
    jne .Lbad_user
    mov eax, 2
    int 0x80
    mov r13, rax
.Lticks_user:
    pause
    mov eax, 2
    int 0x80
    sub rax, r13
    cmp rax, 5
    jb .Lticks_user
    mov eax, 3
    int 0x80
    test rax, rax
    jne .Lbad_user
    cmp [rbx], r12
    jne .Lbad_user
    cmp [rsp], r12
    jne .Lbad_user
    mov eax, 1
    int 0x80
    cmp rax, r12
    jne .Lbad_user
    mov rdi, r12
    mov eax, 4
    int 0x80
.Lbad_user:
    ud2
user_end:
.section .text
"#
);
