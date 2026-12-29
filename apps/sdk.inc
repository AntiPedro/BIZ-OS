; Bız ABI 1, x86_64 Ring 3. Return an integer result to the task manager.
%macro biz_exit 1
    mov edi, %1
    mov eax, 4
    int 0x80
    ud2
%endmacro

; Read-only queries return their u64 result in RAX.
%macro biz_pid 0
    mov eax, 1
    int 0x80
%endmacro
%macro biz_ticks 0
    mov eax, 2
    int 0x80
%endmacro
%macro biz_yield 0
    mov eax, 3
    int 0x80
%endmacro
