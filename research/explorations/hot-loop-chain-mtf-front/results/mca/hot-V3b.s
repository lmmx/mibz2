.intel_syntax noprefix
.Lt:
movzx  edx,BYTE PTR [r15+r11*1]
cmp    rdx,0x21
jae .Lt
shl    edx,0x6
vpshufb xmm7,xmm2,XMMWORD PTR [rdx+r9*1-0x40]
vmovdqa xmm8,XMMWORD PTR [rdx+r9*1-0x20]
vpshufb xmm9,xmm1,XMMWORD PTR [rdx+r9*1-0x30]
vpalignr xmm10,xmm1,xmm2,0xf
vpor   xmm2,xmm9,xmm7
vpblendvb xmm1,xmm1,xmm10,xmm8
vmovd  ecx,xmm2
movzx  r10d,cl
test   rdi,rdi
tzcnt  r11,rdi
blsr   rdi,rdi
bzhi   rdx,r8,r11
shrx   rdx,rdx,rax
cmp    rdx,0x7f
ja .Lt
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],cl
add    rsi,0x2
add    DWORD PTR [rsp+r10*4+0x200],edx
jmp .Lt
