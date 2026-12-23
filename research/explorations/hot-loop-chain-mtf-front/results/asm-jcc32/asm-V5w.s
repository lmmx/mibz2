00000000000308e0 <front_screen::variants::v5w::front>:
push   rbp
mov    rbp,rsp
push   r15
push   r14
push   r13
push   r12
push   rbx
and    rsp,0xffffffffffffffc0
sub    rsp,0xfc0
mov    QWORD PTR [rsp],0x0
sub    rsp,0x1000
mov    QWORD PTR [rsp],0x0
sub    rsp,0x1000
mov    QWORD PTR [rsp],0x0
sub    rsp,0x1000
mov    QWORD PTR [rsp],0x0
sub    rsp,0x680
mov    r14,rcx
mov    WORD PTR [rcx+0x450],0x0
mov    rax,QWORD PTR [rdi+0x100]
mov    QWORD PTR [rsp+0x28],rax
cmp    rax,0x7fffffff
seta   al
mov    QWORD PTR [rcx+0x448],0x0
cmp    rdx,0x1000000
setae  cl
or     cl,al
je     30975 <front_screen::variants::v5w::front+0x95>
xor    eax,eax
jmp    31393 <front_screen::variants::v5w::front+0xab3>
mov    r10,rdx
mov    r13,rsi
mov    r12,rdi
mov    rax,rdx
shr    rax,0x6
lea    rbx,[rax+0x3]
mov    QWORD PTR [r14+0x28],0x0
cmp    rbx,QWORD PTR [r14+0x18]
mov    QWORD PTR [rsp+0x38],rax
nop    WORD PTR [rax+rax*1+0x0]
ja     31996 <front_screen::variants::v5w::front+0x10b6>
mov    QWORD PTR [r14+0x40],0x0
cmp    rbx,QWORD PTR [r14+0x30]
ja     319cc <front_screen::variants::v5w::front+0x10ec>
mov    r15,QWORD PTR [r14+0x20]
mov    r11,QWORD PTR [r14+0x38]
test   rax,rax
je     30a38 <front_screen::variants::v5w::front+0x158>
lea    rax,[rax*8+0x0]
xor    ecx,ecx
vpbroadcastb ymm0,BYTE PTR [rip+0xfffffffffffd5ca8]        # 6680 <__abi_tag+0x6384>
vpxor  xmm1,xmm1,xmm1
nop    DWORD PTR [rax+0x0]
vmovdqu ymm2,YMMWORD PTR [r13+rcx*8+0x0]
vmovdqu ymm3,YMMWORD PTR [r13+rcx*8+0x20]
vpmaxub ymm4,ymm2,ymm0
vpcmpeqb ymm4,ymm2,ymm4
vpmovmskb edx,ymm4
vpmaxub ymm4,ymm3,ymm0
vpcmpeqb ymm4,ymm3,ymm4
vpmovmskb esi,ymm4
shl    rsi,0x20
or     rsi,rdx
mov    QWORD PTR [r15+rcx*1],rsi
vpcmpeqb ymm2,ymm2,ymm1
vpmovmskb edx,ymm2
vpcmpeqb ymm2,ymm3,ymm1
vpmovmskb esi,ymm2
shl    rsi,0x20
or     rsi,rdx
not    rsi
mov    QWORD PTR [r11+rcx*1],rsi
add    rcx,0x8
cmp    rax,rcx
jne    309e0 <front_screen::variants::v5w::front+0x100>
mov    rax,r10
and    rax,0x3f
mov    QWORD PTR [rsp+0x20],rbx
je     30a5f <front_screen::variants::v5w::front+0x17f>
mov    ecx,r10d
and    ecx,0xffffc0
cmp    eax,0x8
jae    30a68 <front_screen::variants::v5w::front+0x188>
xor    esi,esi
xor    edi,edi
xor    edx,edx
jmp    30b91 <front_screen::variants::v5w::front+0x2b1>
xor    edi,edi
xor    esi,esi
jmp    30bd2 <front_screen::variants::v5w::front+0x2f2>
mov    edx,r10d
and    edx,0x38
lea    rsi,[rcx+r13*1]
add    rsi,0x4
vmovdqa ymm1,YMMWORD PTR [rip+0xfffffffffffd5622]        # 60a0 <__abi_tag+0x5da4>
vpxor  xmm0,xmm0,xmm0
xor    edi,edi
vpbroadcastq ymm2,QWORD PTR [rip+0xfffffffffffd5753]        # 61e0 <__abi_tag+0x5ee4>
vpxor  xmm3,xmm3,xmm3
vpcmpeqd xmm5,xmm5,xmm5
vpbroadcastq ymm7,QWORD PTR [rip+0xfffffffffffd570a]        # 61a8 <__abi_tag+0x5eac>
vpbroadcastq ymm8,QWORD PTR [rip+0xfffffffffffd56d9]        # 6180 <__abi_tag+0x5e84>
vmovdqa xmm9,XMMWORD PTR [rip+0xfffffffffffd5841]        # 62f0 <__abi_tag+0x5ff4>
vpxor  xmm10,xmm10,xmm10
vpxor  xmm4,xmm4,xmm4
vpxor  xmm6,xmm6,xmm6
nop    DWORD PTR [rax+0x0]
vpaddq ymm11,ymm1,ymm2
vmovd  xmm12,DWORD PTR [rsi+rdi*1-0x4]
vmovd  xmm13,DWORD PTR [rsi+rdi*1]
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
add    rdi,0x8
vpaddq ymm1,ymm8,ymm1
cmp    rdx,rdi
jne    30ac0 <front_screen::variants::v5w::front+0x1e0>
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
vmovq  rdi,xmm0
cmp    eax,edx
je     30bd2 <front_screen::variants::v5w::front+0x2f2>
add    rcx,r13
data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
movzx  r8d,BYTE PTR [rcx+rdx*1]
xor    r9d,r9d
test   r8b,r8b
setne  r9b
shlx   r9,r9,rdx
or     rdi,r9
xor    r9d,r9d
cmp    r8b,0x2
setae  r9b
shlx   r8,r9,rdx
inc    rdx
or     rsi,r8
cmp    rax,rdx
jne    30ba0 <front_screen::variants::v5w::front+0x2c0>
mov    QWORD PTR [rsp+0x50],r13
bts    rdi,rax
mov    rbx,QWORD PTR [rsp+0x38]
mov    QWORD PTR [r15+rbx*8],rsi
mov    QWORD PTR [r11+rbx*8],rdi
mov    QWORD PTR [r15+rbx*8+0x8],0x0
mov    QWORD PTR [r11+rbx*8+0x8],0x0
mov    QWORD PTR [r15+rbx*8+0x10],0x0
mov    QWORD PTR [r11+rbx*8+0x10],0x0
mov    rax,QWORD PTR [rsp+0x20]
mov    QWORD PTR [r14+0x28],rax
mov    QWORD PTR [r14+0x40],rax
vmovdqu xmm4,XMMWORD PTR [r12]
vmovups xmm0,XMMWORD PTR [r12+0x10]
vmovaps YMMWORD PTR [rsp+0x80],ymm0
vmovups ymm0,YMMWORD PTR [r12+0xe0]
vmovaps YMMWORD PTR [rsp+0x180],ymm0
vmovups ymm0,YMMWORD PTR [r12+0xc0]
vmovaps YMMWORD PTR [rsp+0x160],ymm0
vmovups ymm0,YMMWORD PTR [r12+0xa0]
vmovaps YMMWORD PTR [rsp+0x140],ymm0
vmovups ymm0,YMMWORD PTR [r12+0x20]
vmovups ymm1,YMMWORD PTR [r12+0x40]
vmovups ymm2,YMMWORD PTR [r12+0x60]
mov    QWORD PTR [rsp+0x40],r12
vmovups ymm3,YMMWORD PTR [r12+0x80]
vmovaps YMMWORD PTR [rsp+0x120],ymm3
vmovaps YMMWORD PTR [rsp+0x100],ymm2
vmovaps YMMWORD PTR [rsp+0xe0],ymm1
vmovaps YMMWORD PTR [rsp+0xc0],ymm0
movabs rax,0x204081022000000
mov    rdx,QWORD PTR [rsp+0x28]
mulx   rax,rax,rax
mov    QWORD PTR [r14+0x10],0x0
mov    QWORD PTR [rsp+0x48],r10
lea    rdx,[r10+rax*1]
add    rdx,0x3
vmovdqa XMMWORD PTR [rsp+0xb0],xmm4
vmovd  r12d,xmm4
cmp    rdx,QWORD PTR [r14]
ja     31a0e <front_screen::variants::v5w::front+0x112e>
mov    QWORD PTR [rsp+0x20],r11
inc    rax
mov    QWORD PTR [rsp+0x30],rax
mov    QWORD PTR [rsp+0x60],r14
mov    r13,QWORD PTR [r14+0x8]
lea    rdi,[rsp+0x1e0]
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x46572]        # 77290 <memset@GLIBC_2.2.5>
lea    rax,[rbx+0x1]
mov    QWORD PTR [rsp+0x78],rax
movzx  ecx,r12b
mov    QWORD PTR [rsp+0x70],rcx
shl    ecx,0x8
mov    QWORD PTR [rsp+0x68],rcx
mov    r14,0xffffffffffffffff
lea    r9,[rip+0xfffffffffffd7f7a]        # 8cc0 <front_screen::variants::v5w::LUT>
vmovdqa ymm0,YMMWORD PTR [rip+0xfffffffffffd5412]        # 6160 <__abi_tag+0x5e64>
vmovdqa ymm3,YMMWORD PTR [rip+0xfffffffffffd532a]        # 6080 <__abi_tag+0x5d84>
vmovdqa ymm4,YMMWORD PTR [rip+0xfffffffffffd53c2]        # 6120 <__abi_tag+0x5e24>
vmovdqa ymm5,YMMWORD PTR [rip+0xfffffffffffd52da]        # 6040 <__abi_tag+0x5d44>
vmovdqa ymm6,YMMWORD PTR [rip+0xfffffffffffd5392]        # 6100 <__abi_tag+0x5e04>
mov    QWORD PTR [rsp+0x58],r13
mov    rcx,r13
xor    r13d,r13d
xor    r11d,r11d
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0xb0]
jmp    30dae <front_screen::variants::v5w::front+0x4ce>
mov    rbx,QWORD PTR [rsp+0x38]
data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    QWORD PTR [rsp+0x80],rbx
ja     313a8 <front_screen::variants::v5w::front+0xac8>
mov    rax,r11
add    r11,0x40
mov    rdx,QWORD PTR [rsp+0x78]
cmp    rdx,r11
mov    QWORD PTR [rsp+0x80],r11
cmovb  r11,rdx
cmp    rbx,rax
jb     30d90 <front_screen::variants::v5w::front+0x4b0>
mov    edx,eax
shl    edx,0x6
or     edx,0x38
xor    r10d,r10d
nop    DWORD PTR [rax+0x0]
mov    rbx,QWORD PTR [r15+rax*8]
movzx  edi,bl
vpmovzxbd ymm7,QWORD PTR [r9+rdi*8]
lea    r8d,[rdx-0x38]
vmovd  xmm8,r8d
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+r10*4+0x5e8],ymm7
popcnt edi,edi
add    rdi,r10
movzx  esi,bh
vpmovzxbd ymm7,QWORD PTR [r9+rsi*8]
lea    r8d,[rdx-0x30]
vmovd  xmm8,r8d
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+rdi*4+0x5e8],ymm7
popcnt esi,esi
add    rsi,rdi
mov    edi,ebx
shr    edi,0x10
movzx  edi,dil
vpmovzxbd ymm7,QWORD PTR [r9+rdi*8]
lea    r8d,[rdx-0x28]
vmovd  xmm8,r8d
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+rsi*4+0x5e8],ymm7
popcnt r8d,edi
mov    edi,ebx
shr    edi,0x18
vpmovzxbd ymm7,QWORD PTR [r9+rdi*8]
add    r8,rsi
lea    esi,[rdx-0x20]
vmovd  xmm8,esi
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+r8*4+0x5e8],ymm7
popcnt edi,edi
mov    rsi,rbx
shr    rsi,0x20
movzx  esi,sil
vpmovzxbd ymm7,QWORD PTR [r9+rsi*8]
add    rdi,r8
lea    r8d,[rdx-0x18]
vmovd  xmm8,r8d
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+rdi*4+0x5e8],ymm7
popcnt r10d,esi
mov    rsi,rbx
shr    rsi,0x28
movzx  esi,sil
vpmovzxbd ymm7,QWORD PTR [r9+rsi*8]
add    r10,rdi
lea    edi,[rdx-0x10]
vmovd  xmm8,edi
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+r10*4+0x5e8],ymm7
popcnt esi,esi
mov    rdi,rbx
shr    rdi,0x30
movzx  edi,dil
vpmovzxbd ymm7,QWORD PTR [r9+rdi*8]
add    rsi,r10
lea    r8d,[rdx-0x8]
vmovd  xmm8,r8d
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+rsi*4+0x5e8],ymm7
popcnt edi,edi
add    rdi,rsi
shr    rbx,0x38
vpmovzxbd ymm7,QWORD PTR [r9+rbx*8]
vmovd  xmm8,edx
vpbroadcastd ymm8,xmm8
vpaddd ymm7,ymm8,ymm7
vmovdqu YMMWORD PTR [rsp+rdi*4+0x5e8],ymm7
popcnt r10d,ebx
add    r10,rdi
inc    rax
add    edx,0x40
cmp    rax,r11
jb     30de0 <front_screen::variants::v5w::front+0x500>
cmp    r14,0xffffffffffffffff
jne    31070 <front_screen::variants::v5w::front+0x790>
test   r10,r10
je     31070 <front_screen::variants::v5w::front+0x790>
mov    r14d,DWORD PTR [rsp+0x5e8]
cmp    r14,0x15
ja     31391 <front_screen::variants::v5w::front+0xab1>
lea    eax,[r14+0x1]
mov    rdx,QWORD PTR [rsp+0x20]
bzhi   rdx,QWORD PTR [rdx],rax
mov    edi,0x1
dec    rdx
je     3105d <front_screen::variants::v5w::front+0x77d>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rsi,rdx
sub    rsi,rax
shr    rsi,1
add    rsi,rax
shr    rsi,0x6
mov    rax,rdx
movabs r8,0x7efdfbf7efdfbf7f
imul   rax,r8
xor    r8d,r8d
movabs rbx,0x204081020408102
cmp    rax,rbx
seta   r8b
add    r8,rsi
sub    r8,0x1
mov    eax,0x0
cmovb  r8,rax
mov    rsi,QWORD PTR [rsp+0x30]
sub    rsi,r8
jb     31391 <front_screen::variants::v5w::front+0xab1>
add    r13,rdx
mov    eax,0x0
cmp    r13,QWORD PTR [rsp+0x28]
ja     31393 <front_screen::variants::v5w::front+0xab3>
mov    QWORD PTR [rsp+0x30],rsi
mov    rax,QWORD PTR [rsp+0x70]
add    DWORD PTR [rsp+rax*4+0x1e0],edx
mov    r8,QWORD PTR [rsp+0x68]
data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    esi,[rax+r8*1]
mov    WORD PTR [rcx],si
add    rcx,0x2
sub    rdx,rax
jne    31040 <front_screen::variants::v5w::front+0x760>
mov    rax,r14
cmp    rdi,r10
jb     310a9 <front_screen::variants::v5w::front+0x7c9>
jmp    30d90 <front_screen::variants::v5w::front+0x4b0>
nop    WORD PTR [rax+rax*1+0x0]
xor    edi,edi
mov    rax,r14
cmp    rdi,r10
jb     310a9 <front_screen::variants::v5w::front+0x7c9>
jmp    30d90 <front_screen::variants::v5w::front+0x4b0>
nop
mov    BYTE PTR [rcx],dl
mov    BYTE PTR [rcx+0x1],r8b
add    rcx,0x2
add    DWORD PTR [rsp+rbx*4+0x1e0],edx
inc    rdi
mov    rax,r14
nop    WORD PTR [rax+rax*1+0x0]
cmp    rdi,r10
je     30d90 <front_screen::variants::v5w::front+0x4b0>
mov    rdx,QWORD PTR [rsp+0x50]
movzx  ebx,BYTE PTR [rdx+rax*1]
cmp    rbx,0x21
jae    310f0 <front_screen::variants::v5w::front+0x810>
shl    ebx,0x6
lea    rdx,[rip+0xfffffffffffd83fe]        # 94c0 <front_screen::variants::v5w::STEPS>
vpshufb xmm7,xmm2,XMMWORD PTR [rbx+rdx*1-0x40]
vpshufb xmm8,xmm1,XMMWORD PTR [rbx+rdx*1-0x30]
vpshufb xmm9,xmm2,XMMWORD PTR [rbx+rdx*1-0x10]
vpor   xmm2,xmm8,xmm7
vpshufb xmm8,xmm1,XMMWORD PTR [rbx+rdx*1-0x20]
vpor   xmm1,xmm9,xmm8
jmp    312a8 <front_screen::variants::v5w::front+0x9c8>
nop    DWORD PTR [rax+0x0]
mov    esi,ebx
movzx  edx,BYTE PTR [rsp+rbx*1+0x9f]
add    rbx,0xffffffffffffffdf
vinserti128 ymm9,ymm1,xmm1,0x1
cmp    sil,0x40
ja     31150 <front_screen::variants::v5w::front+0x870>
vmovdqa ymm7,YMMWORD PTR [rsp+0xc0]
inc    bl
vmovd  xmm8,ebx
vpbroadcastb ymm8,xmm8
vpcmpgtb ymm8,ymm8,ymm0
vperm2i128 ymm9,ymm9,ymm7,0x21
vpalignr ymm9,ymm7,ymm9,0xf
vpblendvb ymm7,ymm7,ymm9,ymm8
vmovdqa YMMWORD PTR [rsp+0xc0],ymm7
nop    DWORD PTR [rax]
jmp    31295 <front_screen::variants::v5w::front+0x9b5>
data16 cs nop WORD PTR [rax+rax*1+0x0]
vmovd  xmm7,ebx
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
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffd4eaf]        # 6060 <__abi_tag+0x5d64>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm11,ymm11,ymm12,0x21
vpalignr ymm11,ymm12,ymm11,0xf
vpblendvb ymm11,ymm11,ymm12,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffd4f11]        # 60e0 <__abi_tag+0x5de4>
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
vmovd  xmm8,edx
vpor   xmm2,xmm8,xmm7
mov    r14d,DWORD PTR [rsp+rdi*4+0x5e8]
mov    rdx,r14
sub    rdx,rax
cs nop WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x16
ja     31391 <front_screen::variants::v5w::front+0xab1>
vmovd  r8d,xmm2
movzx  ebx,r8b
inc    rax
mov    rsi,rax
shr    rsi,0x3
and    al,0x7
mov    r12,QWORD PTR [rsp+0x20]
shrx   rax,QWORD PTR [r12+rsi*1],rax
bzhi   rdx,rax,rdx
cmp    rdx,0x7f
jbe    31080 <front_screen::variants::v5w::front+0x7a0>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rsi,rdx
sub    rsi,rax
shr    rsi,1
add    rsi,rax
shr    rsi,0x6
mov    rax,rdx
movabs r8,0x7efdfbf7efdfbf7f
imul   rax,r8
xor    r8d,r8d
movabs r12,0x204081020408102
cmp    rax,r12
seta   r8b
lea    rax,[rsi+r8*1]
dec    rax
mov    rsi,QWORD PTR [rsp+0x30]
sub    rsi,rax
jb     31391 <front_screen::variants::v5w::front+0xab1>
add    r13,rdx
mov    eax,0x0
cmp    r13,QWORD PTR [rsp+0x28]
ja     31393 <front_screen::variants::v5w::front+0xab3>
mov    QWORD PTR [rsp+0x30],rsi
add    DWORD PTR [rsp+rbx*4+0x1e0],edx
shl    ebx,0x8
nop    DWORD PTR [rax+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    esi,[rax+rbx*1]
mov    WORD PTR [rcx],si
add    rcx,0x2
sub    rdx,rax
jne    31370 <front_screen::variants::v5w::front+0xa90>
jmp    31091 <front_screen::variants::v5w::front+0x7b1>
xor    eax,eax
mov    rdx,r12
lea    rsp,[rbp-0x28]
pop    rbx
pop    r12
pop    r13
pop    r14
pop    r15
pop    rbp
vzeroupper
ret
cmp    r14,0xffffffffffffffff
je     313e5 <front_screen::variants::v5w::front+0xb05>
mov    rax,QWORD PTR [rsp+0x50]
movzx  eax,BYTE PTR [rax+r14*1]
cmp    rax,0x21
mov    rsi,QWORD PTR [rsp+0x48]
jae    314ac <front_screen::variants::v5w::front+0xbcc>
shl    eax,0x6
lea    rdx,[rip+0xfffffffffffd80ef]        # 94c0 <front_screen::variants::v5w::STEPS>
vpshufb xmm0,xmm2,XMMWORD PTR [rax+rdx*1-0x40]
vpshufb xmm1,xmm1,XMMWORD PTR [rax+rdx*1-0x30]
nop
jmp    314bd <front_screen::variants::v5w::front+0xbdd>
mov    rax,QWORD PTR [rsp+0x48]
cmp    rax,0x15
ja     3096e <front_screen::variants::v5w::front+0x8e>
inc    rax
mov    rdx,QWORD PTR [rsp+0x20]
bzhi   rdx,QWORD PTR [rdx],rax
dec    rdx
je     31597 <front_screen::variants::v5w::front+0xcb7>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    rdi,rdx
sub    rdi,rax
shr    rdi,1
add    rdi,rax
shr    rdi,0x6
movabs rax,0x7efdfbf7efdfbf7f
imul   rax,rdx
xor    r8d,r8d
movabs rsi,0x204081020408102
cmp    rax,rsi
seta   r8b
add    r8,rdi
xor    eax,eax
sub    r8,0x1
cmovb  r8,rax
nop    DWORD PTR [rax+rax*1+0x0]
cmp    r8,QWORD PTR [rsp+0x30]
ja     30970 <front_screen::variants::v5w::front+0x90>
add    r13,rdx
cmp    r13,QWORD PTR [rsp+0x28]
ja     31393 <front_screen::variants::v5w::front+0xab3>
mov    rax,QWORD PTR [rsp+0x40]
movzx  eax,BYTE PTR [rax]
add    DWORD PTR [rsp+rax*4+0x1e0],edx
shl    eax,0x8
cmp    rdx,0x7f
mov    esi,0x7f
cmovb  rsi,rdx
lea    edi,[rsi+rax*1]
mov    WORD PTR [rcx],di
add    rcx,0x2
sub    rdx,rsi
jne    3148b <front_screen::variants::v5w::front+0xbab>
jmp    31597 <front_screen::variants::v5w::front+0xcb7>
movzx  eax,BYTE PTR [rsp+rax*1+0x9f]
vpslldq xmm0,xmm2,0x1
vmovd  xmm1,eax
vpor   xmm0,xmm1,xmm0
mov    r8,QWORD PTR [rsp+0x20]
sub    rsi,r14
cmp    rsi,0x16
ja     3096e <front_screen::variants::v5w::front+0x8e>
vmovd  eax,xmm0
movzx  edi,al
inc    r14
mov    rdx,r14
shr    rdx,0x3
and    r14b,0x7
shrx   rdx,QWORD PTR [r8+rdx*1],r14
bzhi   rdx,rdx,rsi
cmp    rdx,0x7f
jbe    31587 <front_screen::variants::v5w::front+0xca7>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    r8,rdx
sub    r8,rax
shr    r8,1
add    r8,rax
shr    r8,0x6
movabs rsi,0x7efdfbf7efdfbf7f
imul   rsi,rdx
xor    eax,eax
movabs r9,0x204081020408102
cmp    rsi,r9
seta   al
add    r8,rax
dec    r8
xor    eax,eax
cmp    r8,QWORD PTR [rsp+0x30]
ja     30970 <front_screen::variants::v5w::front+0x90>
add    r13,rdx
cmp    r13,QWORD PTR [rsp+0x28]
ja     31393 <front_screen::variants::v5w::front+0xab3>
add    DWORD PTR [rsp+rdi*4+0x1e0],edx
shl    edi,0x8
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    esi,[rax+rdi*1]
mov    WORD PTR [rcx],si
add    rcx,0x2
xchg   ax,ax
sub    rdx,rax
jne    31567 <front_screen::variants::v5w::front+0xc87>
jmp    31597 <front_screen::variants::v5w::front+0xcb7>
mov    BYTE PTR [rcx],dl
mov    BYTE PTR [rcx+0x1],al
add    rcx,0x2
add    DWORD PTR [rsp+rdi*4+0x1e0],edx
vpmovzxdq ymm0,XMMWORD PTR [rsp+0x1e0]
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x1f0]
vpmovzxdq ymm2,XMMWORD PTR [rsp+0x200]
vpmovzxdq ymm3,XMMWORD PTR [rsp+0x210]
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x220]
vpaddq ymm0,ymm0,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x230]
vpaddq ymm1,ymm1,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x240]
vpaddq ymm2,ymm2,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x250]
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x260]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x270]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x280]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x290]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x2a0]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2b0]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2c0]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2d0]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x2e0]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x2f0]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x300]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x310]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x320]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x330]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x340]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x350]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x360]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x370]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x380]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x390]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x3a0]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x3b0]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x3c0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x3d0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x3e0]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x3f0]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x400]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x410]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x420]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x430]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x440]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x450]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x460]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x470]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x480]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm4,ymm6,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x490]
vpaddq ymm2,ymm2,ymm4
vpaddq ymm4,ymm7,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x4a0]
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x4b0]
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x4c0]
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x4d0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x4e0]
vpaddq ymm3,ymm3,ymm4
vpaddq ymm4,ymm9,ymm5
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x4f0]
vpaddq ymm5,ymm6,ymm5
vpmovzxdq ymm6,XMMWORD PTR [rsp+0x500]
vpaddq ymm6,ymm7,ymm6
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x510]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x520]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x530]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x540]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x550]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x560]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x570]
vpaddq ymm5,ymm8,ymm5
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x580]
vpaddq ymm6,ymm8,ymm6
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x590]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x5a0]
vpaddq ymm7,ymm8,ymm7
vpaddq ymm4,ymm9,ymm4
vpmovzxdq ymm8,XMMWORD PTR [rsp+0x5b0]
vpaddq ymm0,ymm0,ymm4
vpaddq ymm4,ymm8,ymm5
vpaddq ymm1,ymm1,ymm4
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x5c0]
vpaddq ymm1,ymm6,ymm1
vpaddq ymm1,ymm2,ymm1
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x5d0]
vpaddq ymm1,ymm7,ymm1
vpaddq ymm1,ymm3,ymm1
vpaddq ymm0,ymm1,ymm0
vextracti128 xmm1,ymm0,0x1
vpaddq xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpaddq xmm0,xmm0,xmm1
vmovq  r12,xmm0
cmp    r12,QWORD PTR [rsp+0x28]
mov    rbx,QWORD PTR [rsp+0x60]
ja     3096e <front_screen::variants::v5w::front+0x8e>
sub    rcx,QWORD PTR [rsp+0x58]
sar    rcx,1
mov    QWORD PTR [rbx+0x10],rcx
lea    rdi,[rbx+0x48]
lea    rsi,[rsp+0x1e0]
mov    edx,0x400
vzeroupper
call   QWORD PTR [rip+0x45937]        # 77298 <memcpy@GLIBC_2.14>
cmp    r12,0x1000000
setb   BYTE PTR [rbx+0x450]
mov    QWORD PTR [rbx+0x448],r12
mov    rdi,QWORD PTR [rsp+0x40]
mov    esi,DWORD PTR [rdi+0x108]
call   2f720 <front_screen::variants::v5::seq_is_injective>
mov    BYTE PTR [rbx+0x451],al
mov    eax,0x1
jmp    31393 <front_screen::variants::v5w::front+0xab3>
lea    rdi,[r14+0x18]
mov    ecx,0x8
mov    r8d,0x8
xor    esi,esi
mov    rdx,rbx
mov    r15,r10
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rax,QWORD PTR [rsp+0x38]
mov    r10,r15
mov    QWORD PTR [r14+0x40],0x0
cmp    rbx,QWORD PTR [r14+0x30]
jbe    309b8 <front_screen::variants::v5w::front+0xd8>
lea    rdi,[r14+0x30]
mov    ecx,0x8
mov    r8d,0x8
xor    esi,esi
mov    rdx,rbx
mov    r15,r10
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rax,QWORD PTR [rsp+0x38]
mov    r10,r15
mov    r15,QWORD PTR [r14+0x20]
mov    r11,QWORD PTR [r14+0x38]
nop    DWORD PTR [rax+rax*1+0x0]
test   rax,rax
jne    309c5 <front_screen::variants::v5w::front+0xe5>
jmp    30a38 <front_screen::variants::v5w::front+0x158>
mov    ecx,0x2
mov    r8d,0x2
mov    rdi,r14
mov    r15,rax
xor    esi,esi
vzeroupper
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rax,r15
mov    r15,QWORD PTR [r14+0x20]
mov    r11,QWORD PTR [r14+0x38]
jmp    30cf0 <front_screen::variants::v5w::front+0x410>
int3
int3
int3
int3
int3
int3
int3
