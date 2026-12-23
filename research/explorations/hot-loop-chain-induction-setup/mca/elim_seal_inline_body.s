.intel_syntax noprefix
add    edi,r11d
mov    r13d,eax
and    r13d,0x7ffff
shr    eax,0x13
cmp    eax,0x1fff
cmp    rdx,r13
setb   al
cmp    r13d,0x4
test   al,al
mov    rax,QWORD PTR [rsp+0x50]
mov    eax,DWORD PTR [rax+r13*1-0x4]
mov    QWORD PTR [rsp+0x78],r12
mov    ebx,ecx
test   eax,eax
mov    QWORD PTR [rsp+0x30],rsi
mov    r12d,eax
cmp    r12d,0x10
mov    QWORD PTR [rsp+0x58],rbp
lea    rsi,[r13+0x10]
cmp    rsi,rdx
mov    rax,QWORD PTR [rsp+0x50]
movups xmm0,XMMWORD PTR [rax+r13*1]
movaps XMMWORD PTR [rsp+0x80],xmm0
mov    BYTE PTR [rsp+r12*1+0x80],cl
mov    rbp,QWORD PTR [r15+0x28]
mov    rbx,QWORD PTR [r15+0x40]
mov    r13,rbx
cmp    rbp,QWORD PTR [r15+0x18]
mov    rax,QWORD PTR [r15+0x20]
mov    rcx,rbp
shl    rcx,0x4
movaps xmm0,XMMWORD PTR [rsp+0x80]
movups XMMWORD PTR [rax+rcx*1],xmm0
inc    rbp
mov    QWORD PTR [r15+0x28],rbp
cmp    r13,QWORD PTR [r15+0x30]
inc    r12b
mov    rax,QWORD PTR [r15+0x38]
mov    BYTE PTR [rax+r13*1],r12b
inc    r13
mov    QWORD PTR [r15+0x40],r13
mov    rbp,QWORD PTR [rsp+0x58]
mov    rsi,QWORD PTR [rsp+0x30]
