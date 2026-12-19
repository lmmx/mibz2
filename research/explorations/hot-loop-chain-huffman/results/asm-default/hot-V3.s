.intel_syntax noprefix
mov    rcx,rsi
lea    rsi,[rbx+0x14]
cmp    rsi,0x413
lea    r13,[r9+rbx*1]
mov    rax,r12
shr    rax,0x36
mov    edx,DWORD PTR [r11+rax*4]
mov    r15d,edx
shr    r15d,0x1e
shlx   r14,r12,rdx
mov    eax,edx
and    eax,0xf
sub    ebp,eax
shr    edx,0x6
mov    DWORD PTR [r13+0x0],edx
mov    rsi,rcx
mov    rax,r14
shr    rax,0x36
mov    edx,DWORD PTR [r11+rax*4]
mov    eax,edx
shr    eax,0x1e
shlx   r14,r14,rdx
mov    ecx,edx
and    ecx,0xf
sub    ebp,ecx
shr    edx,0x6
mov    DWORD PTR [r13+r15*1+0x0],edx
add    r15,rax
mov    rax,r14
shr    rax,0x36
mov    edx,DWORD PTR [r11+rax*4]
mov    r12d,edx
shr    r12d,0x1e
mov    QWORD PTR [rsp+0x70],r13
shlx   r14,r14,rdx
mov    eax,edx
and    eax,0xf
sub    ebp,eax
shr    edx,0x6
mov    DWORD PTR [r13+r15*1+0x0],edx
mov    rax,r14
shr    rax,0x36
mov    r13d,DWORD PTR [r11+rax*4]
cmp    rsi,r8
mov    rax,rdi
mov    rdi,rsi
add    rsi,0x8
cmp    rsi,r10
mov    r11,r9
mov    r9,rax
mov    rax,QWORD PTR [rax+rdi*1]
bswap  rax
shrx   rax,rax,rbp
or     rax,r14
mov    ecx,0x3f
sub    ecx,ebp
mov    edx,ecx
shr    edx,0x3
add    rdi,rdx
and    ecx,0xfffffff8
add    ecx,ebp
mov    ebp,ecx
mov    rsi,rdi
mov    rdi,r9
mov    r9,r11
add    r15,r12
mov    ecx,r13d
shr    ecx,0x1e
shlx   r12,rax,r13
mov    eax,r13d
and    eax,0xf
sub    ebp,eax
shr    r13d,0x6
mov    rax,QWORD PTR [rsp+0x70]
mov    DWORD PTR [rax+r15*1],r13d
mov    r11,QWORD PTR [rsp+0x50]
add    r15,rbx
add    r15,rcx
mov    rbx,r15
cmp    r15,QWORD PTR [rsp+0x98]
