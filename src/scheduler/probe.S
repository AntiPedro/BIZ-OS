# CI only. Keep distinct values live in every SysV nonvolatile integer
# register over a real round trip through the dispatcher.
.section .text
.global biz_probe_swap
biz_probe_swap:
    push rbp
    push rbx
    push r12
    push r13
    push r14
    push r15
    push rdx
    mov rbp, rdx
    lea rbx, [rdx + 1]
    lea r12, [rdx + 2]
    lea r13, [rdx + 3]
    lea r14, [rdx + 4]
    lea r15, [rdx + 5]
    call biz_switch
    xor eax, eax
    pop rdx
    cmp rbp, rdx
    jne .Ldone
    inc rdx
    cmp rbx, rdx
    jne .Ldone
    inc rdx
    cmp r12, rdx
    jne .Ldone
    inc rdx
    cmp r13, rdx
    jne .Ldone
    inc rdx
    cmp r14, rdx
    jne .Ldone
    inc rdx
    cmp r15, rdx
    jne .Ldone
    mov eax, 1
.Ldone:
    pop r15
    pop r14
    pop r13
    pop r12
    pop rbx
    pop rbp
    ret
