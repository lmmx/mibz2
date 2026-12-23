.intel_syntax noprefix
mov    eax,DWORD PTR [r12]
cmp    eax,esi
mov    ebx,DWORD PTR [r12+0x8]
mov    r11d,ebx
shr    r11d,0x8
mov    r10d,r11d
add    r10d,eax
cmp    r10d,DWORD PTR [rsp+0x14]
mov    ebp,DWORD PTR [r12+0x4]
sub    eax,esi
lea    ecx,[r8+0x1]
lea    rsi,[rcx*4+0x4]
lea    rdi,[rcx*4+0x0]
mov    rdx,QWORD PTR [rsp+0x880]
cmp    rsi,rdx
mov    esi,r8d
shl    esi,0x10
add    esi,0x20000
or     esi,r8d
mov    DWORD PTR [r15+rdi*4],esi
mov    DWORD PTR [r15+rdi*4+0x4],0x0
mov    DWORD PTR [r15+rdi*4+0x8],eax
mov    DWORD PTR [r15+rdi*4+0xc],0x0
mov    esi,r13d
lea    rdi,[rsi*4+0x1]
cmp    rdi,rdx
cmp    eax,r14d
cmova  r14d,eax
mov    eax,ecx
shl    eax,0x10
or     eax,DWORD PTR [rsp+0xc]
mov    DWORD PTR [r15+rdi*4],eax
mov    DWORD PTR [rsp+0xc],r13d
mov    r13d,ecx
mov    ecx,r13d
mov    r13d,r8d
lea    r8d,[r13+0x1]
lea    rsi,[r8*4+0x4]
lea    rdi,[r8*4+0x0]
cmp    rsi,QWORD PTR [rsp+0x880]
movzx  eax,bl
mov    esi,r13d
shl    esi,0x10
add    esi,0x20000
or     esi,r13d
lea    ebx,[rax+0x80000]
mov    DWORD PTR [r15+rdi*4],esi
mov    DWORD PTR [r15+rdi*4+0x4],0x0
mov    DWORD PTR [r15+rdi*4+0x8],r11d
mov    DWORD PTR [r15+rdi*4+0xc],ebx
mov    esi,DWORD PTR [rsp+rax*4+0x28]
lea    rdi,[rsi+rsi*1]
mov    rdx,QWORD PTR [rsp+0x18]
cmp    rdi,rdx
add    r9,0xfffffffffffffffd
cmp    r11d,r14d
cmova  r14d,r11d
shl    eax,0x2
add    ebp,DWORD PTR [rsp+rax*1+0x428]
mov    rdx,QWORD PTR [rsp+0x868]
mov    DWORD PTR [rdx+rdi*4],ebp
mov    DWORD PTR [rdx+rdi*4+0x4],r8d
inc    esi
mov    DWORD PTR [rsp+rax*1+0x28],esi
add    r12,0xc
mov    r13d,ecx
mov    esi,r10d
cmp    r9,0x3
