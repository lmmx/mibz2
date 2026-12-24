.intel_syntax noprefix
.Lt:
cmp    r8,0x21
jae .Lt
shl    r8d,0x6
mov    rdx,QWORD PTR [rsp+0xd0]
vpshufb xmm2,xmm4,XMMWORD PTR [rdx+r8*1-0x40]
vmovdqa xmm8,XMMWORD PTR [rdx+r8*1-0x20]
vpshufb xmm9,xmm12,XMMWORD PTR [rdx+r8*1-0x30]
vpalignr xmm10,xmm12,xmm4,0xf
vpor   xmm4,xmm9,xmm2
vpblendvb xmm12,xmm12,xmm10,xmm8
jmp .Lt
vmovd  edx,xmm4
movzx  r9d,dl
test   rdi,rdi
je .Lt
tzcnt  r11,rdi
blsr   rdi,rdi
bzhi   rdx,QWORD PTR [rsp+0xa8],r11
shrx   r8,rdx,rcx
cmp    r8,0x11
jb .Lt
mov    rdx,r11
sub    rdx,rcx
cmp    rdx,0x16
ja .Lt
mov    rcx,QWORD PTR [rsp+0x20]
mov    rdx,QWORD PTR [rsp+0x60]
add    ecx,edx
lea    rdx,[r8+rcx*1]
cmp    rdx,QWORD PTR [rsp+0xe8]
ja .Lt
mov    edx,r8d
movabs rsi,0x204081022000000
mulx   rdx,rdx,rsi
imul   esi,r8d,0xefdfbf7f
cmp    esi,0x2040811
sbb    edx,0xffffffff
add    r14,rdx
inc    r13
mov    rdx,QWORD PTR [rsp+0x50]
sub    edx,ecx
cmp    edx,r8d
jb .Lt
cmp    r10,QWORD PTR [rsp+0x90]
je .Lt
mov    DWORD PTR [r10],ecx
lea    edx,[r9*4+0x0]
mov    esi,DWORD PTR [rsp+r9*8+0x540]
add    esi,DWORD PTR [rsp+rdx*1+0x138]
mov    DWORD PTR [r10+0x4],esi
mov    esi,r8d
shl    esi,0x8
or     esi,r9d
mov    DWORD PTR [r10+0x8],esi
inc    DWORD PTR [rsp+rdx*1+0x1a40]
add    DWORD PTR [rsp+rdx*1+0x1240],r8d
add    r10,0xc
mov    rdx,QWORD PTR [rsp+0x20]
add    edx,r8d
cmp    DWORD PTR [rsp+0x50],ecx
mov    QWORD PTR [rsp+0x20],rdx
mov    ecx,DWORD PTR [rsp+0x100]
cmova  ecx,edx
mov    DWORD PTR [rsp+0x100],ecx
jmp .Lt
mov    rcx,r11
mov    rdx,QWORD PTR [rsp+0x48]
movzx  r8d,BYTE PTR [rdx+r11*1]
