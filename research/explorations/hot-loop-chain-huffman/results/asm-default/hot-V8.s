.intel_syntax noprefix
mov    QWORD PTR [rsp+0x48],rbx
lea    r12,[r11+rbx*1]
mov    rcx,r10
shr    rcx,0x36
mov    eax,DWORD PTR [r13+rcx*4+0x0]
mov    ebp,eax
shr    ebp,0x1e
mov    QWORD PTR [rsp+0xb0],r12
mov    r9,r14
sub    r9,rbp
shlx   r10,r10,rax
mov    ecx,eax
and    ecx,0xf
sub    edi,ecx
shr    eax,0x6
mov    DWORD PTR [r12],eax
mov    r14,QWORD PTR [rsp+0x10]
mov    r8,r10
mov    rcx,r10
shr    rcx,0x36
mov    r10d,DWORD PTR [r13+rcx*4+0x0]
mov    eax,r10d
shr    eax,0x1e
mov    rbx,r9
sub    rbx,rax
shlx   r8,r8,r10
mov    ecx,r10d
and    ecx,0xf
sub    edi,ecx
mov    ecx,ebp
and    ecx,0xf
shr    r10d,0x6
mov    DWORD PTR [r12+rcx*1],r10d
mov    r10,r8
add    rbp,rax
mov    rcx,r10
shr    rcx,0x36
mov    eax,DWORD PTR [r13+rcx*4+0x0]
mov    edx,eax
shr    edx,0x1e
mov    r15,rbx
sub    r15,rdx
shlx   r10,r10,rax
mov    ecx,eax
and    ecx,0xf
sub    edi,ecx
mov    ecx,ebp
and    ecx,0xf
shr    eax,0x6
mov    DWORD PTR [r12+rcx*1],eax
mov    rbx,rdx
mov    rax,r10
shr    rax,0x36
mov    r12d,DWORD PTR [r13+rax*4+0x0]
cmp    r14,0xfffffffffffffff7
lea    rax,[r14+0x8]
cmp    rax,rsi
mov    rax,QWORD PTR [rsp+0x58]
mov    rax,QWORD PTR [rax+r14*1]
bswap  rax
shrx   rax,rax,rdi
or     rax,r10
mov    ecx,0x3f
sub    ecx,edi
mov    edx,ecx
shr    edx,0x3
add    r14,rdx
and    ecx,0xfffffff8
add    ecx,edi
mov    edi,ecx
add    rbx,rbp
mov    ecx,r12d
shr    ecx,0x1e
mov    QWORD PTR [rsp+0x10],r14
mov    r14,r15
sub    r14,rcx
shlx   r10,rax,r12
mov    eax,r12d
and    eax,0xf
sub    edi,eax
mov    eax,ebx
and    eax,0xf
shr    r12d,0x6
mov    rdx,QWORD PTR [rsp+0xb0]
mov    DWORD PTR [rdx+rax*1],r12d
mov    r15,rcx
mov    rax,QWORD PTR [rsp+0x48]
add    rbx,rax
add    rbx,r15
mov    r15,QWORD PTR [rsp+0xa0]
cmp    rbx,0x3e9
