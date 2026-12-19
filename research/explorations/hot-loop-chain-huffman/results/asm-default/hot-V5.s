.intel_syntax noprefix
lea    rsi,[rbp+0x14]
cmp    rsi,0x413
mov    r11,rdi
mov    eax,DWORD PTR [rsp+0x64]
and    eax,0x3f
shrx   rdi,r12,rax
cmp    rdi,0x400
lea    rsi,[r9+rbp*1]
mov    edx,DWORD PTR [r13+rdi*4+0x0]
mov    r15d,edx
shr    r15d,0x1e
shlx   rbx,r12,rdx
mov    ecx,edx
and    ecx,0xf
sub    r14d,ecx
shr    edx,0x6
mov    DWORD PTR [rsi],edx
mov    r12,rsi
shrx   rdi,rbx,rax
cmp    rdi,0x3ff
mov    edx,DWORD PTR [r13+rdi*4+0x0]
mov    ecx,edx
shr    ecx,0x1e
shlx   rbx,rbx,rdx
mov    esi,edx
and    esi,0xf
sub    r14d,esi
shr    edx,0x6
mov    DWORD PTR [r12+r15*1],edx
add    r15,rcx
shrx   rdi,rbx,rax
cmp    rdi,0x3ff
mov    edx,DWORD PTR [r13+rdi*4+0x0]
mov    ecx,edx
shr    ecx,0x1e
shlx   rbx,rbx,rdx
mov    esi,edx
and    esi,0xf
sub    r14d,esi
shr    edx,0x6
mov    DWORD PTR [r12+r15*1],edx
add    r15,rcx
shrx   rdi,rbx,rax
cmp    rdi,0x3ff
mov    r13d,DWORD PTR [r13+rdi*4+0x0]
mov    rdi,r11
cmp    r11,QWORD PTR [rsp+0x98]
lea    rsi,[rdi+0x8]
cmp    rsi,r10
mov    rax,QWORD PTR [r8+rdi*1]
bswap  rax
shrx   rcx,rax,r14
or     rcx,rbx
mov    eax,0x3f
sub    eax,r14d
mov    edx,eax
shr    edx,0x3
add    rdi,rdx
and    eax,0xfffffff8
add    eax,r14d
mov    rbx,r12
mov    edx,r13d
shr    edx,0x1e
shlx   r12,rcx,r13
mov    ecx,r13d
and    ecx,0xf
sub    eax,ecx
shr    r13d,0x6
mov    DWORD PTR [rbx+r15*1],r13d
mov    r14d,eax
mov    r13,QWORD PTR [rsp+0x78]
add    r15,rbp
add    r15,rdx
mov    rbp,r15
cmp    r15,QWORD PTR [rsp+0x90]
