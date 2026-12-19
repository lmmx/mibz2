.intel_syntax noprefix
.Lt:
movzx  edx,BYTE PTR [r11+rcx*1]
cmp    rdx,0x21
jae .Lt
shl    edx,0x6
vpshufb xmm7,xmm2,XMMWORD PTR [rdx+r9*1-0x40]
vpshufb xmm8,xmm10,XMMWORD PTR [rdx+r9*1-0x30]
vpshufb xmm9,xmm2,XMMWORD PTR [rdx+r9*1-0x10]
vpor   xmm2,xmm8,xmm7
vpshufb xmm8,xmm10,XMMWORD PTR [rdx+r9*1-0x20]
vpor   xmm10,xmm9,xmm8
vmovd  r10d,xmm2
movzx  r8d,r10b
test   rdi,rdi
tzcnt  rax,rdi
blsr   rdi,rdi
bzhi   rdx,r15,rax
shrx   rdx,rdx,rcx
cmp    rdx,0x7f
ja .Lt
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],r10b
add    rsi,0x2
add    DWORD PTR [rsp+r8*4+0x200],edx
mov    rcx,rax
jmp .Lt
