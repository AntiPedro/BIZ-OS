# SysV AMD64, cooperative calls only. IRQ frames never pass through here.
.section .text
.global biz_switch
biz_switch:
    pushfq
    cli
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    # rdi points to the other stack's saved RSP. No IRQ sees a half switch.
    mov rax, [rdi]
    mov [rdi], rsp
    mov rsp, rax
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    popfq
    ret

.global biz_first_entry
biz_first_entry:
    # Initial RET left RSP 16-byte aligned for the SysV call. RSI still
    # carries the stable thread descriptor supplied by the dispatcher.
    mov rdi, rsi
    call biz_thread_entry
    ud2
