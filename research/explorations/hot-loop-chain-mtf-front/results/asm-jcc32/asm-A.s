000000000002e700 <front_screen::a::front_avx2_u8>:
push   rbp
mov    rbp,rsp
push   r15
push   r14
push   r13
push   r12
push   rbx
and    rsp,0xffffffffffffffc0
sub    rsp,0x640
mov    r11,rcx
mov    WORD PTR [rcx+0x450],0x0
mov    rax,QWORD PTR [rdi+0x100]
mov    QWORD PTR [rsp+0x40],rax
cmp    rax,0x7fffffff
seta   al
mov    QWORD PTR [rcx+0x448],0x0
cmp    rdx,0x1000000
setae  cl
or     cl,al
je     2e759 <front_screen::a::front_avx2_u8+0x59>
xor    ecx,ecx
jmp    2eb3f <front_screen::a::front_avx2_u8+0x43f>
mov    r14,rdx
mov    r12,rsi
mov    r15,rdx
shr    r15,0x6
lea    r13,[r15+0x3]
mov    QWORD PTR [r11+0x28],0x0
cmp    r13,QWORD PTR [r11+0x18]
mov    QWORD PTR [rsp+0x48],r11
mov    QWORD PTR [rsp+0x58],rdx
ja     2f665 <front_screen::a::front_avx2_u8+0xf65>
mov    QWORD PTR [r11+0x40],0x0
cmp    r13,QWORD PTR [r11+0x30]
ja     2f6aa <front_screen::a::front_avx2_u8+0xfaa>
mov    r13,QWORD PTR [r11+0x20]
mov    r8,QWORD PTR [r11+0x38]
test   r15,r15
je     2e818 <front_screen::a::front_avx2_u8+0x118>
lea    rax,[r15*8+0x0]
xor    ecx,ecx
vpbroadcastb ymm0,BYTE PTR [rip+0xfffffffffffd7ec6]        # 667e <__abi_tag+0x6382>
vpxor  xmm1,xmm1,xmm1
nop    DWORD PTR [rax+0x0]
vmovdqu ymm2,YMMWORD PTR [r12+rcx*8]
vmovdqu ymm3,YMMWORD PTR [r12+rcx*8+0x20]
vpmaxub ymm4,ymm2,ymm0
vpcmpeqb ymm4,ymm2,ymm4
vpmovmskb edx,ymm4
vpmaxub ymm4,ymm3,ymm0
vpcmpeqb ymm4,ymm3,ymm4
vpmovmskb esi,ymm4
shl    rsi,0x20
or     rsi,rdx
mov    QWORD PTR [r13+rcx*1+0x0],rsi
vpcmpeqb ymm2,ymm2,ymm1
vpmovmskb edx,ymm2
vpcmpeqb ymm2,ymm3,ymm1
vpmovmskb esi,ymm2
shl    rsi,0x20
or     rsi,rdx
not    rsi
mov    QWORD PTR [r8+rcx*1],rsi
add    rcx,0x8
cmp    rax,rcx
jne    2e7c0 <front_screen::a::front_avx2_u8+0xc0>
mov    QWORD PTR [rsp+0x30],r8
mov    rax,r14
and    rax,0x3f
je     2e845 <front_screen::a::front_avx2_u8+0x145>
mov    ecx,r14d
and    ecx,0xffffc0
cmp    eax,0x8
jae    2e84f <front_screen::a::front_avx2_u8+0x14f>
xor    esi,esi
xor    r8d,r8d
xor    edx,edx
nop    DWORD PTR [rax+rax*1+0x0]
jmp    2e985 <front_screen::a::front_avx2_u8+0x285>
xor    r8d,r8d
xor    esi,esi
jmp    2e9c5 <front_screen::a::front_avx2_u8+0x2c5>
mov    edx,r14d
and    edx,0x38
lea    rsi,[rcx+r12*1]
add    rsi,0x4
vmovdqa ymm1,YMMWORD PTR [rip+0xfffffffffffd783b]        # 60a0 <__abi_tag+0x5da4>
vpxor  xmm0,xmm0,xmm0
xor    r8d,r8d
vpbroadcastq ymm2,QWORD PTR [rip+0xfffffffffffd796b]        # 61e0 <__abi_tag+0x5ee4>
vpxor  xmm3,xmm3,xmm3
vpcmpeqd xmm5,xmm5,xmm5
vpbroadcastq ymm7,QWORD PTR [rip+0xfffffffffffd7922]        # 61a8 <__abi_tag+0x5eac>
vpbroadcastq ymm8,QWORD PTR [rip+0xfffffffffffd78f1]        # 6180 <__abi_tag+0x5e84>
vmovdqa xmm9,XMMWORD PTR [rip+0xfffffffffffd7a59]        # 62f0 <__abi_tag+0x5ff4>
vpxor  xmm10,xmm10,xmm10
vpxor  xmm4,xmm4,xmm4
vpxor  xmm6,xmm6,xmm6
data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vpaddq ymm11,ymm1,ymm2
vmovd  xmm12,DWORD PTR [rsi+r8*1-0x4]
vmovd  xmm13,DWORD PTR [rsi+r8*1]
vpcmpeqb xmm14,xmm12,xmm3
vpxor  xmm14,xmm14,xmm5
vpmovzxbq ymm14,xmm14
vpand  ymm14,ymm14,ymm7
vpcmpeqb xmm15,xmm13,xmm3
vpxor  xmm15,xmm15,xmm5
vpmovzxbq ymm15,xmm15
vpand  ymm15,ymm15,ymm7
vpsllvq ymm14,ymm14,ymm1
vpor   ymm4,ymm14,ymm4
vpsllvq ymm14,ymm15,ymm11
vpor   ymm6,ymm14,ymm6
vpminub xmm14,xmm12,xmm9
vpcmpeqb xmm12,xmm12,xmm14
vpxor  xmm12,xmm12,xmm5
vpmovzxbq ymm12,xmm12
vpand  ymm12,ymm12,ymm7
vpminub xmm14,xmm13,xmm9
vpcmpeqb xmm13,xmm13,xmm14
vpxor  xmm13,xmm13,xmm5
vpmovzxbq ymm13,xmm13
vpand  ymm13,ymm13,ymm7
vpsllvq ymm12,ymm12,ymm1
vpor   ymm0,ymm12,ymm0
vpsllvq ymm11,ymm13,ymm11
vpor   ymm10,ymm11,ymm10
add    r8,0x8
vpaddq ymm1,ymm8,ymm1
xchg   ax,ax
cmp    rdx,r8
jne    2e8b0 <front_screen::a::front_avx2_u8+0x1b0>
vpor   ymm0,ymm10,ymm0
vextracti128 xmm1,ymm0,0x1
vpor   xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpor   xmm0,xmm0,xmm1
vmovq  rsi,xmm0
vpor   ymm0,ymm6,ymm4
vextracti128 xmm1,ymm0,0x1
vpor   xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpor   xmm0,xmm0,xmm1
vmovq  r8,xmm0
cmp    eax,edx
je     2e9c5 <front_screen::a::front_avx2_u8+0x2c5>
add    rcx,r12
nop    DWORD PTR [rax+rax*1+0x0]
movzx  r9d,BYTE PTR [rcx+rdx*1]
xor    r10d,r10d
test   r9b,r9b
setne  r10b
shlx   r10,r10,rdx
or     r8,r10
xor    r10d,r10d
cmp    r9b,0x2
setae  r10b
shlx   r9,r10,rdx
inc    rdx
or     rsi,r9
nop    DWORD PTR [rax]
cmp    rax,rdx
jne    2e990 <front_screen::a::front_avx2_u8+0x290>
bts    r8,rax
mov    QWORD PTR [r13+r15*8+0x0],rsi
mov    rcx,QWORD PTR [rsp+0x30]
mov    QWORD PTR [rcx+r15*8],r8
mov    QWORD PTR [r13+r15*8+0x8],0x0
mov    QWORD PTR [rcx+r15*8+0x8],0x0
mov    QWORD PTR [r13+r15*8+0x10],0x0
mov    QWORD PTR [rcx+r15*8+0x10],0x0
lea    rax,[r15+0x3]
mov    QWORD PTR [r11+0x28],rax
mov    QWORD PTR [r11+0x40],rax
vmovups xmm0,XMMWORD PTR [rdi]
vmovaps XMMWORD PTR [rsp+0x60],xmm0
vmovups xmm0,XMMWORD PTR [rdi+0x10]
vmovaps YMMWORD PTR [rsp+0x80],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xe0]
vmovaps YMMWORD PTR [rsp+0x180],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xc0]
vmovaps YMMWORD PTR [rsp+0x160],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xa0]
vmovaps YMMWORD PTR [rsp+0x140],ymm0
vmovdqu ymm0,YMMWORD PTR [rdi+0x20]
vmovdqu ymm1,YMMWORD PTR [rdi+0x40]
vmovups ymm2,YMMWORD PTR [rdi+0x60]
mov    QWORD PTR [rsp+0xb0],rdi
vmovdqu ymm3,YMMWORD PTR [rdi+0x80]
vmovdqa YMMWORD PTR [rsp+0x120],ymm3
vmovaps YMMWORD PTR [rsp+0x100],ymm2
vmovdqa YMMWORD PTR [rsp+0xe0],ymm1
vmovdqa YMMWORD PTR [rsp+0xc0],ymm0
movabs rax,0x204081022000000
mov    rdx,QWORD PTR [rsp+0x40]
mulx   rax,rax,rax
mov    QWORD PTR [r11+0x10],0x0
mov    QWORD PTR [rsp+0x38],rax
lea    rdx,[r14+rax*1]
add    rdx,0x3
xchg   ax,ax
cmp    rdx,QWORD PTR [r11]
ja     2f6ee <front_screen::a::front_avx2_u8+0xfee>
mov    QWORD PTR [rsp+0x30],rcx
mov    QWORD PTR [rsp+0x78],r13
mov    rax,QWORD PTR [r11+0x8]
mov    QWORD PTR [rsp+0x50],rax
lea    rdi,[rsp+0x200]
xor    r13d,r13d
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x48799]        # 77290 <memset@GLIBC_2.2.5>
mov    rdx,QWORD PTR [rsp+0x78]
mov    rax,QWORD PTR [rdx]
nop
test   rax,rax
je     2ec1e <front_screen::a::front_avx2_u8+0x51e>
mov    rsi,QWORD PTR [rsp+0x30]
vmovdqa ymm10,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x60]
tzcnt  r11,rax
blsr   rdi,rax
mov    rax,r13
shl    rax,0x6
or     rax,r11
xor    r8d,r8d
cmp    rax,0x15
jbe    2eb54 <front_screen::a::front_avx2_u8+0x454>
xor    ecx,ecx
mov    rdx,rbx
mov    rax,rcx
lea    rsp,[rbp-0x28]
pop    rbx
pop    r12
pop    r13
pop    r14
pop    r15
pop    rbp
vzeroupper
ret
inc    QWORD PTR [rsp+0x38]
inc    rax
bzhi   rdx,QWORD PTR [rsi],rax
dec    rdx
mov    QWORD PTR [rsp+0x70],r15
je     2ec78 <front_screen::a::front_avx2_u8+0x578>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rcx,rdx
sub    rcx,rax
shr    rcx,1
add    rcx,rax
shr    rcx,0x6
movabs r9,0x7efdfbf7efdfbf7f
imul   r9,rdx
movabs rsi,0x204081020408102
xor    eax,eax
cmp    r9,rsi
seta   al
add    rax,rcx
xor    ecx,ecx
sub    rax,0x1
cmovb  rax,rcx
nop    DWORD PTR [rax+rax*1+0x0]
cmp    rdx,QWORD PTR [rsp+0x40]
ja     2eb3c <front_screen::a::front_avx2_u8+0x43c>
sub    QWORD PTR [rsp+0x38],rax
jb     2eb3c <front_screen::a::front_avx2_u8+0x43c>
vmovd  eax,xmm2
movzx  eax,al
add    DWORD PTR [rsp+rax*4+0x200],edx
shl    eax,0x8
mov    rsi,QWORD PTR [rsp+0x50]
mov    rcx,rdx
nop
cmp    rcx,0x7f
mov    r10d,0x7f
cmovb  r10,rcx
lea    r9d,[r10+rax*1]
mov    WORD PTR [rsi],r9w
add    rsi,0x2
sub    rcx,r10
jne    2ebf0 <front_screen::a::front_avx2_u8+0x4f0>
mov    r15,QWORD PTR [rsp+0x70]
test   r8b,r8b
jne    2ec89 <front_screen::a::front_avx2_u8+0x589>
jmp    2f0fb <front_screen::a::front_avx2_u8+0x9fb>
mov    r8b,0x1
test   r15,r15
vmovdqa xmm2,XMMWORD PTR [rsp+0x60]
je     2f625 <front_screen::a::front_avx2_u8+0xf25>
mov    rcx,r15
neg    rcx
mov    r13d,0x1
xor    edi,edi
mov    rsi,QWORD PTR [rsp+0x30]
vmovdqa ymm10,YMMWORD PTR [rsp+0x80]
nop    DWORD PTR [rax+0x0]
mov    rax,QWORD PTR [rdx+r13*8]
test   rax,rax
jne    2eb1d <front_screen::a::front_avx2_u8+0x41d>
lea    rax,[rcx+r13*1]
inc    rax
inc    r13
cmp    rax,0x1
jne    2ec50 <front_screen::a::front_avx2_u8+0x550>
mov    r13,r15
mov    rax,r14
jmp    2eb34 <front_screen::a::front_avx2_u8+0x434>
mov    rsi,QWORD PTR [rsp+0x50]
nop    DWORD PTR [rax]
test   r8b,r8b
je     2f0fb <front_screen::a::front_avx2_u8+0x9fb>
vpmovzxdq ymm0,XMMWORD PTR [rsp+0x200]
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x210]
vpmovzxdq ymm2,XMMWORD PTR [rsp+0x220]
vpmovzxdq ymm3,XMMWORD PTR [rsp+0x230]
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x240]
vpaddq ymm0,ymm0,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x250]
vpaddq ymm1,ymm1,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x260]
vpaddq ymm2,ymm2,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x270]
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x280]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x290]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x2a0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x2b0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x2c0]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2d0]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2e0]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2f0]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x300]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x310]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x320]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x330]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x340]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x350]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x360]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x370]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x380]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x390]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x3a0]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x3b0]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x3c0]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x3d0]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x3e0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x3f0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x400]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x410]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x420]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x430]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x440]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x450]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x460]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x470]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x480]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x490]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x4a0]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x4b0]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x4c0]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x4d0]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x4e0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x4f0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x500]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x510]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x520]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x530]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x540]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x550]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x560]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x570]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x580]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x590]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x5a0]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x5b0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x5c0]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x5d0]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpaddq ymm1,ymm1,ymm4
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x5e0]
vpaddq ymm1,ymm6,ymm1
vpaddq ymm1,ymm2,ymm1
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x5f0]
vpaddq ymm1,ymm7,ymm1
vpaddq ymm1,ymm3,ymm1
vpaddq ymm0,ymm1,ymm0
vextracti128 xmm1,ymm0,0x1
vpaddq xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpaddq xmm0,xmm0,xmm1
vmovq  r14,xmm0
nop    DWORD PTR [rax]
cmp    r14,QWORD PTR [rsp+0x40]
ja     2eb3a <front_screen::a::front_avx2_u8+0x43a>
sub    rsi,QWORD PTR [rsp+0x50]
sar    rsi,1
mov    rbx,QWORD PTR [rsp+0x48]
mov    QWORD PTR [rbx+0x10],rsi
lea    rdi,[rbx+0x48]
lea    rsi,[rsp+0x200]
mov    edx,0x400
vzeroupper
call   QWORD PTR [rip+0x48242]        # 77298 <memcpy@GLIBC_2.14>
mov    r11,rbx
cmp    r14,0x1000000
setb   BYTE PTR [rbx+0x450]
mov    QWORD PTR [rbx+0x448],r14
mov    rcx,QWORD PTR [rsp+0xb0]
movzx  esi,WORD PTR [rcx+0x108]
xor    eax,eax
mov    rdi,rsi
sub    rdi,0x1
mov    edx,0x0
cmovae rdx,rdi
cmp    rdx,0x100
ja     2f64e <front_screen::a::front_avx2_u8+0xf4e>
vpxor  xmm0,xmm0,xmm0
vmovdqa YMMWORD PTR [rsp+0x1e0],ymm0
mov    al,0x1
cmp    si,0x2
jb     2f64e <front_screen::a::front_avx2_u8+0xf4e>
xor    esi,esi
mov    edi,0x1
nop    DWORD PTR [rax+0x0]
movzx  r9d,BYTE PTR [rcx+rsi*1]
mov    r8d,r9d
shr    r8d,0x6
mov    r10,QWORD PTR [rsp+r8*8+0x1e0]
bt     r10,r9
jb     2f64c <front_screen::a::front_avx2_u8+0xf4c>
shlx   r9,rdi,r9
or     r9,r10
mov    QWORD PTR [rsp+r8*8+0x1e0],r9
inc    rsi
cmp    rdx,rsi
jne    2f0c0 <front_screen::a::front_avx2_u8+0x9c0>
jmp    2f64e <front_screen::a::front_avx2_u8+0xf4e>
mov    QWORD PTR [rsp+0x80],rdx
neg    r15
lea    r9,[rip+0xfffffffffffda3b3]        # 94c0 <front_screen::variants::v5w::STEPS>
vmovdqa ymm0,YMMWORD PTR [rip+0xfffffffffffd704b]        # 6160 <__abi_tag+0x5e64>
vmovdqa ymm3,YMMWORD PTR [rip+0xfffffffffffd6f63]        # 6080 <__abi_tag+0x5d84>
vmovdqa ymm4,YMMWORD PTR [rip+0xfffffffffffd6ffb]        # 6120 <__abi_tag+0x5e24>
vmovdqa ymm5,YMMWORD PTR [rip+0xfffffffffffd6f13]        # 6040 <__abi_tag+0x5d44>
vmovdqa ymm6,YMMWORD PTR [rip+0xfffffffffffd6fcb]        # 6100 <__abi_tag+0x5e04>
mov    rcx,r11
mov    QWORD PTR [rsp+0xa8],r15
jmp    2f170 <front_screen::a::front_avx2_u8+0xa70>
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],r10b
add    rsi,0x2
add    DWORD PTR [rsp+r8*4+0x200],edx
test   r11b,r11b
mov    rcx,QWORD PTR [rsp+0x60]
jne    2ec89 <front_screen::a::front_avx2_u8+0x589>
mov    rax,r13
shl    rax,0x6
mov    QWORD PTR [rsp+0x60],rax
lea    r11,[r12+rax*1]
mov    rax,QWORD PTR [rsp+0x30]
mov    r15,QWORD PTR [rax+r13*8]
shr    r15,1
nop    DWORD PTR [rax+0x0]
movzx  edx,BYTE PTR [r11+rcx*1]
cmp    rdx,0x21
jae    2f1e0 <front_screen::a::front_avx2_u8+0xae0>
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
jne    2f3b2 <front_screen::a::front_avx2_u8+0xcb2>
jmp    2f4c0 <front_screen::a::front_avx2_u8+0xdc0>
nop    WORD PTR [rax+rax*1+0x0]
mov    r8d,edx
movzx  eax,BYTE PTR [rsp+rdx*1+0x9f]
add    rdx,0xffffffffffffffdf
vinserti128 ymm9,ymm10,xmm10,0x1
cmp    r8b,0x40
ja     2f240 <front_screen::a::front_avx2_u8+0xb40>
vmovdqa ymm7,YMMWORD PTR [rsp+0xc0]
inc    dl
vmovd  xmm8,edx
vpbroadcastb ymm8,xmm8
vpcmpgtb ymm8,ymm8,ymm0
vperm2i128 ymm9,ymm9,ymm7,0x21
vpalignr ymm9,ymm7,ymm9,0xf
vpblendvb ymm7,ymm7,ymm9,ymm8
vmovdqa YMMWORD PTR [rsp+0xc0],ymm7
jmp    2f38d <front_screen::a::front_avx2_u8+0xc8d>
data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vmovd  xmm7,edx
vpbroadcastb ymm7,xmm7
vmovdqa ymm11,YMMWORD PTR [rsp+0xc0]
vmovdqa ymm12,YMMWORD PTR [rsp+0xe0]
vmovdqa ymm13,YMMWORD PTR [rsp+0x100]
vmovdqa ymm14,YMMWORD PTR [rsp+0x120]
vmovdqa ymm1,ymm10
vmovdqa ymm10,YMMWORD PTR [rsp+0x140]
vmovdqa ymm8,YMMWORD PTR [rsp+0x160]
vpmaxub ymm15,ymm7,ymm0
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm9,ymm9,ymm11,0x21
vpalignr ymm9,ymm11,ymm9,0xf
vpblendvb ymm9,ymm11,ymm9,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffd6dbb]        # 6060 <__abi_tag+0x5d64>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm11,ymm11,ymm12,0x21
vpalignr ymm11,ymm12,ymm11,0xf
vpblendvb ymm11,ymm11,ymm12,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffd6e1d]        # 60e0 <__abi_tag+0x5de4>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm12,ymm12,ymm13,0x21
vpalignr ymm12,ymm13,ymm12,0xf
vpblendvb ymm12,ymm12,ymm13,ymm15
vpminub ymm15,ymm7,ymm3
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm13,ymm13,ymm14,0x21
vpalignr ymm13,ymm14,ymm13,0xf
vpblendvb ymm13,ymm13,ymm14,ymm15
vpminub ymm15,ymm7,ymm4
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm14,ymm14,ymm10,0x21
vpalignr ymm14,ymm10,ymm14,0xf
vpblendvb ymm14,ymm14,ymm10,ymm15
vpminub ymm15,ymm7,ymm5
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm10,ymm10,ymm8,0x21
vpalignr ymm10,ymm8,ymm10,0xf
vpblendvb ymm10,ymm10,ymm8,ymm15
vpminub ymm15,ymm7,ymm6
vpcmpeqb ymm7,ymm15,ymm7
vmovdqa ymm15,YMMWORD PTR [rsp+0x180]
vperm2i128 ymm8,ymm8,ymm15,0x21
vpalignr ymm8,ymm15,ymm8,0xf
vpblendvb ymm7,ymm8,ymm15,ymm7
vmovdqa YMMWORD PTR [rsp+0xc0],ymm9
vmovdqa YMMWORD PTR [rsp+0xe0],ymm11
vmovdqa YMMWORD PTR [rsp+0x100],ymm12
vmovdqa YMMWORD PTR [rsp+0x120],ymm13
vmovdqa YMMWORD PTR [rsp+0x140],ymm14
vmovdqa YMMWORD PTR [rsp+0x160],ymm10
vmovdqa ymm10,ymm1
vmovdqa YMMWORD PTR [rsp+0x180],ymm7
vpalignr xmm10,xmm10,xmm2,0xf
vpslldq xmm7,xmm2,0x1
vmovd  xmm8,eax
vpor   xmm2,xmm8,xmm7
vmovd  r10d,xmm2
movzx  r8d,r10b
test   rdi,rdi
je     2f4c0 <front_screen::a::front_avx2_u8+0xdc0>
tzcnt  rax,rdi
blsr   rdi,rdi
bzhi   rdx,r15,rax
shrx   rdx,rdx,rcx
cmp    rdx,0x7f
ja     2f3e6 <front_screen::a::front_avx2_u8+0xce6>
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],r10b
add    rsi,0x2
add    DWORD PTR [rsp+r8*4+0x200],edx
mov    rcx,rax
jmp    2f190 <front_screen::a::front_avx2_u8+0xa90>
mov    r10,rax
sub    r10,rcx
cmp    r10,0x16
ja     2f645 <front_screen::a::front_avx2_u8+0xf45>
mov    QWORD PTR [rsp+0xb8],r11
mov    r11,r12
mov    r14,QWORD PTR [rsp+0x40]
movabs rcx,0x4081020408102041
mulx   rcx,rcx,rcx
shr    rcx,0x5
mov    r10,rdx
movabs rbx,0x7efdfbf7efdfbf7f
imul   r10,rbx
xor    ebx,ebx
movabs r12,0x204081020408102
cmp    r10,r12
seta   bl
add    rcx,rbx
dec    rcx
mov    r10,QWORD PTR [rsp+0x38]
sub    r10,rcx
jb     2f645 <front_screen::a::front_avx2_u8+0xf45>
mov    QWORD PTR [rsp+0x38],r10
mov    r10,QWORD PTR [rsp+0x80]
add    r10,rdx
mov    ecx,0x0
mov    QWORD PTR [rsp+0x80],r10
cmp    r10,r14
mov    r14,QWORD PTR [rsp+0x58]
ja     2eb3c <front_screen::a::front_avx2_u8+0x43c>
mov    r12,r11
add    DWORD PTR [rsp+r8*4+0x200],edx
shl    r8d,0x8
nop    WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    ecx,0x7f
cmovb  rcx,rdx
lea    r10d,[rcx+r8*1]
mov    WORD PTR [rsi],r10w
add    rsi,0x2
sub    rdx,rcx
jne    2f490 <front_screen::a::front_avx2_u8+0xd90>
mov    rcx,rax
mov    r11,QWORD PTR [rsp+0xb8]
jmp    2f190 <front_screen::a::front_avx2_u8+0xa90>
xchg   ax,ax
mov    rax,QWORD PTR [rsp+0x60]
add    rcx,rax
mov    r11b,0x1
mov    rdi,QWORD PTR [rsp+0x70]
cmp    r13,rdi
je     2f512 <front_screen::a::front_avx2_u8+0xe12>
inc    r13
mov    rdx,0xffffffffffffffc0
sub    rdx,rax
mov    r15,QWORD PTR [rsp+0xa8]
nop    WORD PTR [rax+rax*1+0x0]
mov    rax,QWORD PTR [rsp+0x78]
mov    rax,QWORD PTR [rax+r13*8]
test   rax,rax
jne    2f52b <front_screen::a::front_avx2_u8+0xe2b>
add    rdx,0xffffffffffffffc0
lea    rax,[r15+r13*1]
inc    rax
inc    r13
cmp    rax,0x1
jne    2f4f0 <front_screen::a::front_avx2_u8+0xdf0>
mov    r13,rdi
mov    rax,r14
xor    edi,edi
sub    rax,rcx
nop    DWORD PTR [rax]
cmp    rax,0x16
jbe    2f550 <front_screen::a::front_avx2_u8+0xe50>
jmp    2f645 <front_screen::a::front_avx2_u8+0xf45>
tzcnt  r11,rax
blsr   rdi,rax
mov    QWORD PTR [rsp+0x60],r11
mov    rax,r11
sub    rax,rdx
xor    r11d,r11d
sub    rax,rcx
cmp    rax,0x16
ja     2f645 <front_screen::a::front_avx2_u8+0xf45>
inc    rcx
mov    rdx,rcx
shr    rdx,0x3
and    cl,0x7
mov    r15,QWORD PTR [rsp+0x30]
shrx   rcx,QWORD PTR [r15+rdx*1],rcx
bzhi   rdx,rcx,rax
cmp    rdx,0x7f
jbe    2f150 <front_screen::a::front_avx2_u8+0xa50>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rcx,rdx
sub    rcx,rax
shr    rcx,1
add    rcx,rax
shr    rcx,0x6
mov    rax,rdx
movabs r10,0x7efdfbf7efdfbf7f
imul   rax,r10
xor    r10d,r10d
movabs r15,0x204081020408102
cmp    rax,r15
seta   r10b
lea    rax,[rcx+r10*1]
dec    rax
sub    QWORD PTR [rsp+0x38],rax
jb     2f645 <front_screen::a::front_avx2_u8+0xf45>
mov    rax,QWORD PTR [rsp+0x80]
add    rax,rdx
mov    ecx,0x0
mov    QWORD PTR [rsp+0x80],rax
cmp    rax,QWORD PTR [rsp+0x40]
ja     2eb3c <front_screen::a::front_avx2_u8+0x43c>
add    DWORD PTR [rsp+r8*4+0x200],edx
shl    r8d,0x8
nop    DWORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    ecx,[rax+r8*1]
mov    WORD PTR [rsi],cx
add    rsi,0x2
sub    rdx,rax
jne    2f600 <front_screen::a::front_avx2_u8+0xf00>
nop    DWORD PTR [rax]
jmp    2f162 <front_screen::a::front_avx2_u8+0xa62>
xor    edi,edi
mov    r13,r15
mov    rax,r14
mov    rsi,QWORD PTR [rsp+0x30]
vmovdqa ymm10,YMMWORD PTR [rsp+0x80]
nop    DWORD PTR [rax+rax*1+0x0]
jmp    2eb34 <front_screen::a::front_avx2_u8+0x434>
xor    ecx,ecx
jmp    2eb3c <front_screen::a::front_avx2_u8+0x43c>
xor    eax,eax
mov    rbx,r14
mov    BYTE PTR [r11+0x451],al
mov    ecx,0x1
nop    DWORD PTR [rax]
jmp    2eb3c <front_screen::a::front_avx2_u8+0x43c>
lea    rax,[r11+0x18]
mov    ecx,0x8
mov    r8d,0x8
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r13
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x48]
mov    rdi,rbx
mov    r14,QWORD PTR [rsp+0x58]
mov    QWORD PTR [r11+0x40],0x0
nop    DWORD PTR [rax+0x0]
cmp    r13,QWORD PTR [r11+0x30]
jbe    2e798 <front_screen::a::front_avx2_u8+0x98>
lea    rax,[r11+0x30]
mov    ecx,0x8
mov    r8d,0x8
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r13
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x48]
mov    rdi,rbx
mov    r14,QWORD PTR [rsp+0x58]
mov    r13,QWORD PTR [r11+0x20]
mov    r8,QWORD PTR [r11+0x38]
xchg   ax,ax
test   r15,r15
jne    2e7a5 <front_screen::a::front_avx2_u8+0xa5>
jmp    2e818 <front_screen::a::front_avx2_u8+0x118>
mov    ecx,0x2
mov    r8d,0x2
mov    rdi,r11
xor    esi,esi
vzeroupper
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x48]
mov    r13,QWORD PTR [r11+0x20]
mov    rcx,QWORD PTR [r11+0x38]
jmp    2eac9 <front_screen::a::front_avx2_u8+0x3c9>
int3
int3
int3
int3
int3
int3
int3
int3
