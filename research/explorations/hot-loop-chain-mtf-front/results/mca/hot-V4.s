.intel_syntax noprefix
.Lt:
movzx  r9d,BYTE PTR [r11+rcx*1]
cmp    r9,0x21
jae .Lt
shl    r9d,0x6
vpshufb xmm7,xmm2,XMMWORD PTR [r9+r8*1-0x40]
vpshufb xmm8,xmm1,XMMWORD PTR [r9+r8*1-0x30]
vpshufb xmm9,xmm2,XMMWORD PTR [r9+r8*1-0x10]
vpor   xmm2,xmm8,xmm7
vpshufb xmm8,xmm1,XMMWORD PTR [r9+r8*1-0x20]
vpor   xmm1,xmm9,xmm8
vmovd  r10d,xmm2
test   rsi,rsi
tzcnt  rcx,rsi
blsr   rsi,rsi
bzhi   rdx,rdi,rcx
shrx   rdx,rdx,rax
cmp    rdx,0x7f
ja .Lt
mov    BYTE PTR [r15],dl
mov    BYTE PTR [r15+0x1],r10b
add    r15,0x2
jmp .Lt
