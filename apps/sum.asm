; Bız OS ABI 1. Entry offset 2 deliberately skips UD2.
bits 64
ud2
start:
    xor edi, edi
    mov ecx, 10
.next:
    add edi, ecx
    loop .next
    mov eax, 4
    int 0x80
    ud2
