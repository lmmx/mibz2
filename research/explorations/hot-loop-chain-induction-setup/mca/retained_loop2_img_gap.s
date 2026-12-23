.intel_syntax noprefix
mov    rcx,QWORD PTR [rsp+0x868]
mov    r11d,DWORD PTR [rcx+r10*4]
cmp    r11d,esi
cmp    r11d,edx
mov    ebx,r11d
sub    ebx,esi
lea    ecx,[rax+0x1]
lea    rsi,[rcx*4+0x4]
lea    rdi,[rcx*4+0x0]
cmp    rsi,r12
mov    esi,eax
shl    esi,0x10
add    esi,0x20000
or     esi,eax
mov    DWORD PTR [r15+rdi*4],esi
mov    DWORD PTR [r15+rdi*4+0x4],0x0
mov    DWORD PTR [r15+rdi*4+0x8],ebx
mov    DWORD PTR [r15+rdi*4+0xc],0x0
mov    eax,r9d
lea    rdi,[rax*4+0x1]
cmp    rdi,r12
cmp    ebx,r14d
cmova  r14d,ebx
mov    eax,ecx
shl    eax,0x10
or     eax,ebp
mov    DWORD PTR [r15+rdi*4],eax
mov    ebp,r9d
mov    eax,ecx
mov    ecx,r9d
mov    rsi,QWORD PTR [rsp+0x868]
mov    r9d,DWORD PTR [rsi+r10*4+0x4]
lea    esi,[r9-0x1]
cmp    esi,r8d
mov    esi,ecx
lea    rdi,[rsi*4+0x1]
cmp    rdi,r12
mov    esi,r9d
shl    esi,0x10
or     esi,ebp
mov    DWORD PTR [r15+rdi*4],esi
add    r10,0x2
mov    ebp,ecx
mov    esi,r11d
cmp    r13,r10
