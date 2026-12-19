.intel_syntax noprefix
mov    rcx,rsi
lea    rsi,[r12+0x14]
cmp    rsi,0x413
lea    r15,[r8+r12*1]
mov    rax,r14
shr    rax,0x36
mov    edx,DWORD PTR [r11+rax*4]
mov    ebx,edx
shr    ebx,0x1e
shlx   rbp,r14,rdx
mov    eax,edx
and    eax,0xf
sub    r13d,eax
shr    edx,0x6
mov    DWORD PTR [r15],edx
mov    rsi,rcx
mov    rax,rbp
shr    rax,0x36
mov    edx,DWORD PTR [r11+rax*4]
mov    eax,edx
shr    eax,0x1e
shlx   rbp,rbp,rdx
mov    ecx,edx
and    ecx,0xf
sub    r13d,ecx
shr    edx,0x6
mov    DWORD PTR [r15+rbx*1],edx
add    rbx,rax
mov    rax,rbp
shr    rax,0x36
mov    edx,DWORD PTR [r11+rax*4]
mov    r14d,edx
shr    r14d,0x1e
mov    QWORD PTR [rsp+0x70],r15
shlx   rbp,rbp,rdx
mov    eax,edx
and    eax,0xf
sub    r13d,eax
shr    edx,0x6
mov    DWORD PTR [r15+rbx*1],edx
mov    rax,rbp
shr    rax,0x36
mov    r15d,DWORD PTR [r11+rax*4]
cmp    rsi,0xfffffffffffffff7
lea    rax,[rsi+0x8]
cmp    rax,r10
mov    rax,QWORD PTR [r9+rsi*1]
bswap  rax
shrx   rax,rax,r13
or     rax,rbp
mov    ecx,0x3f
sub    ecx,r13d
mov    edx,ecx
shr    edx,0x3
add    rsi,rdx
and    ecx,0xfffffff8
add    ecx,r13d
mov    r13d,ecx
add    rbx,r14
mov    ecx,r15d
shr    ecx,0x1e
shlx   r14,rax,r15
mov    eax,r15d
and    eax,0xf
sub    r13d,eax
shr    r15d,0x6
mov    rax,QWORD PTR [rsp+0x70]
mov    DWORD PTR [rax+rbx*1],r15d
add    rbx,r12
add    rbx,rcx
mov    r12,rbx
cmp    rbx,QWORD PTR [rsp+0x90]
