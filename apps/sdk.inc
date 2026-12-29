; Bız ABI 1, x86_64 Ring 3. Return an integer result to the task manager.
%macro biz_exit 1
    mov edi, %1
    mov eax, 4
    int 0x80
    ud2
%endmacro
