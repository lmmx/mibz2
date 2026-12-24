.intel_syntax noprefix
.Lt:
movzx  r8d,BYTE PTR [r15+r11*1]
cmp    r8,0x21
jae .Lt
shl    r8d,0x6
add    r8,rcx
vperm2i128 ymm3,ymm2,ymm2,0x1
vpshufb ymm7,ymm2,YMMWORD PTR [r8-0x40]
vpshufb ymm8,ymm3,YMMWORD PTR [r8-0x20]
vpor   ymm2,ymm8,ymm7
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
mov    rax,r11
jmp .Lt
