.intel_syntax noprefix
cmp    r9,0x3e9
lea    rbx,[r11+r9*1]
mov    rcx,QWORD PTR [rsp+0x10]
shr    rcx,0x36
mov    eax,DWORD PTR [rdi+rcx*4]
mov    r13d,eax
shr    r13d,0x1e
cmp    rdx,0xb
