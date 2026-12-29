bits 64
%include "apps/sdk.inc"
mov ecx, 6
mov ebx, 1
factor_loop:
    imul ebx, ecx
    loop factor_loop
biz_exit ebx
