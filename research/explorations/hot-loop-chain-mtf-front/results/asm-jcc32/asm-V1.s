000000000001e160 <front_screen::variants::v::front::<1>>:
push   rbp
mov    rbp,rsp
push   r15
push   r14
push   r13
push   r12
push   rbx
and    rsp,0xffffffffffffffc0
sub    rsp,0x600
mov    r11,rcx
mov    WORD PTR [rcx+0x450],0x0
mov    rax,QWORD PTR [rdi+0x100]
mov    QWORD PTR [rsp+0x10],rax
cmp    rax,0x7fffffff
seta   al
mov    QWORD PTR [rcx+0x448],0x0
cmp    rdx,0x1000000
setae  cl
or     cl,al
je     1e1b9 <front_screen::variants::v::front::<1>+0x59>
xor    eax,eax
jmp    1e56d <front_screen::variants::v::front::<1>+0x40d>
mov    r12,rsi
mov    r15,rdx
shr    r15,0x6
lea    r13,[r15+0x3]
mov    QWORD PTR [r11+0x28],0x0
cmp    r13,QWORD PTR [r11+0x18]
mov    QWORD PTR [rsp+0x18],r11
ja     1f0ac <front_screen::variants::v::front::<1>+0xf4c>
mov    QWORD PTR [r11+0x40],0x0
cmp    r13,QWORD PTR [r11+0x30]
ja     1f0eb <front_screen::variants::v::front::<1>+0xf8b>
mov    r14,QWORD PTR [r11+0x20]
mov    rbx,QWORD PTR [r11+0x38]
test   r15,r15
je     1e277 <front_screen::variants::v::front::<1>+0x117>
lea    rax,[r15*8+0x0]
xor    ecx,ecx
vpbroadcastb ymm0,BYTE PTR [rip+0xfffffffffffe8464]        # 6674 <__abi_tag+0x6378>
vpxor  xmm1,xmm1,xmm1
data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vmovdqu ymm2,YMMWORD PTR [r12+rcx*8]
vmovdqu ymm3,YMMWORD PTR [r12+rcx*8+0x20]
vpmaxub ymm4,ymm2,ymm0
vpcmpeqb ymm4,ymm2,ymm4
vpmovmskb r8d,ymm4
vpmaxub ymm4,ymm3,ymm0
vpcmpeqb ymm4,ymm3,ymm4
vpmovmskb esi,ymm4
shl    rsi,0x20
or     rsi,r8
mov    QWORD PTR [r14+rcx*1],rsi
vpcmpeqb ymm2,ymm2,ymm1
vpmovmskb r8d,ymm2
vpcmpeqb ymm2,ymm3,ymm1
vpmovmskb esi,ymm2
shl    rsi,0x20
or     rsi,r8
not    rsi
mov    QWORD PTR [rbx+rcx*1],rsi
add    rcx,0x8
cmp    rax,rcx
jne    1e220 <front_screen::variants::v::front::<1>+0xc0>
mov    rax,rdx
and    rax,0x3f
mov    QWORD PTR [rsp],rdx
je     1e29d <front_screen::variants::v::front::<1>+0x13d>
mov    ecx,edx
and    ecx,0xffffc0
cmp    eax,0x8
jae    1e2a7 <front_screen::variants::v::front::<1>+0x147>
xor    esi,esi
xor    r8d,r8d
xor    edx,edx
jmp    1e3d3 <front_screen::variants::v::front::<1>+0x273>
xor    r8d,r8d
xor    esi,esi
jmp    1e412 <front_screen::variants::v::front::<1>+0x2b2>
and    edx,0x38
lea    rsi,[rcx+r12*1]
add    rsi,0x4
vmovdqa ymm1,YMMWORD PTR [rip+0xfffffffffffe7de6]        # 60a0 <__abi_tag+0x5da4>
vpxor  xmm0,xmm0,xmm0
xor    r8d,r8d
vpbroadcastq ymm2,QWORD PTR [rip+0xfffffffffffe7f16]        # 61e0 <__abi_tag+0x5ee4>
vpxor  xmm3,xmm3,xmm3
vpcmpeqd xmm5,xmm5,xmm5
vpbroadcastq ymm7,QWORD PTR [rip+0xfffffffffffe7ecd]        # 61a8 <__abi_tag+0x5eac>
vpbroadcastq ymm8,QWORD PTR [rip+0xfffffffffffe7e9c]        # 6180 <__abi_tag+0x5e84>
vmovdqa xmm9,XMMWORD PTR [rip+0xfffffffffffe8004]        # 62f0 <__abi_tag+0x5ff4>
vpxor  xmm10,xmm10,xmm10
vpxor  xmm4,xmm4,xmm4
vpxor  xmm6,xmm6,xmm6
nop    DWORD PTR [rax+0x0]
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
cmp    rdx,r8
jne    1e300 <front_screen::variants::v::front::<1>+0x1a0>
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
je     1e412 <front_screen::variants::v::front::<1>+0x2b2>
add    rcx,r12
cs nop WORD PTR [rax+rax*1+0x0]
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
cmp    rax,rdx
jne    1e3e0 <front_screen::variants::v::front::<1>+0x280>
bts    r8,rax
mov    QWORD PTR [r14+r15*8],rsi
mov    QWORD PTR [rbx+r15*8],r8
mov    QWORD PTR [r14+r15*8+0x8],0x0
mov    QWORD PTR [rbx+r15*8+0x8],0x0
mov    QWORD PTR [r14+r15*8+0x10],0x0
mov    QWORD PTR [rbx+r15*8+0x10],0x0
mov    QWORD PTR [r11+0x28],r13
mov    QWORD PTR [r11+0x40],r13
vmovups xmm0,XMMWORD PTR [rdi]
vmovaps XMMWORD PTR [rsp+0x30],xmm0
vmovups xmm0,XMMWORD PTR [rdi+0x10]
vmovaps YMMWORD PTR [rsp+0x40],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xe0]
vmovaps YMMWORD PTR [rsp+0x140],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xc0]
vmovaps YMMWORD PTR [rsp+0x120],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xa0]
vmovaps YMMWORD PTR [rsp+0x100],ymm0
vmovdqu ymm0,YMMWORD PTR [rdi+0x20]
vmovups ymm1,YMMWORD PTR [rdi+0x40]
vmovups ymm2,YMMWORD PTR [rdi+0x60]
mov    QWORD PTR [rsp+0x70],rdi
vmovdqu ymm3,YMMWORD PTR [rdi+0x80]
vmovdqa YMMWORD PTR [rsp+0xe0],ymm3
vmovaps YMMWORD PTR [rsp+0xc0],ymm2
vmovaps YMMWORD PTR [rsp+0xa0],ymm1
vmovdqa YMMWORD PTR [rsp+0x80],ymm0
movabs rax,0x204081022000000
mov    rdx,QWORD PTR [rsp+0x10]
mulx   rcx,rcx,rax
mov    QWORD PTR [r11+0x10],0x0
mov    rax,QWORD PTR [rsp]
mov    QWORD PTR [rsp+0x8],rcx
lea    rdx,[rax+rcx*1]
add    rdx,0x3
nop
cmp    rdx,QWORD PTR [r11]
ja     1f12e <front_screen::variants::v::front::<1>+0xfce>
mov    rax,QWORD PTR [r11+0x8]
mov    QWORD PTR [rsp+0x20],rax
lea    rdi,[rsp+0x1c0]
xor    r13d,r13d
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x58d63]        # 77290 <memset@GLIBC_2.2.5>
mov    rax,QWORD PTR [r14]
test   rax,rax
je     1e651 <front_screen::variants::v::front::<1>+0x4f1>
vmovdqa ymm1,YMMWORD PTR [rsp+0x40]
vmovdqa xmm2,XMMWORD PTR [rsp+0x30]
tzcnt  r11,rax
blsr   rdi,rax
mov    rax,r13
shl    rax,0x6
or     rax,r11
xor    r8d,r8d
nop    DWORD PTR [rax+0x0]
cmp    rax,0x15
jbe    1e57f <front_screen::variants::v::front::<1>+0x41f>
xor    eax,eax
mov    rdx,QWORD PTR [rsp+0x68]
lea    rsp,[rbp-0x28]
pop    rbx
pop    r12
pop    r13
pop    r14
pop    r15
pop    rbp
vzeroupper
ret
inc    QWORD PTR [rsp+0x8]
inc    rax
bzhi   rdx,QWORD PTR [rbx],rax
dec    rdx
mov    QWORD PTR [rsp+0x28],r15
je     1e6a9 <front_screen::variants::v::front::<1>+0x549>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rsi,rdx
sub    rsi,rax
shr    rsi,1
add    rsi,rax
shr    rsi,0x6
movabs rax,0x7efdfbf7efdfbf7f
imul   rax,rdx
movabs r9,0x204081020408102
xor    r10d,r10d
cmp    rax,r9
seta   r10b
add    r10,rsi
xor    eax,eax
sub    r10,0x1
cmovb  r10,rax
cmp    rdx,QWORD PTR [rsp+0x10]
ja     1e568 <front_screen::variants::v::front::<1>+0x408>
mov    rcx,rdx
sub    QWORD PTR [rsp+0x8],r10
nop    DWORD PTR [rax+rax*1+0x0]
jb     1e568 <front_screen::variants::v::front::<1>+0x408>
vmovd  eax,xmm2
movzx  eax,al
mov    rdx,rcx
add    DWORD PTR [rsp+rax*4+0x1c0],edx
shl    eax,0x8
mov    rsi,QWORD PTR [rsp+0x20]
nop
cmp    rdx,0x7f
mov    r9d,0x7f
cmovb  r9,rdx
lea    r10d,[r9+rax*1]
mov    WORD PTR [rsi],r10w
add    rsi,0x2
sub    rdx,r9
jne    1e620 <front_screen::variants::v::front::<1>+0x4c0>
mov    r15,QWORD PTR [rsp+0x28]
mov    rdx,rcx
test   r8b,r8b
jne    1e6b7 <front_screen::variants::v::front::<1>+0x557>
jmp    1eb3b <front_screen::variants::v::front::<1>+0x9db>
mov    r8b,0x1
test   r15,r15
je     1f073 <front_screen::variants::v::front::<1>+0xf13>
mov    rcx,r15
neg    rcx
mov    r13d,0x1
xor    edi,edi
vmovdqa ymm1,YMMWORD PTR [rsp+0x40]
vmovdqa xmm2,XMMWORD PTR [rsp+0x30]
nop    WORD PTR [rax+rax*1+0x0]
mov    rax,QWORD PTR [r14+r13*8]
test   rax,rax
jne    1e545 <front_screen::variants::v::front::<1>+0x3e5>
lea    rax,[rcx+r13*1]
inc    rax
inc    r13
cmp    rax,0x1
jne    1e680 <front_screen::variants::v::front::<1>+0x520>
mov    r13,r15
mov    rax,QWORD PTR [rsp]
jmp    1e55c <front_screen::variants::v::front::<1>+0x3fc>
mov    rsi,QWORD PTR [rsp+0x20]
test   r8b,r8b
je     1eb3b <front_screen::variants::v::front::<1>+0x9db>
vpmovzxdq ymm0,XMMWORD PTR [rsp+0x1c0]
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x1d0]
vpmovzxdq ymm2,XMMWORD PTR [rsp+0x1e0]
vpmovzxdq ymm3,XMMWORD PTR [rsp+0x1f0]
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x200]
vpaddq ymm0,ymm0,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x210]
vpaddq ymm1,ymm1,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x220]
vpaddq ymm2,ymm2,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x230]
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x240]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x250]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x260]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x270]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x280]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x290]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2a0]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2b0]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2c0]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x2d0]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x2e0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x2f0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x300]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x310]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x320]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x330]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x340]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x350]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x360]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x370]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x380]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x390]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x3a0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x3b0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x3c0]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x3d0]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x3e0]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x3f0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x400]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x410]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x420]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x430]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x440]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x450]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x460]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x470]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x480]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x490]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x4a0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x4b0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x4c0]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x4d0]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x4e0]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x4f0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x500]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x510]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x520]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x530]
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
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpaddq ymm1,ymm1,ymm4
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x5a0]
vpaddq ymm1,ymm6,ymm1
vpaddq ymm1,ymm2,ymm1
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x5b0]
vpaddq ymm1,ymm7,ymm1
vpaddq ymm1,ymm3,ymm1
vpaddq ymm0,ymm1,ymm0
vextracti128 xmm1,ymm0,0x1
vpaddq xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpaddq xmm0,xmm0,xmm1
vmovq  r14,xmm0
cmp    r14,QWORD PTR [rsp+0x10]
ja     1e566 <front_screen::variants::v::front::<1>+0x406>
sub    rsi,QWORD PTR [rsp+0x20]
sar    rsi,1
mov    rbx,QWORD PTR [rsp+0x18]
mov    QWORD PTR [rbx+0x10],rsi
lea    rdi,[rbx+0x48]
lea    rsi,[rsp+0x1c0]
mov    edx,0x400
vzeroupper
call   QWORD PTR [rip+0x58817]        # 77298 <memcpy@GLIBC_2.14>
mov    r11,rbx
cmp    r14,0x1000000
setb   BYTE PTR [rbx+0x450]
mov    QWORD PTR [rbx+0x448],r14
mov    rcx,QWORD PTR [rsp+0x70]
movzx  esi,WORD PTR [rcx+0x108]
xor    eax,eax
mov    rdi,rsi
sub    rdi,0x1
mov    edx,0x0
cmovae rdx,rdi
nop    WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x100
ja     1f096 <front_screen::variants::v::front::<1>+0xf36>
vpxor  xmm0,xmm0,xmm0
vmovdqa YMMWORD PTR [rsp+0x1a0],ymm0
mov    al,0x1
nop    DWORD PTR [rax+0x0]
cmp    si,0x2
jb     1f096 <front_screen::variants::v::front::<1>+0xf36>
xor    esi,esi
mov    edi,0x1
data16 data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
movzx  r9d,BYTE PTR [rcx+rsi*1]
mov    r8d,r9d
shr    r8d,0x6
mov    r10,QWORD PTR [rsp+r8*8+0x1a0]
bt     r10,r9
jb     1f094 <front_screen::variants::v::front::<1>+0xf34>
shlx   r9,rdi,r9
or     r9,r10
mov    QWORD PTR [rsp+r8*8+0x1a0],r9
inc    rsi
cmp    rdx,rsi
jne    1eb00 <front_screen::variants::v::front::<1>+0x9a0>
jmp    1f096 <front_screen::variants::v::front::<1>+0xf36>
mov    QWORD PTR [rsp+0x40],rdx
neg    r15
mov    QWORD PTR [rsp+0x60],r15
lea    rcx,[rip+0xfffffffffffea971]        # 94c0 <front_screen::variants::v5w::STEPS>
vmovdqa ymm0,YMMWORD PTR [rip+0xfffffffffffe7609]        # 6160 <__abi_tag+0x5e64>
vmovdqa ymm3,YMMWORD PTR [rip+0xfffffffffffe7521]        # 6080 <__abi_tag+0x5d84>
vmovdqa ymm4,YMMWORD PTR [rip+0xfffffffffffe75b9]        # 6120 <__abi_tag+0x5e24>
vmovdqa ymm5,YMMWORD PTR [rip+0xfffffffffffe74d1]        # 6040 <__abi_tag+0x5d44>
vmovdqa ymm6,YMMWORD PTR [rip+0xfffffffffffe7589]        # 6100 <__abi_tag+0x5e04>
jmp    1eb9b <front_screen::variants::v::front::<1>+0xa3b>
nop    DWORD PTR [rax+0x0]
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],r10b
add    rsi,0x2
add    DWORD PTR [rsp+r8*4+0x1c0],edx
test   r9b,r9b
jne    1e6b7 <front_screen::variants::v::front::<1>+0x557>
mov    rax,r13
shl    rax,0x6
mov    QWORD PTR [rsp+0x30],rax
lea    r15,[r12+rax*1]
mov    r9,QWORD PTR [rbx+r13*8]
shr    r9,1
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rax,r11
movzx  r8d,BYTE PTR [r15+r11*1]
cmp    r8,0x21
jae    1ec20 <front_screen::variants::v::front::<1>+0xac0>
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
jne    1edeb <front_screen::variants::v::front::<1>+0xc8b>
jmp    1eef0 <front_screen::variants::v::front::<1>+0xd90>
data16 data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    r10d,r8d
movzx  edx,BYTE PTR [rsp+r8*1+0x5f]
add    r8,0xffffffffffffffdf
vinserti128 ymm9,ymm1,xmm1,0x1
cmp    r10b,0x40
ja     1ec80 <front_screen::variants::v::front::<1>+0xb20>
vmovdqa ymm7,YMMWORD PTR [rsp+0x80]
inc    r8b
vmovd  xmm8,r8d
vpbroadcastb ymm8,xmm8
vpcmpgtb ymm8,ymm8,ymm0
vperm2i128 ymm9,ymm9,ymm7,0x21
vpalignr ymm9,ymm7,ymm9,0xf
vpblendvb ymm7,ymm7,ymm9,ymm8
vmovdqa YMMWORD PTR [rsp+0x80],ymm7
jmp    1edc6 <front_screen::variants::v::front::<1>+0xc66>
data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vmovd  xmm7,r8d
vpbroadcastb ymm7,xmm7
vmovdqa ymm11,YMMWORD PTR [rsp+0x80]
vmovdqa ymm12,YMMWORD PTR [rsp+0xa0]
vmovdqa ymm13,YMMWORD PTR [rsp+0xc0]
vmovdqa ymm14,YMMWORD PTR [rsp+0xe0]
vmovdqa ymm10,YMMWORD PTR [rsp+0x100]
vmovdqa ymm8,YMMWORD PTR [rsp+0x120]
vpmaxub ymm15,ymm7,ymm0
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm9,ymm9,ymm11,0x21
vpalignr ymm9,ymm11,ymm9,0xf
vpblendvb ymm9,ymm11,ymm9,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffe737e]        # 6060 <__abi_tag+0x5d64>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm11,ymm11,ymm12,0x21
vpalignr ymm11,ymm12,ymm11,0xf
vpblendvb ymm11,ymm11,ymm12,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffe73e0]        # 60e0 <__abi_tag+0x5de4>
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
vmovdqa ymm15,YMMWORD PTR [rsp+0x140]
vperm2i128 ymm8,ymm8,ymm15,0x21
vpalignr ymm8,ymm15,ymm8,0xf
vpblendvb ymm7,ymm8,ymm15,ymm7
vmovdqa YMMWORD PTR [rsp+0x80],ymm9
vmovdqa YMMWORD PTR [rsp+0xa0],ymm11
vmovdqa YMMWORD PTR [rsp+0xc0],ymm12
vmovdqa YMMWORD PTR [rsp+0xe0],ymm13
vmovdqa YMMWORD PTR [rsp+0x100],ymm14
vmovdqa YMMWORD PTR [rsp+0x120],ymm10
vmovdqa YMMWORD PTR [rsp+0x140],ymm7
vpalignr xmm1,xmm1,xmm2,0xf
vpslldq xmm7,xmm2,0x1
vmovd  xmm8,edx
vpor   xmm2,xmm8,xmm7
vmovd  r10d,xmm2
movzx  r8d,r10b
test   rdi,rdi
je     1eef0 <front_screen::variants::v::front::<1>+0xd90>
tzcnt  r11,rdi
blsr   rdi,rdi
bzhi   rdx,r9,r11
shrx   rdx,rdx,rax
nop
cmp    rdx,0x7f
ja     1ee1d <front_screen::variants::v::front::<1>+0xcbd>
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],r10b
add    rsi,0x2
add    DWORD PTR [rsp+r8*4+0x1c0],edx
jmp    1ebc0 <front_screen::variants::v::front::<1>+0xa60>
mov    r10,r11
sub    r10,rax
cmp    r10,0x16
ja     1f08d <front_screen::variants::v::front::<1>+0xf2d>
mov    QWORD PTR [rsp+0x78],r15
mov    r15,r12
mov    r12,r14
mov    r14,rbx
movabs rax,0x4081020408102041
mulx   rax,rax,rax
shr    rax,0x5
mov    r10,rdx
movabs rcx,0x7efdfbf7efdfbf7f
imul   r10,rcx
xor    ecx,ecx
movabs rbx,0x204081020408102
cmp    r10,rbx
seta   cl
add    rax,rcx
dec    rax
sub    QWORD PTR [rsp+0x8],rax
nop    DWORD PTR [rax+0x0]
jb     1f08d <front_screen::variants::v::front::<1>+0xf2d>
mov    rcx,QWORD PTR [rsp+0x40]
add    rcx,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x40],rcx
nop    DWORD PTR [rax+rax*1+0x0]
cmp    rcx,QWORD PTR [rsp+0x10]
ja     1e568 <front_screen::variants::v::front::<1>+0x408>
mov    rbx,r14
mov    r14,r12
mov    r12,r15
add    DWORD PTR [rsp+r8*4+0x1c0],edx
shl    r8d,0x8
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    ecx,[rax+r8*1]
mov    WORD PTR [rsi],cx
add    rsi,0x2
sub    rdx,rax
jne    1eec0 <front_screen::variants::v::front::<1>+0xd60>
lea    rcx,[rip+0xfffffffffffea5dc]        # 94c0 <front_screen::variants::v5w::STEPS>
mov    r15,QWORD PTR [rsp+0x78]
jmp    1ebc0 <front_screen::variants::v::front::<1>+0xa60>
xchg   ax,ax
mov    rdx,QWORD PTR [rsp+0x30]
add    rax,rdx
mov    r9b,0x1
mov    rcx,QWORD PTR [rsp+0x28]
cmp    r13,rcx
jne    1ef10 <front_screen::variants::v::front::<1>+0xdb0>
mov    r13,rcx
jmp    1ef52 <front_screen::variants::v::front::<1>+0xdf2>
nop    WORD PTR [rax+rax*1+0x0]
inc    r13
mov    r15,0xffffffffffffffc0
sub    r15,rdx
mov    rcx,QWORD PTR [rsp+0x60]
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rdx,QWORD PTR [r14+r13*8]
test   rdx,rdx
jne    1ef6d <front_screen::variants::v::front::<1>+0xe0d>
add    r15,0xffffffffffffffc0
lea    rdx,[rcx+r13*1]
inc    rdx
inc    r13
cmp    rdx,0x1
jne    1ef30 <front_screen::variants::v::front::<1>+0xdd0>
mov    r13,QWORD PTR [rsp+0x28]
mov    rdx,QWORD PTR [rsp]
xor    edi,edi
sub    rdx,rax
cmp    rdx,0x16
lea    rcx,[rip+0xfffffffffffea55a]        # 94c0 <front_screen::variants::v5w::STEPS>
jbe    1ef94 <front_screen::variants::v::front::<1>+0xe34>
jmp    1f08d <front_screen::variants::v::front::<1>+0xf2d>
tzcnt  r11,rdx
blsr   rdi,rdx
mov    rdx,r11
sub    rdx,r15
xor    r9d,r9d
sub    rdx,rax
cmp    rdx,0x16
lea    rcx,[rip+0xfffffffffffea532]        # 94c0 <front_screen::variants::v5w::STEPS>
ja     1f08d <front_screen::variants::v::front::<1>+0xf2d>
inc    rax
mov    r15,rax
shr    r15,0x3
and    al,0x7
shrx   rax,QWORD PTR [rbx+r15*1],rax
bzhi   rdx,rax,rdx
cmp    rdx,0x7f
jbe    1eb80 <front_screen::variants::v::front::<1>+0xa20>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    r10,rdx
sub    r10,rax
shr    r10,1
add    r10,rax
shr    r10,0x6
mov    rax,rdx
movabs rcx,0x7efdfbf7efdfbf7f
imul   rax,rcx
xor    r15d,r15d
movabs rcx,0x204081020408102
cmp    rax,rcx
seta   r15b
lea    rax,[r10+r15*1]
dec    rax
mov    rcx,QWORD PTR [rsp+0x8]
sub    rcx,rax
jb     1f08d <front_screen::variants::v::front::<1>+0xf2d>
mov    QWORD PTR [rsp+0x8],rcx
mov    rcx,QWORD PTR [rsp+0x40]
add    rcx,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x40],rcx
cmp    rcx,QWORD PTR [rsp+0x10]
ja     1e568 <front_screen::variants::v::front::<1>+0x408>
add    DWORD PTR [rsp+r8*4+0x1c0],edx
shl    r8d,0x8
nop    DWORD PTR [rax+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    r10d,[rax+r8*1]
mov    WORD PTR [rsi],r10w
add    rsi,0x2
sub    rdx,rax
jne    1f040 <front_screen::variants::v::front::<1>+0xee0>
lea    rcx,[rip+0xfffffffffffea45b]        # 94c0 <front_screen::variants::v5w::STEPS>
test   r9b,r9b
je     1eb9b <front_screen::variants::v::front::<1>+0xa3b>
jmp    1e6b7 <front_screen::variants::v::front::<1>+0x557>
xor    edi,edi
mov    r13,r15
mov    rax,QWORD PTR [rsp]
vmovdqa ymm1,YMMWORD PTR [rsp+0x40]
vmovdqa xmm2,XMMWORD PTR [rsp+0x30]
jmp    1e55c <front_screen::variants::v::front::<1>+0x3fc>
xor    eax,eax
jmp    1e568 <front_screen::variants::v::front::<1>+0x408>
xor    eax,eax
mov    QWORD PTR [rsp+0x68],r14
mov    BYTE PTR [r11+0x451],al
mov    eax,0x1
jmp    1e568 <front_screen::variants::v::front::<1>+0x408>
lea    rax,[r11+0x18]
mov    ecx,0x8
mov    r14,rdx
mov    r8d,0x8
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r13
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rdx,r14
mov    r11,QWORD PTR [rsp+0x18]
mov    rdi,rbx
mov    QWORD PTR [r11+0x40],0x0
cmp    r13,QWORD PTR [r11+0x30]
jbe    1e1f0 <front_screen::variants::v::front::<1>+0x90>
lea    rax,[r11+0x30]
mov    ecx,0x8
mov    r14,rdx
mov    r8d,0x8
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r13
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rdx,r14
mov    r11,QWORD PTR [rsp+0x18]
mov    rdi,rbx
mov    r14,QWORD PTR [r11+0x20]
mov    rbx,QWORD PTR [r11+0x38]
test   r15,r15
jne    1e1fd <front_screen::variants::v::front::<1>+0x9d>
jmp    1e277 <front_screen::variants::v::front::<1>+0x117>
mov    ecx,0x2
mov    r8d,0x2
mov    rdi,r11
xor    esi,esi
vzeroupper
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x18]
mov    r14,QWORD PTR [r11+0x20]
mov    rbx,QWORD PTR [r11+0x38]
jmp    1e509 <front_screen::variants::v::front::<1>+0x3a9>
int3
int3
int3
int3
int3
int3
int3
int3
