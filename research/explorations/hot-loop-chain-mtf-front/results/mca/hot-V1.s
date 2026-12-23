.intel_syntax noprefix
.Lt:
movzx  r8d,BYTE PTR [r15+r11*1]
cmp    r8,0x21
jae .Lt
shl    r8d,0x6
lea    rdx,[r8+rcx*1]
add    rdx,0xffffffffffffffc0
vpshufb xmm7,xmm2,XMMWORD PTR [rdx]
vpshufb xmm8,xmm1,XMMWORD PTR [rdx+0x10]
vpshufb xmm9,xmm2,XMMWORD PTR [rdx+0x30]
vpor   xmm2,xmm8,xmm7
vpshufb xmm8,xmm1,XMMWORD PTR [rdx+0x20]
vpor   xmm1,xmm9,xmm8
vmovd  r10d,xmm2
movzx  r8d,r10b
test   rdi,rdi
tzcnt  r11,rdi
blsr   rdi,rdi
bzhi   rdx,r9,r11
shrx   rdx,rdx,rax
cmp    rdx,0x7f
ja .Lt
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],r10b
add    rsi,0x2
add    DWORD PTR [rsp+r8*4+0x1c0],edx
jmp .Lt
