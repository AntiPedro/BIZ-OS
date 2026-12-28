use crate::serial;
use core::{
    arch::{asm, global_asm},
    fmt::Write,
    ptr,
};

global_asm!(include_str!("exceptions.S"));

#[repr(C, packed)]
struct Descriptor {
    limit: u16,
    base: usize,
}

static GDT: [u64; 3] = [0, 0x00af_9b00_0000_ffff, 0x00cf_9300_0000_ffff];
static mut IDT: [u128; 256] = [0; 256];

extern "C" {
    static fault_table: [usize; 32];
    fn timer_irq();
    fn job_trap();
    fn spurious_irq();
    fn install_segments(gdtr: *const Descriptor);
}

pub fn init() {
    let gdtr = Descriptor {
        limit: (core::mem::size_of_val(&GDT) - 1) as u16,
        base: GDT.as_ptr() as usize,
    };
    let idt = ptr::addr_of_mut!(IDT).cast::<u128>();
    let idtr = Descriptor {
        limit: 4095,
        base: idt as usize,
    };
    // Single boot CPU. Static tables outlive GDTR/IDTR. IRQs remain masked
    // until device routing and stacks are available.
    unsafe {
        asm!("cli");
        install_segments(&gdtr);
        let gate = |i: usize, address: usize| {
            let addr = address as u128;
            let entry = (addr & 0xffff) | (8 << 16) | (0x8e << 40) | ((addr & !0xffff) << 32);
            idt.add(i).write(entry);
        };
        for (i, &address) in fault_table.iter().enumerate() {
            gate(i, address);
        }
        gate(32, timer_irq as *const () as usize);
        gate(0x81, job_trap as *const () as usize);
        gate(39, spurious_irq as *const () as usize);
        asm!("lidt [{}]", in(reg) &idtr, options(nostack));
    }
    serial::send("IDT READY\n");
}

#[no_mangle]
extern "C" fn report_fault(vector: u64, error: u64, rip: u64, cr2: u64) -> ! {
    let name = match vector {
        0 => "DIVIDE ERROR",
        3 => "BREAKPOINT",
        6 => "INVALID OPCODE",
        8 => "DOUBLE FAULT",
        13 => "GENERAL PROTECTION",
        14 => "PAGE FAULT",
        _ => "CPU EXCEPTION",
    };
    let _ = writeln!(
        serial::Log,
        "FAULT {vector} {name} ERR={error:#x} RIP={rip:#x} CR2={cr2:#x}"
    );
    panic!("{name} (#{vector})\nError {error:#x} RIP {rip:#x}\nCR2 {cr2:#x}");
}

#[cfg(feature = "fault-tests")]
pub fn stack_probe() -> ! {
    let guard = crate::paging::stack_top(0) - crate::paging::STACK_BYTES - 8;
    // Deliberately read the lower guard from the known-good boot stack, never
    // by exhausting a live stack. Only present in the CI fault probe image.
    unsafe {
        asm!("mov rax, [{}]",in(reg) guard,out("rax") _);
    }
    panic!("Stack guard was mapped")
}

#[cfg(feature = "fault-tests")]
pub fn probe(page: bool) -> ! {
    // Only the separate CI image can request these deliberate exceptions.
    unsafe {
        if page {
            asm!("mov rax, [{}]", in(reg) crate::paging::HEAP - 4096, out("rax") _);
        } else {
            asm!("mov ds, ax", in("ax") 0xfff8u16);
        }
    }
    panic!("Fault probe unexpectedly returned")
}
