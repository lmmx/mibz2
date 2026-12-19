.intel_syntax noprefix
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
mov    rsi,QWORD PTR [rsp+0x50]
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
mov    QWORD PTR [rsp+0x60],r12
shlx   rbp,rbp,rdx
mov    eax,edx
and    eax,0xf
sub    r13d,eax
shr    edx,0x6
mov    r12,r15
mov    DWORD PTR [r15+rbx*1],edx
mov    rax,rbp
shr    rax,0x36
mov    r15d,DWORD PTR [r11+rax*4]
cmp    rsi,0xfffffffffffffff7
lea    rax,[rsi+0x8]
cmp    rax,r9
mov    rax,QWORD PTR [r10+rsi*1]
bswap  rax
shrx   rcx,rax,r13
or     rcx,rbp
mov    eax,0x3f
sub    eax,r13d
mov    edx,eax
shr    edx,0x3
add    rsi,rdx
and    eax,0xfffffff8
add    eax,r13d
add    rbx,r14
mov    edx,r15d
shr    edx,0x1e
mov    QWORD PTR [rsp+0x50],rsi
shlx   r14,rcx,r15
mov    ecx,r15d
and    ecx,0xf
sub    eax,ecx
shr    r15d,0x6
mov    DWORD PTR [r12+rbx*1],r15d
mov    r13d,eax
add    rbx,QWORD PTR [rsp+0x60]
add    rbx,rdx
mov    r12,rbx
cmp    rbx,QWORD PTR [rsp+0x80]
