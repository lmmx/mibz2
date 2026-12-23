.intel_syntax noprefix
movzx  r11d,bx
cmp    eax,r11d
shl    eax,0x2
lea    rcx,[rax+0x1]
cmp    rcx,rsi
lea    r9d,[r11*4+0x0]
lea    r8,[r9+0x1]
cmp    r8,rsi
or     rax,0x2
cmp    rax,rsi
or     r9,0x2
cmp    r9,rsi
mov    ebp,DWORD PTR [rdi+rax*4]
movzx  eax,WORD PTR [rdi+rcx*4+0x2]
movzx  ebx,WORD PTR [rdi+r8*4]
sub    edx,DWORD PTR [rdi+r9*4]
add    ebp,r10d
mov    DWORD PTR [rdi+rcx*4],r10d
mov    DWORD PTR [rdi+r8*4],edx
mov    r10d,ebp
cmp    eax,r11d
