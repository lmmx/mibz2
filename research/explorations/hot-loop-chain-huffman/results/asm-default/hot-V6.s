.intel_syntax noprefix
lea    rsi,[r13+0x14]
cmp    rsi,0x413
lea    rsi,[r8+r13*1]
mov    rax,r12
shr    rax,0x36
mov    edx,DWORD PTR [rdi+rax*4]
mov    ebx,edx
shr    ebx,0x1e
shlx   rbp,r12,rdx
mov    eax,edx
and    eax,0xf
sub    r14d,eax
shr    edx,0x6
mov    DWORD PTR [rsi],edx
mov    rax,rbp
shr    rax,0x36
mov    edx,DWORD PTR [rdi+rax*4]
mov    eax,edx
shr    eax,0x1e
shlx   rbp,rbp,rdx
mov    ecx,edx
and    ecx,0xf
sub    r14d,ecx
shr    edx,0x6
mov    DWORD PTR [rsi+rbx*1],edx
add    rbx,rax
mov    rax,rbp
shr    rax,0x36
mov    edx,DWORD PTR [rdi+rax*4]
mov    r12d,edx
shr    r12d,0x1e
shlx   rbp,rbp,rdx
mov    eax,edx
and    eax,0xf
sub    r14d,eax
shr    edx,0x6
mov    DWORD PTR [rsi+rbx*1],edx
mov    rax,rbp
shr    rax,0x36
mov    r15d,DWORD PTR [rdi+rax*4]
cmp    r11,0xfffffffffffffff7
lea    rax,[r11+0x8]
cmp    rax,r10
mov    rax,QWORD PTR [r9+r11*1]
bswap  rax
shrx   rax,rax,r14
or     rax,rbp
mov    ecx,0x3f
sub    ecx,r14d
mov    edx,ecx
shr    edx,0x3
add    r11,rdx
and    ecx,0xfffffff8
add    ecx,r14d
mov    r14d,ecx
add    rbx,r12
mov    ecx,r15d
shr    ecx,0x1e
shlx   r12,rax,r15
mov    eax,r15d
and    eax,0xf
sub    r14d,eax
shr    r15d,0x6
mov    DWORD PTR [rsi+rbx*1],r15d
add    rbx,r13
add    rbx,rcx
mov    r13,rbx
cmp    rbx,QWORD PTR [rsp+0x80]
