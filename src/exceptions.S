# Each stub supplies [vector, error, RIP]. Fatal handlers never return.
.section .text
.macro save_gprs
    push rax
    push rbx
    push rcx
    push rdx
    push rbp
    push rsi
    push rdi
    push r8
    push r9
    push r10
    push r11
    push r12
    push r13
    push r14
    push r15
    cld
.endm
.macro restore_gprs
    pop r15
    pop r14
    pop r13
    pop r12
    pop r11
    pop r10
    pop r9
    pop r8
    pop rdi
    pop rsi
    pop rbp
    pop rdx
    pop rcx
    pop rbx
    pop rax
.endm
fault_0:
    push 0
    push 0
    jmp fault_entry
fault_1:
    push 0
    push 1
    jmp fault_entry
fault_2:
    push 0
    push 2
    jmp fault_entry
fault_3:
    push 0
    push 3
    jmp fault_entry
fault_4:
    push 0
    push 4
    jmp fault_entry
fault_5:
    push 0
    push 5
    jmp fault_entry
fault_6:
    push 0
    push 6
    jmp fault_entry
fault_7:
    push 0
    push 7
    jmp fault_entry
fault_8:
    push 8
    jmp fault_entry
fault_9:
    push 0
    push 9
    jmp fault_entry
fault_10:
    push 10
    jmp fault_entry
fault_11:
    push 11
    jmp fault_entry
fault_12:
    push 12
    jmp fault_entry
fault_13:
    push 13
    jmp fault_entry
fault_14:
    # Only CPL3 writes to a present user page can be a shared-zero fault.
    cmp qword ptr [rsp], 7
    jne .Lordinary_pf
    test byte ptr [rsp+16], 3
    jz .Lordinary_pf
    save_gprs
    sub rsp, 8
    mov rdi, cr2
    call biz_zero_write
    add rsp, 8
    test rax, rax
    restore_gprs
    jz .Lordinary_pf
    add rsp, 8
    iretq
.Lordinary_pf:
    push 14
    jmp fault_entry
fault_15:
    push 0
    push 15
    jmp fault_entry
fault_16:
    push 0
    push 16
    jmp fault_entry
fault_17:
    push 17
    jmp fault_entry
fault_18:
    push 0
    push 18
    jmp fault_entry
fault_19:
    push 0
    push 19
    jmp fault_entry
fault_20:
    push 0
    push 20
    jmp fault_entry
fault_21:
    push 21
    jmp fault_entry
fault_22:
    push 0
    push 22
    jmp fault_entry
fault_23:
    push 0
    push 23
    jmp fault_entry
fault_24:
    push 0
    push 24
    jmp fault_entry
fault_25:
    push 0
    push 25
    jmp fault_entry
fault_26:
    push 0
    push 26
    jmp fault_entry
fault_27:
    push 0
    push 27
    jmp fault_entry
fault_28:
    push 0
    push 28
    jmp fault_entry
fault_29:
    push 29
    jmp fault_entry
fault_30:
    push 30
    jmp fault_entry
fault_31:
    push 0
    push 31
    jmp fault_entry

fault_entry:
    cli
    cld
    pop rdi
    pop rsi
    mov rdx, [rsp]
    mov rcx, cr2
    test byte ptr [rsp+8], 3
    jz .Lfatal
    cmp edi, 6
    je .Luser_fault
    cmp edi, 13
    je .Luser_fault
    cmp edi, 14
    jne .Lfatal
.Luser_fault:
    # The faulting context is retired, never restored.
    sub rsp, 120
    call biz_user_fault
    mov esi, 2
    jmp .Lpick
.Lfatal:
    and rsp, -16
    call report_fault
    ud2

.global install_segments
install_segments:
    lgdt [rdi]
    push 8
    lea rax, [rip + reload_cs]
    push rax
    retfq
reload_cs:
    mov ax, 16
    mov ss, ax
    mov ds, ax
    mov es, ax
    ret

.section .rodata
.balign 8
.global fault_table
fault_table:
    .quad fault_0
    .quad fault_1
    .quad fault_2
    .quad fault_3
    .quad fault_4
    .quad fault_5
    .quad fault_6
    .quad fault_7
    .quad fault_8
    .quad fault_9
    .quad fault_10
    .quad fault_11
    .quad fault_12
    .quad fault_13
    .quad fault_14
    .quad fault_15
    .quad fault_16
    .quad fault_17
    .quad fault_18
    .quad fault_19
    .quad fault_20
    .quad fault_21
    .quad fault_22
    .quad fault_23
    .quad fault_24
    .quad fault_25
    .quad fault_26
    .quad fault_27
    .quad fault_28
    .quad fault_29
    .quad fault_30
    .quad fault_31

.section .text
# Long mode aligns RSP before saving SS:RSP, flags and CS:RIP.
# 15 GPRs + 5 hardware words preserve SysV alignment for the call.
# x86_64-unknown-none uses neither a red zone nor SIMD registers.
.global timer_irq
timer_irq:
    save_gprs
    lock inc qword ptr [rip + PIT_TICKS]
    mov al, 0x20
    out 0x20, al
    xor esi, esi
    jmp .Lpick

.global user_trap
user_trap:
    save_gprs
    mov rdi, rsp
    call biz_syscall
    test rax, rax
    jz .Lrestore
    mov rsi, rax
    jmp .Lpick

.global job_trap
job_trap:
    save_gprs
    mov rsi, rax
.Lpick:
    mov rdi, rsp
    call biz_schedule
    mov rsp, rax
.Lrestore:
    restore_gprs
    iretq

.global job_start
job_start:
    call biz_job
    ud2

.global spurious_irq
spurious_irq:
    iretq
