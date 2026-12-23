000000000001a5c0 <front_screen::variants::v::front::<0>>:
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
mov    QWORD PTR [rsp+0x38],rax
cmp    rax,0x7fffffff
seta   al
mov    QWORD PTR [rcx+0x448],0x0
cmp    rdx,0x1000000
setae  cl
or     cl,al
je     1a619 <front_screen::variants::v::front::<0>+0x59>
xor    eax,eax
jmp    1a9ff <front_screen::variants::v::front::<0>+0x43f>
mov    r14,rdx
mov    r12,rsi
mov    r15,rdx
shr    r15,0x6
lea    rbx,[r15+0x3]
mov    QWORD PTR [r11+0x28],0x0
cmp    rbx,QWORD PTR [r11+0x18]
mov    QWORD PTR [rsp+0x48],r11
mov    QWORD PTR [rsp+0x68],rdx
ja     1b550 <front_screen::variants::v::front::<0>+0xf90>
mov    QWORD PTR [r11+0x40],0x0
cmp    rbx,QWORD PTR [r11+0x30]
ja     1b594 <front_screen::variants::v::front::<0>+0xfd4>
mov    r13,QWORD PTR [r11+0x20]
mov    r8,QWORD PTR [r11+0x38]
test   r15,r15
je     1a6d8 <front_screen::variants::v::front::<0>+0x118>
lea    rax,[r15*8+0x0]
xor    ecx,ecx
vpbroadcastb ymm0,BYTE PTR [rip+0xfffffffffffebff8]        # 6670 <__abi_tag+0x6374>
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
jne    1a680 <front_screen::variants::v::front::<0>+0xc0>
mov    rax,r14
and    rax,0x3f
mov    QWORD PTR [rsp+0x40],r8
je     1a705 <front_screen::variants::v::front::<0>+0x145>
mov    ecx,r14d
and    ecx,0xffffc0
cmp    eax,0x8
jae    1a70f <front_screen::variants::v::front::<0>+0x14f>
xor    esi,esi
xor    r8d,r8d
xor    edx,edx
nop    DWORD PTR [rax+rax*1+0x0]
jmp    1a845 <front_screen::variants::v::front::<0>+0x285>
xor    r8d,r8d
xor    esi,esi
jmp    1a885 <front_screen::variants::v::front::<0>+0x2c5>
mov    edx,r14d
and    edx,0x38
lea    rsi,[rcx+r12*1]
add    rsi,0x4
vmovdqa ymm1,YMMWORD PTR [rip+0xfffffffffffeb97b]        # 60a0 <__abi_tag+0x5da4>
vpxor  xmm0,xmm0,xmm0
xor    r8d,r8d
vpbroadcastq ymm2,QWORD PTR [rip+0xfffffffffffebaab]        # 61e0 <__abi_tag+0x5ee4>
vpxor  xmm3,xmm3,xmm3
vpcmpeqd xmm5,xmm5,xmm5
vpbroadcastq ymm7,QWORD PTR [rip+0xfffffffffffeba62]        # 61a8 <__abi_tag+0x5eac>
vpbroadcastq ymm8,QWORD PTR [rip+0xfffffffffffeba31]        # 6180 <__abi_tag+0x5e84>
vmovdqa xmm9,XMMWORD PTR [rip+0xfffffffffffebb99]        # 62f0 <__abi_tag+0x5ff4>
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
jne    1a770 <front_screen::variants::v::front::<0>+0x1b0>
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
je     1a885 <front_screen::variants::v::front::<0>+0x2c5>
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
jne    1a850 <front_screen::variants::v::front::<0>+0x290>
bts    r8,rax
mov    QWORD PTR [r13+r15*8+0x0],rsi
mov    rcx,QWORD PTR [rsp+0x40]
mov    QWORD PTR [rcx+r15*8],r8
mov    QWORD PTR [r13+r15*8+0x8],0x0
mov    QWORD PTR [rcx+r15*8+0x8],0x0
mov    QWORD PTR [r13+r15*8+0x10],0x0
mov    QWORD PTR [rcx+r15*8+0x10],0x0
mov    QWORD PTR [r11+0x28],rbx
mov    QWORD PTR [r11+0x40],rbx
vmovups xmm0,XMMWORD PTR [rdi]
vmovaps XMMWORD PTR [rsp+0x50],xmm0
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
mov    rdx,QWORD PTR [rsp+0x38]
mulx   rax,rax,rax
mov    QWORD PTR [r11+0x10],0x0
mov    QWORD PTR [rsp+0x30],rax
lea    rdx,[r14+rax*1]
add    rdx,0x3
nop    WORD PTR [rax+rax*1+0x0]
cmp    rdx,QWORD PTR [r11]
ja     1b5dc <front_screen::variants::v::front::<0>+0x101c>
mov    QWORD PTR [rsp+0x40],rcx
mov    QWORD PTR [rsp+0x78],r13
mov    rax,QWORD PTR [r11+0x8]
mov    QWORD PTR [rsp+0x60],rax
lea    rdi,[rsp+0x200]
xor    r13d,r13d
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x5c8d9]        # 77290 <memset@GLIBC_2.2.5>
mov    rdx,QWORD PTR [rsp+0x78]
mov    rax,QWORD PTR [rdx]
nop
test   rax,rax
je     1aaf0 <front_screen::variants::v::front::<0>+0x530>
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x50]
tzcnt  r11,rax
blsr   rdi,rax
mov    rax,r13
shl    rax,0x6
or     rax,r11
xor    r8d,r8d
cmp    rax,0x15
jbe    1aa11 <front_screen::variants::v::front::<0>+0x451>
xor    eax,eax
mov    rdx,QWORD PTR [rsp+0xb0]
lea    rsp,[rbp-0x28]
pop    rbx
pop    r12
pop    r13
pop    r14
pop    r15
pop    rbp
vzeroupper
ret
inc    QWORD PTR [rsp+0x30]
inc    rax
mov    rcx,QWORD PTR [rsp+0x40]
bzhi   rdx,QWORD PTR [rcx],rax
dec    rdx
mov    QWORD PTR [rsp+0x70],r15
je     1ab48 <front_screen::variants::v::front::<0>+0x588>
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
nop    DWORD PTR [rax]
cmp    rdx,QWORD PTR [rsp+0x38]
ja     1a9f7 <front_screen::variants::v::front::<0>+0x437>
mov    r10,rdx
sub    QWORD PTR [rsp+0x30],rcx
jb     1a9f7 <front_screen::variants::v::front::<0>+0x437>
vmovd  eax,xmm2
movzx  eax,al
mov    rcx,r10
add    DWORD PTR [rsp+rax*4+0x200],ecx
shl    eax,0x8
mov    rsi,QWORD PTR [rsp+0x60]
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    rcx,0x7f
mov    edx,0x7f
cmovb  rdx,rcx
lea    r9d,[rdx+rax*1]
mov    WORD PTR [rsi],r9w
add    rsi,0x2
sub    rcx,rdx
jne    1aac0 <front_screen::variants::v::front::<0>+0x500>
mov    r15,QWORD PTR [rsp+0x70]
mov    rdx,r10
test   r8b,r8b
jne    1ab56 <front_screen::variants::v::front::<0>+0x596>
jmp    1afdb <front_screen::variants::v::front::<0>+0xa1b>
mov    r8b,0x1
test   r15,r15
je     1b512 <front_screen::variants::v::front::<0>+0xf52>
mov    rcx,r15
neg    rcx
mov    r13d,0x1
xor    edi,edi
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x50]
nop    DWORD PTR [rax+0x0]
mov    rax,QWORD PTR [rdx+r13*8]
test   rax,rax
jne    1a9d8 <front_screen::variants::v::front::<0>+0x418>
lea    rax,[rcx+r13*1]
inc    rax
inc    r13
cmp    rax,0x1
jne    1ab20 <front_screen::variants::v::front::<0>+0x560>
mov    r13,r15
mov    rax,r14
jmp    1a9ef <front_screen::variants::v::front::<0>+0x42f>
mov    rsi,QWORD PTR [rsp+0x60]
test   r8b,r8b
je     1afdb <front_screen::variants::v::front::<0>+0xa1b>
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
cmp    r14,QWORD PTR [rsp+0x38]
ja     1a9f5 <front_screen::variants::v::front::<0>+0x435>
sub    rsi,QWORD PTR [rsp+0x60]
sar    rsi,1
mov    rbx,QWORD PTR [rsp+0x48]
mov    QWORD PTR [rbx+0x10],rsi
lea    rdi,[rbx+0x48]
lea    rsi,[rsp+0x200]
mov    edx,0x400
vzeroupper
call   QWORD PTR [rip+0x5c378]        # 77298 <memcpy@GLIBC_2.14>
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
nop    DWORD PTR [rax+0x0]
cmp    rdx,0x100
ja     1b537 <front_screen::variants::v::front::<0>+0xf77>
vpxor  xmm0,xmm0,xmm0
vmovdqa YMMWORD PTR [rsp+0x1e0],ymm0
mov    al,0x1
nop    DWORD PTR [rax+0x0]
cmp    si,0x2
jb     1b537 <front_screen::variants::v::front::<0>+0xf77>
xor    esi,esi
mov    edi,0x1
data16 data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
movzx  r9d,BYTE PTR [rcx+rsi*1]
mov    r8d,r9d
shr    r8d,0x6
mov    r10,QWORD PTR [rsp+r8*8+0x1e0]
bt     r10,r9
jb     1b535 <front_screen::variants::v::front::<0>+0xf75>
shlx   r9,rdi,r9
or     r9,r10
mov    QWORD PTR [rsp+r8*8+0x1e0],r9
inc    rsi
cmp    rdx,rsi
jne    1afa0 <front_screen::variants::v::front::<0>+0x9e0>
jmp    1b537 <front_screen::variants::v::front::<0>+0xf77>
mov    QWORD PTR [rsp+0x80],rdx
neg    r15
mov    QWORD PTR [rsp+0xa8],r15
lea    r9,[rip+0xfffffffffffee4cb]        # 94c0 <front_screen::variants::v5w::STEPS>
vmovdqa ymm0,YMMWORD PTR [rip+0xfffffffffffeb163]        # 6160 <__abi_tag+0x5e64>
vmovdqa ymm3,YMMWORD PTR [rip+0xfffffffffffeb07b]        # 6080 <__abi_tag+0x5d84>
vmovdqa ymm4,YMMWORD PTR [rip+0xfffffffffffeb113]        # 6120 <__abi_tag+0x5e24>
vmovdqa ymm5,YMMWORD PTR [rip+0xfffffffffffeb02b]        # 6040 <__abi_tag+0x5d44>
vmovdqa ymm6,YMMWORD PTR [rip+0xfffffffffffeb0e3]        # 6100 <__abi_tag+0x5e04>
jmp    1b048 <front_screen::variants::v::front::<0>+0xa88>
nop
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],cl
add    rsi,0x2
add    DWORD PTR [rsp+r10*4+0x200],edx
mov    r14,r8
mov    eax,DWORD PTR [rsp+0x50]
nop    DWORD PTR [rax+rax*1+0x0]
test   al,al
jne    1ab56 <front_screen::variants::v::front::<0>+0x596>
mov    rbx,r13
shl    rbx,0x6
lea    r15,[r12+rbx*1]
mov    rax,QWORD PTR [rsp+0x40]
mov    r8,QWORD PTR [rax+r13*8]
shr    r8,1
nop
mov    rax,r11
movzx  edx,BYTE PTR [r15+r11*1]
cmp    rdx,0x21
jae    1b0b0 <front_screen::variants::v::front::<0>+0xaf0>
shl    edx,0x6
vpshufb xmm7,xmm2,XMMWORD PTR [rdx+r9*1-0x40]
vpshufb xmm8,xmm1,XMMWORD PTR [rdx+r9*1-0x30]
vpshufb xmm9,xmm2,XMMWORD PTR [rdx+r9*1-0x10]
vpor   xmm2,xmm8,xmm7
vpshufb xmm8,xmm1,XMMWORD PTR [rdx+r9*1-0x20]
vpor   xmm1,xmm9,xmm8
vmovd  ecx,xmm2
movzx  r10d,cl
xchg   ax,ax
test   rdi,rdi
jne    1b279 <front_screen::variants::v::front::<0>+0xcb9>
jmp    1b390 <front_screen::variants::v::front::<0>+0xdd0>
xchg   ax,ax
mov    r10d,edx
movzx  ecx,BYTE PTR [rsp+rdx*1+0x9f]
add    rdx,0xffffffffffffffdf
vinserti128 ymm9,ymm1,xmm1,0x1
cmp    r10b,0x40
ja     1b110 <front_screen::variants::v::front::<0>+0xb50>
vmovdqa ymm7,YMMWORD PTR [rsp+0xc0]
inc    dl
vmovd  xmm8,edx
vpbroadcastb ymm8,xmm8
vpcmpgtb ymm8,ymm8,ymm0
vperm2i128 ymm9,ymm9,ymm7,0x21
vpalignr ymm9,ymm7,ymm9,0xf
vpblendvb ymm7,ymm7,ymm9,ymm8
vmovdqa YMMWORD PTR [rsp+0xc0],ymm7
xchg   ax,ax
jmp    1b255 <front_screen::variants::v::front::<0>+0xc95>
data16 cs nop WORD PTR [rax+rax*1+0x0]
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
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffeaeef]        # 6060 <__abi_tag+0x5d64>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm11,ymm11,ymm12,0x21
vpalignr ymm11,ymm12,ymm11,0xf
vpblendvb ymm11,ymm11,ymm12,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffeaf51]        # 60e0 <__abi_tag+0x5de4>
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
je     1b390 <front_screen::variants::v::front::<0>+0xdd0>
tzcnt  r11,rdi
blsr   rdi,rdi
bzhi   rdx,r8,r11
shrx   rdx,rdx,rax
cmp    rdx,0x7f
ja     1b2a9 <front_screen::variants::v::front::<0>+0xce9>
mov    BYTE PTR [rsi],dl
mov    BYTE PTR [rsi+0x1],cl
add    rsi,0x2
add    DWORD PTR [rsp+r10*4+0x200],edx
jmp    1b060 <front_screen::variants::v::front::<0>+0xaa0>
mov    rcx,r11
sub    rcx,rax
cmp    rcx,0x16
ja     1b52e <front_screen::variants::v::front::<0>+0xf6e>
mov    QWORD PTR [rsp+0x50],r15
mov    r9,rbx
mov    r14,QWORD PTR [rsp+0x38]
movabs rax,0x4081020408102041
mulx   rax,rax,rax
shr    rax,0x5
mov    rcx,rdx
movabs rbx,0x7efdfbf7efdfbf7f
imul   rcx,rbx
xor    ebx,ebx
movabs r15,0x204081020408102
cmp    rcx,r15
seta   bl
add    rax,rbx
dec    rax
sub    QWORD PTR [rsp+0x30],rax
jb     1b52e <front_screen::variants::v::front::<0>+0xf6e>
mov    rcx,QWORD PTR [rsp+0x80]
add    rcx,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x80],rcx
cmp    rcx,r14
mov    r14,QWORD PTR [rsp+0x68]
mov    rbx,r9
lea    r9,[rip+0xfffffffffffee189]        # 94c0 <front_screen::variants::v5w::STEPS>
mov    r15,QWORD PTR [rsp+0x50]
nop    DWORD PTR [rax+0x0]
ja     1a9f7 <front_screen::variants::v::front::<0>+0x437>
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
jne    1b360 <front_screen::variants::v::front::<0>+0xda0>
nop    DWORD PTR [rax]
jmp    1b060 <front_screen::variants::v::front::<0>+0xaa0>
data16 cs nop WORD PTR [rax+rax*1+0x0]
add    rax,rbx
mov    r8b,0x1
mov    rdx,QWORD PTR [rsp+0x70]
nop    DWORD PTR [rax+rax*1+0x0]
cmp    r13,rdx
jne    1b3b0 <front_screen::variants::v::front::<0>+0xdf0>
mov    r13,rdx
jmp    1b3f7 <front_screen::variants::v::front::<0>+0xe37>
nop    WORD PTR [rax+rax*1+0x0]
inc    r13
mov    r15,0xffffffffffffffc0
sub    r15,rbx
mov    rdi,QWORD PTR [rsp+0xa8]
data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rdx,QWORD PTR [rsp+0x78]
mov    rdx,QWORD PTR [rdx+r13*8]
test   rdx,rdx
jne    1b40b <front_screen::variants::v::front::<0>+0xe4b>
add    r15,0xffffffffffffffc0
lea    rdx,[rdi+r13*1]
inc    rdx
inc    r13
cmp    rdx,0x1
jne    1b3d0 <front_screen::variants::v::front::<0>+0xe10>
mov    r13,QWORD PTR [rsp+0x70]
mov    rdx,r14
xor    edi,edi
sub    rdx,rax
nop
cmp    rdx,0x16
jbe    1b42b <front_screen::variants::v::front::<0>+0xe6b>
jmp    1b52e <front_screen::variants::v::front::<0>+0xf6e>
tzcnt  r11,rdx
blsr   rdi,rdx
mov    rdx,r11
sub    rdx,r15
xor    r8d,r8d
sub    rdx,rax
cmp    rdx,0x16
ja     1b52e <front_screen::variants::v::front::<0>+0xf6e>
mov    DWORD PTR [rsp+0x50],r8d
mov    r8,r14
mov    r14,QWORD PTR [rsp+0x30]
inc    rax
mov    r15,rax
shr    r15,0x3
and    al,0x7
mov    rbx,QWORD PTR [rsp+0x40]
shrx   rax,QWORD PTR [rbx+r15*1],rax
bzhi   rdx,rax,rdx
cmp    rdx,0x7f
jbe    1b020 <front_screen::variants::v::front::<0>+0xa60>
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
sub    r14,rax
mov    QWORD PTR [rsp+0x30],r14
jb     1b52e <front_screen::variants::v::front::<0>+0xf6e>
mov    rcx,QWORD PTR [rsp+0x80]
add    rcx,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x80],rcx
cmp    rcx,QWORD PTR [rsp+0x38]
ja     1a9f7 <front_screen::variants::v::front::<0>+0x437>
mov    r14,r8
add    DWORD PTR [rsp+r10*4+0x200],edx
shl    r10d,0x8
data16 cs nop WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    eax,0x7f
cmovb  rax,rdx
lea    ecx,[rax+r10*1]
mov    WORD PTR [rsi],cx
add    rsi,0x2
sub    rdx,rax
jne    1b4f0 <front_screen::variants::v::front::<0>+0xf30>
jmp    1b034 <front_screen::variants::v::front::<0>+0xa74>
xor    edi,edi
mov    r13,r15
mov    rax,r14
vmovdqa ymm1,YMMWORD PTR [rsp+0x80]
vmovdqa xmm2,XMMWORD PTR [rsp+0x50]
jmp    1a9ef <front_screen::variants::v::front::<0>+0x42f>
xor    eax,eax
jmp    1a9f7 <front_screen::variants::v::front::<0>+0x437>
xor    eax,eax
mov    QWORD PTR [rsp+0xb0],r14
mov    BYTE PTR [r11+0x451],al
mov    eax,0x1
jmp    1a9f7 <front_screen::variants::v::front::<0>+0x437>
lea    rax,[r11+0x18]
mov    ecx,0x8
mov    r8d,0x8
mov    r14,rbx
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r14
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x48]
mov    rdi,rbx
mov    rbx,r14
mov    r14,QWORD PTR [rsp+0x68]
mov    QWORD PTR [r11+0x40],0x0
cmp    rbx,QWORD PTR [r11+0x30]
jbe    1a658 <front_screen::variants::v::front::<0>+0x98>
lea    rax,[r11+0x30]
mov    ecx,0x8
mov    r8d,0x8
mov    r14,rbx
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r14
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x48]
mov    rdi,rbx
mov    rbx,r14
mov    r14,QWORD PTR [rsp+0x68]
mov    r13,QWORD PTR [r11+0x20]
mov    r8,QWORD PTR [r11+0x38]
test   r15,r15
jne    1a665 <front_screen::variants::v::front::<0>+0xa5>
jmp    1a6d8 <front_screen::variants::v::front::<0>+0x118>
mov    ecx,0x2
mov    r8d,0x2
mov    rdi,r11
xor    esi,esi
vzeroupper
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    r11,QWORD PTR [rsp+0x48]
mov    r13,QWORD PTR [r11+0x20]
mov    rcx,QWORD PTR [r11+0x38]
jmp    1a989 <front_screen::variants::v::front::<0>+0x3c9>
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
