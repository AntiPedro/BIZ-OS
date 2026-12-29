bits 64
%include "apps/sdk.inc"
biz_pid
test rax, rax
jz failed
mov r12, rax
biz_ticks
mov r13, rax
biz_yield
biz_ticks
cmp rax, r13
jb failed
biz_pid
cmp rax, r12
jne failed
mov ecx, 6
mov ebx, 1
factor_loop:
    imul ebx, ecx
    loop factor_loop
biz_exit ebx
failed:
    biz_exit 0
