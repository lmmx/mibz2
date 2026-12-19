.intel_syntax noprefix
lea    rsi,[r14+0x14]
cmp    rsi,0x413
mov    QWORD PTR [rsp+0x8],rdi
mov    eax,DWORD PTR [rsp+0x5c]
and    eax,0x3f
shrx   rdi,r12,rax
cmp    rdi,0x400
lea    r13,[r9+r14*1]
mov    rcx,QWORD PTR [rsp+0x50]
mov    edx,DWORD PTR [rcx+rdi*4]
mov    ebx,edx
shr    ebx,0x1e
shlx   rbp,r12,rdx
mov    ecx,edx
and    ecx,0xf
sub    r15d,ecx
shr    edx,0x6
mov    DWORD PTR [r13+0x0],edx
shrx   rdi,rbp,rax
cmp    rdi,0x3ff
mov    rsi,QWORD PTR [rsp+0x50]
mov    edx,DWORD PTR [rsi+rdi*4]
mov    ecx,edx
shr    ecx,0x1e
shlx   rbp,rbp,rdx
mov    edi,edx
and    edi,0xf
sub    r15d,edi
shr    edx,0x6
mov    DWORD PTR [r13+rbx*1+0x0],edx
shrx   rdi,rbp,rax
cmp    rdi,0x3ff
add    rbx,rcx
mov    edx,DWORD PTR [rsi+rdi*4]
mov    r12d,edx
shr    r12d,0x1e
shlx   rbp,rbp,rdx
mov    ecx,edx
and    ecx,0xf
sub    r15d,ecx
shr    edx,0x6
mov    DWORD PTR [r13+rbx*1+0x0],edx
shrx   rdi,rbp,rax
cmp    rdi,0x3ff
mov    QWORD PTR [rsp+0x78],r14
mov    r14,r13
mov    rax,QWORD PTR [rsp+0x50]
mov    r13d,DWORD PTR [rax+rdi*4]
mov    rdi,QWORD PTR [rsp+0x8]
cmp    rdi,0xfffffffffffffff7
lea    rax,[rdi+0x8]
cmp    rax,r11
mov    rax,QWORD PTR [r10+rdi*1]
bswap  rax
shrx   rax,rax,r15
or     rax,rbp
mov    ecx,0x3f
sub    ecx,r15d
mov    edx,ecx
shr    edx,0x3
add    rdi,rdx
and    ecx,0xfffffff8
add    ecx,r15d
mov    r15d,ecx
add    rbx,r12
mov    ecx,r13d
shr    ecx,0x1e
shlx   r12,rax,r13
mov    eax,r13d
and    eax,0xf
sub    r15d,eax
shr    r13d,0x6
mov    DWORD PTR [r14+rbx*1],r13d
add    rbx,QWORD PTR [rsp+0x78]
add    rbx,rcx
mov    r14,rbx
cmp    rbx,QWORD PTR [rsp+0x98]
