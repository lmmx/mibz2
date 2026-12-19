.intel_syntax noprefix
lea    rsi,[r12+0x14]
cmp    rsi,0x413
mov    r8,rdi
mov    eax,DWORD PTR [rsp+0x4c]
and    eax,0x3f
shrx   rdi,r14,rax
cmp    rdi,0x400
lea    rsi,[r10+r12*1]
mov    edx,DWORD PTR [r13+rdi*4+0x0]
mov    r15d,edx
shr    r15d,0x1e
shlx   rbx,r14,rdx
mov    ecx,edx
and    ecx,0xf
sub    ebp,ecx
shr    edx,0x6
mov    DWORD PTR [rsi],edx
mov    r14,rsi
shrx   rdi,rbx,rax
cmp    rdi,0x3ff
mov    edx,DWORD PTR [r13+rdi*4+0x0]
mov    ecx,edx
shr    ecx,0x1e
shlx   rbx,rbx,rdx
mov    esi,edx
and    esi,0xf
sub    ebp,esi
shr    edx,0x6
mov    DWORD PTR [r14+r15*1],edx
add    r15,rcx
shrx   rdi,rbx,rax
cmp    rdi,0x3ff
mov    edx,DWORD PTR [r13+rdi*4+0x0]
mov    ecx,edx
shr    ecx,0x1e
shlx   rbx,rbx,rdx
mov    esi,edx
and    esi,0xf
sub    ebp,esi
shr    edx,0x6
mov    DWORD PTR [r14+r15*1],edx
add    r15,rcx
shrx   rdi,rbx,rax
cmp    rdi,0x3ff
mov    r13d,DWORD PTR [r13+rdi*4+0x0]
mov    rdi,r8
cmp    r8,QWORD PTR [rsp+0x80]
lea    rsi,[rdi+0x8]
cmp    rsi,r11
mov    rax,QWORD PTR [rsp+0x40]
mov    rax,QWORD PTR [rax+rdi*1]
bswap  rax
shrx   rcx,rax,rbp
or     rcx,rbx
mov    eax,0x3f
sub    eax,ebp
mov    edx,eax
shr    edx,0x3
add    rdi,rdx
and    eax,0xfffffff8
add    eax,ebp
mov    rbx,r14
mov    edx,r13d
shr    edx,0x1e
shlx   r14,rcx,r13
mov    ecx,r13d
and    ecx,0xf
sub    eax,ecx
shr    r13d,0x6
mov    DWORD PTR [rbx+r15*1],r13d
mov    ebp,eax
mov    r13,QWORD PTR [rsp+0x50]
add    r15,r12
add    r15,rdx
mov    r12,r15
cmp    r15,QWORD PTR [rsp+0x60]
