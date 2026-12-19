0000000000020040 <front_screen::variants::v::front::<8>>:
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
mov    QWORD PTR [rsp+0x28],rax
cmp    rax,0x7fffffff
seta   al
mov    QWORD PTR [rcx+0x448],0x0
cmp    rdx,0x1000000
setae  cl
or     cl,al
je     20099 <front_screen::variants::v::front::<8>+0x59>
xor    eax,eax
jmp    20470 <front_screen::variants::v::front::<8>+0x430>
mov    r14,rdx
mov    r12,rsi
mov    r15,rdx
shr    r15,0x6
lea    rbx,[r15+0x3]
mov    QWORD PTR [r11+0x28],0x0
cmp    rbx,QWORD PTR [r11+0x18]
mov    QWORD PTR [rsp+0x38],r11
mov    QWORD PTR [rsp+0x48],rdx
ja     20fcd <front_screen::variants::v::front::<8>+0xf8d>
mov    QWORD PTR [r11+0x40],0x0
cmp    rbx,QWORD PTR [r11+0x30]
ja     21011 <front_screen::variants::v::front::<8>+0xfd1>
mov    r13,QWORD PTR [r11+0x20]
mov    r8,QWORD PTR [r11+0x38]
test   r15,r15
je     20158 <front_screen::variants::v::front::<8>+0x118>
lea    rax,[r15*8+0x0]
xor    ecx,ecx
vpbroadcastb ymm0,BYTE PTR [rip+0xfffffffffffe637e]        # 6476 <__abi_tag+0x617a>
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
jne    20100 <front_screen::variants::v::front::<8>+0xc0>
mov    rax,r14
and    rax,0x3f
mov    QWORD PTR [rsp+0x30],r8
je     20185 <front_screen::variants::v::front::<8>+0x145>
mov    ecx,r14d
and    ecx,0xffffc0
cmp    eax,0x8
jae    2018f <front_screen::variants::v::front::<8>+0x14f>
xor    esi,esi
xor    r8d,r8d
xor    edx,edx
nop    DWORD PTR [rax+rax*1+0x0]
jmp    202c5 <front_screen::variants::v::front::<8>+0x285>
xor    r8d,r8d
xor    esi,esi
jmp    20305 <front_screen::variants::v::front::<8>+0x2c5>
mov    edx,r14d
and    edx,0x38
lea    rsi,[rcx+r12*1]
add    rsi,0x4
vmovdqa ymm1,YMMWORD PTR [rip+0xfffffffffffe5dfb]        # 5fa0 <__abi_tag+0x5ca4>
vpxor  xmm0,xmm0,xmm0
xor    r8d,r8d
vpbroadcastq ymm2,QWORD PTR [rip+0xfffffffffffe5f2b]        # 60e0 <__abi_tag+0x5de4>
vpxor  xmm3,xmm3,xmm3
vpcmpeqd xmm5,xmm5,xmm5
vpbroadcastq ymm7,QWORD PTR [rip+0xfffffffffffe5ee2]        # 60a8 <__abi_tag+0x5dac>
vpbroadcastq ymm8,QWORD PTR [rip+0xfffffffffffe5eb1]        # 6080 <__abi_tag+0x5d84>
vmovdqa xmm9,XMMWORD PTR [rip+0xfffffffffffe5fe9]        # 61c0 <__abi_tag+0x5ec4>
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
jne    201f0 <front_screen::variants::v::front::<8>+0x1b0>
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
je     20305 <front_screen::variants::v::front::<8>+0x2c5>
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
jne    202d0 <front_screen::variants::v::front::<8>+0x290>
bts    r8,rax
mov    QWORD PTR [r13+r15*8+0x0],rsi
mov    rcx,QWORD PTR [rsp+0x30]
mov    QWORD PTR [rcx+r15*8],r8
mov    QWORD PTR [r13+r15*8+0x8],0x0
mov    QWORD PTR [rcx+r15*8+0x8],0x0
mov    QWORD PTR [r13+r15*8+0x10],0x0
mov    QWORD PTR [rcx+r15*8+0x10],0x0
mov    QWORD PTR [r11+0x28],rbx
mov    QWORD PTR [r11+0x40],rbx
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
vmovups ymm1,YMMWORD PTR [rdi+0x40]
vmovups ymm2,YMMWORD PTR [rdi+0x60]
mov    QWORD PTR [rsp+0xb8],rdi
vmovdqu ymm3,YMMWORD PTR [rdi+0x80]
vmovdqa YMMWORD PTR [rsp+0x120],ymm3
vmovaps YMMWORD PTR [rsp+0x100],ymm2
vmovaps YMMWORD PTR [rsp+0xe0],ymm1
vmovdqa YMMWORD PTR [rsp+0xc0],ymm0
movabs rax,0x204081022000000
mov    rdx,QWORD PTR [rsp+0x28]
mulx   rbx,rbx,rax
mov    QWORD PTR [r11+0x10],0x0
lea    rdx,[r14+rbx*1]
add    rdx,0x3
cmp    rdx,QWORD PTR [r11]
ja     21059 <front_screen::variants::v::front::<8>+0x1019>
mov    QWORD PTR [rsp+0x30],rcx
mov    QWORD PTR [rsp+0x78],r13
mov    rax,QWORD PTR [r11+0x8]
mov    QWORD PTR [rsp+0x40],rax
lea    rdi,[rsp+0x200]
xor    r13d,r13d
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x4cf2c]        # 6d358 <memset@GLIBC_2.2.5>
mov    rdx,QWORD PTR [rsp+0x78]
mov    rax,QWORD PTR [rdx]
test   rax,rax
je     20565 <front_screen::variants::v::front::<8>+0x525>
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x60]
tzcnt  r11,rax
blsr   rdi,rax
mov    rax,r13
shl    rax,0x6
or     rax,r11
xor    r8d,r8d
cmp    rax,0x15
jbe    20482 <front_screen::variants::v::front::<8>+0x442>
xor    eax,eax
mov    rdx,QWORD PTR [rsp+0x58]
lea    rsp,[rbp-0x28]
pop    rbx
pop    r12
pop    r13
pop    r14
pop    r15
pop    rbp
vzeroupper
ret
inc    rbx
inc    rax
mov    rcx,QWORD PTR [rsp+0x30]
bzhi   rdx,QWORD PTR [rcx],rax
dec    rdx
mov    QWORD PTR [rsp+0x50],r15
nop    WORD PTR [rax+rax*1+0x0]
je     205b8 <front_screen::variants::v::front::<8>+0x578>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    r9,rdx
sub    r9,rax
shr    r9,1
add    r9,rax
shr    r9,0x6
movabs rax,0x7efdfbf7efdfbf7f
imul   rax,rdx
movabs rsi,0x204081020408102
xor    ecx,ecx
cmp    rax,rsi
seta   cl
add    rcx,r9
xor    eax,eax
sub    rcx,0x1
cmovb  rcx,rax
cmp    rdx,QWORD PTR [rsp+0x28]
ja     2046b <front_screen::variants::v::front::<8>+0x42b>
mov    r10,rdx
sub    rbx,rcx
jb     2046b <front_screen::variants::v::front::<8>+0x42b>
vmovd  eax,xmm2
movzx  eax,al
mov    rcx,r10
add    DWORD PTR [rsp+rax*4+0x200],ecx
shl    eax,0x8
mov    rsi,QWORD PTR [rsp+0x40]
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    rcx,0x7f
mov    edx,0x7f
cmovb  rdx,rcx
lea    r9d,[rdx+rax*1]
mov    WORD PTR [rsi],r9w
add    rsi,0x2
sub    rcx,rdx
jne    20530 <front_screen::variants::v::front::<8>+0x4f0>
mov    r15,QWORD PTR [rsp+0x50]
mov    rdx,r10
test   r8b,r8b
jne    205c9 <front_screen::variants::v::front::<8>+0x589>
nop    DWORD PTR [rax+rax*1+0x0]
jmp    20a3b <front_screen::variants::v::front::<8>+0x9fb>
mov    r8b,0x1
test   r15,r15
je     20f92 <front_screen::variants::v::front::<8>+0xf52>
mov    rcx,r15
neg    rcx
mov    r13d,0x1
xor    edi,edi
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x60]
xchg   ax,ax
mov    rax,QWORD PTR [rdx+r13*8]
test   rax,rax
jne    2044c <front_screen::variants::v::front::<8>+0x40c>
lea    rax,[rcx+r13*1]
inc    rax
inc    r13
cmp    rax,0x1
jne    20590 <front_screen::variants::v::front::<8>+0x550>
mov    r13,r15
mov    rax,r14
jmp    20463 <front_screen::variants::v::front::<8>+0x423>
mov    rsi,QWORD PTR [rsp+0x40]
nop    DWORD PTR [rax]
test   r8b,r8b
je     20a3b <front_screen::variants::v::front::<8>+0x9fb>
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
cmp    r14,QWORD PTR [rsp+0x28]
ja     20469 <front_screen::variants::v::front::<8>+0x429>
sub    rsi,QWORD PTR [rsp+0x40]
sar    rsi,1
mov    rbx,QWORD PTR [rsp+0x38]
mov    QWORD PTR [rbx+0x10],rsi
lea    rdi,[rbx+0x48]
lea    rsi,[rsp+0x200]
mov    edx,0x400
vzeroupper
call   QWORD PTR [rip+0x4c9ca]        # 6d360 <memcpy@GLIBC_2.14>
mov    r11,rbx
cmp    r14,0x1000000
setb   BYTE PTR [rbx+0x450]
mov    QWORD PTR [rbx+0x448],r14
mov    rcx,QWORD PTR [rsp+0xb8]
movzx  esi,WORD PTR [rcx+0x108]
xor    eax,eax
mov    rdi,rsi
sub    rdi,0x1
mov    edx,0x0
cmovae rdx,rdi
cmp    rdx,0x100
ja     20fb7 <front_screen::variants::v::front::<8>+0xf77>
vpxor  xmm0,xmm0,xmm0
vmovdqa YMMWORD PTR [rsp+0x1e0],ymm0
mov    al,0x1
cmp    si,0x2
jb     20fb7 <front_screen::variants::v::front::<8>+0xf77>
xor    esi,esi
mov    edi,0x1
nop    DWORD PTR [rax+0x0]
movzx  r9d,BYTE PTR [rcx+rsi*1]
mov    r8d,r9d
shr    r8d,0x6
mov    r10,QWORD PTR [rsp+r8*8+0x1e0]
bt     r10,r9
jb     20fb5 <front_screen::variants::v::front::<8>+0xf75>
shlx   r9,rdi,r9
or     r9,r10
mov    QWORD PTR [rsp+r8*8+0x1e0],r9
inc    rsi
cmp    rdx,rsi
jne    20a00 <front_screen::variants::v::front::<8>+0x9c0>
jmp    20fb7 <front_screen::variants::v::front::<8>+0xf77>
mov    QWORD PTR [rsp+0x80],rdx
neg    r15
mov    QWORD PTR [rsp+0xb0],r15
lea    r9,[rip+0xfffffffffffe77ab]        # 8200 <front_screen::variants::v::BSTEPS>
vmovdqa ymm0,YMMWORD PTR [rip+0xfffffffffffe5603]        # 6060 <__abi_tag+0x5d64>
vmovdqa ymm3,YMMWORD PTR [rip+0xfffffffffffe551b]        # 5f80 <__abi_tag+0x5c84>
vmovdqa ymm4,YMMWORD PTR [rip+0xfffffffffffe55b3]        # 6020 <__abi_tag+0x5d24>
vmovdqa ymm5,YMMWORD PTR [rip+0xfffffffffffe54cb]        # 5f40 <__abi_tag+0x5c44>
vmovdqa ymm6,YMMWORD PTR [rip+0xfffffffffffe5583]        # 6000 <__abi_tag+0x5d04>
jmp    20aa9 <front_screen::variants::v::front::<8>+0xa69>
nop
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],cl
add    rsi,0x2
add    DWORD PTR [rsp+r10*4+0x200],edx
mov    rbx,r14
mov    r14,r9
lea    r9,[rip+0xfffffffffffe7762]        # 8200 <front_screen::variants::v::BSTEPS>
xchg   ax,ax
test   r8b,r8b
jne    205c9 <front_screen::variants::v::front::<8>+0x589>
mov    rax,r13
shl    rax,0x6
mov    QWORD PTR [rsp+0x60],rax
lea    r15,[r12+rax*1]
mov    rax,QWORD PTR [rsp+0x30]
mov    r8,QWORD PTR [rax+r13*8]
shr    r8,1
data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rax,r11
movzx  edx,BYTE PTR [r15+r11*1]
cmp    rdx,0x21
jae    20b20 <front_screen::variants::v::front::<8>+0xae0>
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
jne    20ce9 <front_screen::variants::v::front::<8>+0xca9>
jmp    20e00 <front_screen::variants::v::front::<8>+0xdc0>
nop    DWORD PTR [rax+0x0]
mov    r10d,edx
movzx  ecx,BYTE PTR [rsp+rdx*1+0x9f]
add    rdx,0xffffffffffffffdf
vinserti128 ymm9,ymm1,xmm1,0x1
cmp    r10b,0x40
ja     20b80 <front_screen::variants::v::front::<8>+0xb40>
vmovdqa ymm7,YMMWORD PTR [rsp+0xc0]
inc    dl
vmovd  xmm8,edx
vpbroadcastb ymm8,xmm8
vpcmpgtb ymm8,ymm8,ymm0
vperm2i128 ymm9,ymm9,ymm7,0x21
vpalignr ymm9,ymm7,ymm9,0xf
vpblendvb ymm7,ymm7,ymm9,ymm8
vmovdqa YMMWORD PTR [rsp+0xc0],ymm7
jmp    20cc5 <front_screen::variants::v::front::<8>+0xc85>
data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vmovd  xmm7,edx
vpbroadcastb ymm7,xmm7
vmovdqa ymm11,YMMWORD PTR [rsp+0xc0]
vmovdqa ymm12,YMMWORD PTR [rsp+0xe0]
vmovdqa ymm13,YMMWORD PTR [rsp+0x100]
vmovdqa ymm14,YMMWORD PTR [rsp+0x120]
vmovdqa ymm10,YMMWORD PTR [rsp+0x140]
vmovdqa ymm8,YMMWORD PTR [rsp+0x160]
vpmaxub ymm15,ymm7,ymm0
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm9,ymm9,ymm11,0x21
vpalignr ymm9,ymm11,ymm9,0xf
vpblendvb ymm9,ymm11,ymm9,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffe537f]        # 5f60 <__abi_tag+0x5c64>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm11,ymm11,ymm12,0x21
vpalignr ymm11,ymm12,ymm11,0xf
vpblendvb ymm11,ymm11,ymm12,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffe53e1]        # 5fe0 <__abi_tag+0x5ce4>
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
vmovdqa YMMWORD PTR [rsp+0x180],ymm7
vpalignr xmm1,xmm1,xmm2,0xf
vpslldq xmm7,xmm2,0x1
vmovd  xmm8,ecx
vpor   xmm2,xmm8,xmm7
vmovd  ecx,xmm2
movzx  r10d,cl
test   rdi,rdi
je     20e00 <front_screen::variants::v::front::<8>+0xdc0>
tzcnt  r11,rdi
blsr   rdi,rdi
bzhi   rdx,r8,r11
shrx   rdx,rdx,rax
nop    DWORD PTR [rax]
cmp    rdx,0x7f
ja     20d1c <front_screen::variants::v::front::<8>+0xcdc>
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],cl
add    rsi,0x2
add    DWORD PTR [rsp+r10*4+0x200],edx
jmp    20ad0 <front_screen::variants::v::front::<8>+0xa90>
mov    rcx,r11
sub    rcx,rax
cmp    rcx,0x16
ja     20fae <front_screen::variants::v::front::<8>+0xf6e>
mov    r14,QWORD PTR [rsp+0x28]
movabs rax,0x4081020408102041
mulx   rax,rax,rax
shr    rax,0x5
mov    rcx,rdx
movabs r9,0x7efdfbf7efdfbf7f
imul   rcx,r9
mov    QWORD PTR [rsp+0x58],rbx
xor    ebx,ebx
movabs r9,0x204081020408102
cmp    rcx,r9
seta   bl
add    rax,rbx
dec    rax
mov    rbx,QWORD PTR [rsp+0x58]
nop    WORD PTR [rax+rax*1+0x0]
sub    rbx,rax
jb     20fae <front_screen::variants::v::front::<8>+0xf6e>
mov    rcx,QWORD PTR [rsp+0x80]
add    rcx,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x80],rcx
cmp    rcx,r14
mov    r14,QWORD PTR [rsp+0x48]
lea    r9,[rip+0xfffffffffffe7450]        # 8200 <front_screen::variants::v::BSTEPS>
ja     2046b <front_screen::variants::v::front::<8>+0x42b>
add    DWORD PTR [rsp+r10*4+0x200],edx
shl    r10d,0x8
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    ecx,[rax+r10*1]
mov    WORD PTR [rsi],cx
add    rsi,0x2
sub    rdx,rax
jne    20dd0 <front_screen::variants::v::front::<8>+0xd90>
jmp    20ad0 <front_screen::variants::v::front::<8>+0xa90>
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rdi,QWORD PTR [rsp+0x60]
add    rax,rdi
mov    r8b,0x1
mov    rdx,QWORD PTR [rsp+0x50]
cmp    r13,rdx
jne    20e20 <front_screen::variants::v::front::<8>+0xde0>
mov    r13,rdx
jmp    20e6b <front_screen::variants::v::front::<8>+0xe2b>
nop    WORD PTR [rax+rax*1+0x0]
inc    r13
mov    r15,0xffffffffffffffc0
sub    r15,rdi
mov    rdi,QWORD PTR [rsp+0xb0]
data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rdx,QWORD PTR [rsp+0x78]
mov    rdx,QWORD PTR [rdx+r13*8]
test   rdx,rdx
jne    20e7e <front_screen::variants::v::front::<8>+0xe3e>
add    r15,0xffffffffffffffc0
lea    rdx,[rdi+r13*1]
inc    rdx
inc    r13
nop    DWORD PTR [rax+0x0]
cmp    rdx,0x1
jne    20e40 <front_screen::variants::v::front::<8>+0xe00>
mov    r13,QWORD PTR [rsp+0x50]
mov    rdx,r14
xor    edi,edi
sub    rdx,rax
cmp    rdx,0x16
jbe    20e9e <front_screen::variants::v::front::<8>+0xe5e>
jmp    20fae <front_screen::variants::v::front::<8>+0xf6e>
tzcnt  r11,rdx
blsr   rdi,rdx
mov    rdx,r11
sub    rdx,r15
xor    r8d,r8d
sub    rdx,rax
cmp    rdx,0x16
ja     20fae <front_screen::variants::v::front::<8>+0xf6e>
mov    r9,r14
mov    r14,rbx
inc    rax
mov    r15,rax
shr    r15,0x3
and    al,0x7
mov    rbx,QWORD PTR [rsp+0x30]
shrx   rax,QWORD PTR [rbx+r15*1],rax
bzhi   rdx,rax,rdx
cmp    rdx,0x7f
jbe    20a80 <front_screen::variants::v::front::<8>+0xa40>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rcx,rdx
sub    rcx,rax
shr    rcx,1
add    rcx,rax
shr    rcx,0x6
mov    rax,rdx
movabs rbx,0x7efdfbf7efdfbf7f
imul   rax,rbx
xor    r15d,r15d
movabs rbx,0x204081020408102
cmp    rax,rbx
seta   r15b
lea    rax,[rcx+r15*1]
dec    rax
mov    rbx,r14
nop    DWORD PTR [rax+rax*1+0x0]
sub    rbx,rax
jb     20fae <front_screen::variants::v::front::<8>+0xf6e>
mov    rcx,QWORD PTR [rsp+0x80]
add    rcx,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x80],rcx
cmp    rcx,QWORD PTR [rsp+0x28]
mov    r14,r9
lea    r9,[rip+0xfffffffffffe72b0]        # 8200 <front_screen::variants::v::BSTEPS>
ja     2046b <front_screen::variants::v::front::<8>+0x42b>
add    DWORD PTR [rsp+r10*4+0x200],edx
shl    r10d,0x8
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    ecx,[rax+r10*1]
mov    WORD PTR [rsi],cx
add    rsi,0x2
sub    rdx,rax
jne    20f70 <front_screen::variants::v::front::<8>+0xf30>
jmp    20a9e <front_screen::variants::v::front::<8>+0xa5e>
xor    edi,edi
mov    r13,r15
mov    rax,r14
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x60]
jmp    20463 <front_screen::variants::v::front::<8>+0x423>
xor    eax,eax
jmp    2046b <front_screen::variants::v::front::<8>+0x42b>
xor    eax,eax
mov    QWORD PTR [rsp+0x58],r14
mov    BYTE PTR [r11+0x451],al
mov    eax,0x1
jmp    2046b <front_screen::variants::v::front::<8>+0x42b>
lea    rax,[r11+0x18]
mov    ecx,0x8
mov    r8d,0x8
mov    r14,rbx
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r14
call   22860 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x38]
mov    rdi,rbx
mov    rbx,r14
mov    r14,QWORD PTR [rsp+0x48]
mov    QWORD PTR [r11+0x40],0x0
cmp    rbx,QWORD PTR [r11+0x30]
jbe    200d8 <front_screen::variants::v::front::<8>+0x98>
lea    rax,[r11+0x30]
mov    ecx,0x8
mov    r8d,0x8
mov    r14,rbx
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r14
call   22860 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x38]
mov    rdi,rbx
mov    rbx,r14
mov    r14,QWORD PTR [rsp+0x48]
mov    r13,QWORD PTR [r11+0x20]
mov    r8,QWORD PTR [r11+0x38]
test   r15,r15
jne    200e5 <front_screen::variants::v::front::<8>+0xa5>
jmp    20158 <front_screen::variants::v::front::<8>+0x118>
mov    ecx,0x2
mov    r8d,0x2
mov    rdi,r11
xor    esi,esi
vzeroupper
call   22860 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x38]
mov    r13,QWORD PTR [r11+0x20]
mov    rcx,QWORD PTR [r11+0x38]
xchg   ax,ax
jmp    203fe <front_screen::variants::v::front::<8>+0x3be>
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
int3
