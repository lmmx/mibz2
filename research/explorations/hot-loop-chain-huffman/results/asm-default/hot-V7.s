.intel_syntax noprefix
shlx   rbp,rdx,r13
mov    edx,r13d
and    edx,0xf
sub    eax,edx
mov    edx,ebx
and    edx,0xf
shr    r13d,0x6
mov    rdi,QWORD PTR [rsp+0xa8]
mov    DWORD PTR [rdi+rdx*1],r13d
mov    rdx,QWORD PTR [rsp+0xc0]
add    rdx,rbx
add    rdx,rsi
mov    esi,eax
mov    rdi,rcx
cmp    rdx,0x3e9
mov    rax,rbp
shr    rax,0x36
mov    rcx,QWORD PTR [rsp+0xb0]
mov    r10d,DWORD PTR [rcx+rax*4]
mov    r13d,r10d
shr    r13d,0x1e
mov    rax,r15
sub    rax,r13
setae  cl
test   r13d,r13d
lea    r12,[r11+rdx*1]
test   cl,cl
shlx   rbp,rbp,r10
mov    ecx,r10d
and    ecx,0xf
sub    esi,ecx
shr    r10d,0x6
mov    DWORD PTR [r12],r10d
mov    r15,QWORD PTR [rsp+0xb0]
mov    rcx,rbp
shr    rcx,0x36
mov    r10d,DWORD PTR [r15+rcx*4]
mov    r14d,r10d
shr    r14d,0x1e
mov    r9,rax
sub    r9,r14
setae  cl
test   r14d,r14d
test   cl,cl
mov    QWORD PTR [rsp+0xc0],rdx
mov    QWORD PTR [rsp+0xa8],r12
shlx   rbp,rbp,r10
mov    eax,r10d
and    eax,0xf
sub    esi,eax
mov    eax,r13d
and    eax,0xf
shr    r10d,0x6
mov    DWORD PTR [r12+rax*1],r10d
mov    rax,rbp
shr    rax,0x36
mov    eax,DWORD PTR [r15+rax*4]
mov    ebx,eax
shr    ebx,0x1e
mov    r12,r9
sub    r12,rbx
setae  cl
test   ebx,ebx
add    r14,r13
test   cl,cl
shlx   rbp,rbp,rax
mov    ecx,eax
and    ecx,0xf
sub    esi,ecx
mov    ecx,r14d
and    ecx,0xf
shr    eax,0x6
mov    rdx,QWORD PTR [rsp+0xa8]
mov    DWORD PTR [rdx+rcx*1],eax
mov    rax,rbp
shr    rax,0x36
mov    r13d,DWORD PTR [r15+rax*4]
cmp    rdi,0xfffffffffffffff7
mov    QWORD PTR [rsp+0xb0],r15
lea    rax,[rdi+0x8]
cmp    rax,r8
mov    rax,QWORD PTR [rsp+0x30]
mov    rax,QWORD PTR [rax+rdi*1]
bswap  rax
shrx   rdx,rax,rsi
or     rdx,rbp
mov    eax,0x3f
sub    eax,esi
mov    ecx,eax
shr    ecx,0x3
add    rcx,rdi
and    eax,0xfffffff8
add    eax,esi
mov    esi,r13d
shr    esi,0x1e
mov    r15,r12
sub    r15,rsi
setae  dil
test   esi,esi
add    rbx,r14
test   dil,dil
