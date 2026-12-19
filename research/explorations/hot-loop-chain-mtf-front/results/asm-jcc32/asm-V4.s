000000000001b9a0 <front_screen::variants::v::front::<16>>:
push   rbp
mov    rbp,rsp
push   r15
push   r14
push   r13
push   r12
push   rbx
and    rsp,0xffffffffffffffc0
sub    rsp,0xa00
mov    r15,rdx
mov    WORD PTR [rcx+0x450],0x0
mov    rax,QWORD PTR [rdi+0x100]
mov    QWORD PTR [rsp+0x10],rax
cmp    rax,0x7fffffff
seta   al
mov    QWORD PTR [rcx+0x448],0x0
cmp    rdx,0x1000000
setae  dl
or     dl,al
je     1b9f9 <front_screen::variants::v::front::<16>+0x59>
xor    eax,eax
jmp    1bdee <front_screen::variants::v::front::<16>+0x44e>
mov    r12,rsi
mov    rbx,r15
shr    rbx,0x6
lea    r14,[rbx+0x3]
mov    QWORD PTR [rcx+0x28],0x0
cmp    r14,QWORD PTR [rcx+0x18]
mov    QWORD PTR [rsp],rcx
mov    QWORD PTR [rsp+0x20],rbx
nop    DWORD PTR [rax+0x0]
ja     1cccd <front_screen::variants::v::front::<16>+0x132d>
mov    QWORD PTR [rcx+0x40],0x0
cmp    r14,QWORD PTR [rcx+0x30]
ja     1cd0a <front_screen::variants::v::front::<16>+0x136a>
mov    QWORD PTR [rsp+0xa0],r14
mov    r13,QWORD PTR [rcx+0x20]
mov    r14,QWORD PTR [rcx+0x38]
test   rbx,rbx
je     1bac8 <front_screen::variants::v::front::<16>+0x128>
lea    rax,[rbx*8+0x0]
xor    edx,edx
vpbroadcastb ymm0,BYTE PTR [rip+0xfffffffffffeac12]        # 6672 <__abi_tag+0x6376>
vpxor  xmm1,xmm1,xmm1
data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vmovdqu ymm2,YMMWORD PTR [r12+rdx*8]
vmovdqu ymm3,YMMWORD PTR [r12+rdx*8+0x20]
vpmaxub ymm4,ymm2,ymm0
vpcmpeqb ymm4,ymm2,ymm4
vpmovmskb esi,ymm4
vpmaxub ymm4,ymm3,ymm0
vpcmpeqb ymm4,ymm3,ymm4
vpmovmskb r8d,ymm4
shl    r8,0x20
or     r8,rsi
mov    QWORD PTR [r13+rdx*1+0x0],r8
vpcmpeqb ymm2,ymm2,ymm1
vpmovmskb esi,ymm2
vpcmpeqb ymm2,ymm3,ymm1
vpmovmskb r8d,ymm2
shl    r8,0x20
or     r8,rsi
not    r8
mov    QWORD PTR [r14+rdx*1],r8
add    rdx,0x8
cmp    rax,rdx
jne    1ba70 <front_screen::variants::v::front::<16>+0xd0>
mov    rax,r15
and    rax,0x3f
mov    QWORD PTR [rsp+0x8],r15
je     1baf2 <front_screen::variants::v::front::<16>+0x152>
mov    edx,r15d
and    edx,0xffffc0
nop
cmp    eax,0x8
jae    1bafd <front_screen::variants::v::front::<16>+0x15d>
xor    r8d,r8d
xor    r9d,r9d
xor    esi,esi
jmp    1bc33 <front_screen::variants::v::front::<16>+0x293>
xor    r9d,r9d
xor    r8d,r8d
jmp    1bc72 <front_screen::variants::v::front::<16>+0x2d2>
mov    esi,r15d
and    esi,0x38
lea    r8,[rdx+r12*1]
add    r8,0x4
vmovdqa ymm1,YMMWORD PTR [rip+0xfffffffffffea58d]        # 60a0 <__abi_tag+0x5da4>
vpxor  xmm0,xmm0,xmm0
xor    r9d,r9d
vpbroadcastq ymm2,QWORD PTR [rip+0xfffffffffffea6bd]        # 61e0 <__abi_tag+0x5ee4>
vpxor  xmm3,xmm3,xmm3
vpcmpeqd xmm5,xmm5,xmm5
vpbroadcastq ymm7,QWORD PTR [rip+0xfffffffffffea674]        # 61a8 <__abi_tag+0x5eac>
vpbroadcastq ymm8,QWORD PTR [rip+0xfffffffffffea643]        # 6180 <__abi_tag+0x5e84>
vmovdqa xmm9,XMMWORD PTR [rip+0xfffffffffffea7ab]        # 62f0 <__abi_tag+0x5ff4>
vpxor  xmm10,xmm10,xmm10
vpxor  xmm4,xmm4,xmm4
vpxor  xmm6,xmm6,xmm6
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
vpaddq ymm11,ymm1,ymm2
vmovd  xmm12,DWORD PTR [r8+r9*1-0x4]
vmovd  xmm13,DWORD PTR [r8+r9*1]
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
add    r9,0x8
vpaddq ymm1,ymm8,ymm1
cmp    rsi,r9
jne    1bb60 <front_screen::variants::v::front::<16>+0x1c0>
vpor   ymm0,ymm10,ymm0
vextracti128 xmm1,ymm0,0x1
vpor   xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpor   xmm0,xmm0,xmm1
vmovq  r8,xmm0
vpor   ymm0,ymm6,ymm4
vextracti128 xmm1,ymm0,0x1
vpor   xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpor   xmm0,xmm0,xmm1
vmovq  r9,xmm0
cmp    eax,esi
je     1bc72 <front_screen::variants::v::front::<16>+0x2d2>
add    rdx,r12
cs nop WORD PTR [rax+rax*1+0x0]
movzx  r10d,BYTE PTR [rdx+rsi*1]
xor    r11d,r11d
test   r10b,r10b
setne  r11b
shlx   r11,r11,rsi
or     r9,r11
xor    r11d,r11d
cmp    r10b,0x2
setae  r11b
shlx   r10,r11,rsi
inc    rsi
or     r8,r10
cmp    rax,rsi
jne    1bc40 <front_screen::variants::v::front::<16>+0x2a0>
bts    r9,rax
mov    QWORD PTR [r13+rbx*8+0x0],r8
mov    QWORD PTR [r14+rbx*8],r9
mov    QWORD PTR [r13+rbx*8+0x8],0x0
mov    QWORD PTR [r14+rbx*8+0x8],0x0
mov    QWORD PTR [r13+rbx*8+0x10],0x0
mov    QWORD PTR [r14+rbx*8+0x10],0x0
mov    rax,QWORD PTR [rsp+0xa0]
mov    QWORD PTR [rcx+0x28],rax
mov    QWORD PTR [rcx+0x40],rax
vmovups xmm0,XMMWORD PTR [rdi]
vmovaps XMMWORD PTR [rsp+0x30],xmm0
vmovups xmm0,XMMWORD PTR [rdi+0x10]
vmovaps YMMWORD PTR [rsp+0x40],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xe0]
vmovaps YMMWORD PTR [rsp+0x580],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xc0]
vmovaps YMMWORD PTR [rsp+0x560],ymm0
vmovups ymm0,YMMWORD PTR [rdi+0xa0]
vmovaps YMMWORD PTR [rsp+0x540],ymm0
vmovdqu ymm0,YMMWORD PTR [rdi+0x20]
vmovups ymm1,YMMWORD PTR [rdi+0x40]
vmovups ymm2,YMMWORD PTR [rdi+0x60]
mov    QWORD PTR [rsp+0x98],rdi
vmovdqu ymm3,YMMWORD PTR [rdi+0x80]
vmovdqa YMMWORD PTR [rsp+0x520],ymm3
vmovaps YMMWORD PTR [rsp+0x500],ymm2
vmovaps YMMWORD PTR [rsp+0x4e0],ymm1
vmovdqa YMMWORD PTR [rsp+0x4c0],ymm0
movabs rax,0x204081022000000
mov    rdx,QWORD PTR [rsp+0x10]
mulx   rax,rax,rax
mov    QWORD PTR [rcx+0x10],0x0
mov    r15,rax
mov    rdx,QWORD PTR [rsp+0x8]
add    rdx,rax
add    rdx,0x3
cmp    rdx,QWORD PTR [rcx]
ja     1cd3a <front_screen::variants::v::front::<16>+0x139a>
mov    QWORD PTR [rsp+0x60],r14
mov    QWORD PTR [rsp+0xa0],r13
mov    rax,QWORD PTR [rcx+0x8]
mov    QWORD PTR [rsp+0x28],rax
lea    rdi,[rsp+0xc0]
xor    r13d,r13d
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x5b4ed]        # 77290 <memset@GLIBC_2.2.5>
mov    rdx,QWORD PTR [rsp+0xa0]
mov    rax,QWORD PTR [rdx]
test   rax,rax
je     1beb9 <front_screen::variants::v::front::<16>+0x519>
mov    r8,QWORD PTR [rsp+0x60]
vmovdqa ymm1,YMMWORD PTR [rsp+0x40]
vmovdqa xmm2,XMMWORD PTR [rsp+0x30]
mov    r14,r15
tzcnt  rcx,rax
blsr   rsi,rax
mov    rax,r13
shl    rax,0x6
or     rax,rcx
xor    edi,edi
cmp    rax,0x15
jbe    1be00 <front_screen::variants::v::front::<16>+0x460>
xor    eax,eax
mov    rdx,QWORD PTR [rsp+0x18]
lea    rsp,[rbp-0x28]
pop    rbx
pop    r12
pop    r13
pop    r14
pop    r15
pop    rbp
vzeroupper
ret
inc    r14
inc    rax
bzhi   rdx,QWORD PTR [r8],rax
dec    rdx
je     1bf18 <front_screen::variants::v::front::<16>+0x578>
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    r8,rdx
sub    r8,rax
shr    r8,1
add    r8,rax
shr    r8,0x6
movabs rax,0x7efdfbf7efdfbf7f
imul   rax,rdx
movabs r10,0x204081020408102
xor    r9d,r9d
cmp    rax,r10
seta   r9b
add    r9,r8
xor    eax,eax
sub    r9,0x1
cmovb  r9,rax
cmp    rdx,QWORD PTR [rsp+0x10]
ja     1bde9 <front_screen::variants::v::front::<16>+0x449>
mov    QWORD PTR [rsp+0x40],rdx
sub    r14,r9
jb     1bde9 <front_screen::variants::v::front::<16>+0x449>
vmovd  eax,xmm2
movzx  eax,al
shl    eax,0x8
mov    r15,QWORD PTR [rsp+0x28]
mov    rdx,QWORD PTR [rsp+0x40]
nop
cmp    rdx,0x7f
mov    r8d,0x7f
cmovb  r8,rdx
lea    r10d,[r8+rax*1]
mov    WORD PTR [r15],r10w
add    r15,0x2
sub    rdx,r8
jne    1be90 <front_screen::variants::v::front::<16>+0x4f0>
test   dil,dil
jne    1bf2b <front_screen::variants::v::front::<16>+0x58b>
jmp    1c79b <front_screen::variants::v::front::<16>+0xdfb>
mov    dil,0x1
test   rbx,rbx
mov    r14,r15
je     1cc94 <front_screen::variants::v::front::<16>+0x12f4>
mov    rcx,rbx
neg    rcx
mov    r13d,0x1
xor    esi,esi
mov    r8,QWORD PTR [rsp+0x60]
vmovdqa ymm1,YMMWORD PTR [rsp+0x40]
vmovdqa xmm2,XMMWORD PTR [rsp+0x30]
mov    r11,QWORD PTR [rsp+0x8]
nop    DWORD PTR [rax+0x0]
mov    rax,QWORD PTR [rdx+r13*8]
test   rax,rax
jne    1bdcb <front_screen::variants::v::front::<16>+0x42b>
lea    rax,[rcx+r13*1]
inc    rax
inc    r13
cmp    rax,0x1
jne    1bef0 <front_screen::variants::v::front::<16>+0x550>
mov    r13,rbx
mov    rax,r11
jmp    1bde1 <front_screen::variants::v::front::<16>+0x441>
mov    QWORD PTR [rsp+0x40],rdx
mov    r15,QWORD PTR [rsp+0x28]
test   dil,dil
je     1c79b <front_screen::variants::v::front::<16>+0xdfb>
mov    r14,QWORD PTR [rsp+0x28]
sub    r15,r14
mov    rbx,r15
sar    rbx,1
lea    rdi,[rsp+0x5c0]
mov    edx,0x400
xor    esi,esi
vzeroupper
call   QWORD PTR [rip+0x5b33f]        # 77290 <memset@GLIBC_2.2.5>
movabs rcx,0x3ffffffffffffffe
nop    DWORD PTR [rax+rax*1+0x0]
and    rcx,rbx
je     1bf9e <front_screen::variants::v::front::<16>+0x5fe>
xor    eax,eax
nop    WORD PTR [rax+rax*1+0x0]
movzx  edx,WORD PTR [r14+rax*2]
movzx  esi,dl
shr    edx,0x8
add    DWORD PTR [rsp+rdx*4+0xc0],esi
movzx  edx,WORD PTR [r14+rax*2+0x2]
movzx  esi,dl
shr    edx,0x8
add    DWORD PTR [rsp+rdx*4+0x5c0],esi
add    rax,0x2
cmp    rcx,rax
jne    1bf70 <front_screen::variants::v::front::<16>+0x5d0>
test   r15b,0x2
mov    rax,QWORD PTR [rsp]
je     1bfba <front_screen::variants::v::front::<16>+0x61a>
movzx  ecx,WORD PTR [r14+rcx*2]
movzx  edx,cl
shr    ecx,0x8
add    DWORD PTR [rsp+rcx*4+0xc0],edx
vmovdqu ymm0,YMMWORD PTR [rsp+0xc0]
vmovdqu ymm1,YMMWORD PTR [rsp+0xe0]
vmovdqu ymm2,YMMWORD PTR [rsp+0x100]
vmovdqu ymm3,YMMWORD PTR [rsp+0x120]
vpaddd ymm0,ymm0,YMMWORD PTR [rsp+0x5c0]
vpaddd ymm1,ymm1,YMMWORD PTR [rsp+0x5e0]
vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x600]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x620]
vmovdqu YMMWORD PTR [rsp+0xc0],ymm0
vmovdqu YMMWORD PTR [rsp+0xe0],ymm1
vmovdqu YMMWORD PTR [rsp+0x100],ymm2
vmovdqu YMMWORD PTR [rsp+0x120],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x140]
vmovdqu ymm1,YMMWORD PTR [rsp+0x160]
vmovdqu ymm2,YMMWORD PTR [rsp+0x180]
vmovdqu ymm3,YMMWORD PTR [rsp+0x1a0]
vpaddd ymm0,ymm0,YMMWORD PTR [rsp+0x640]
vpaddd ymm1,ymm1,YMMWORD PTR [rsp+0x660]
vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x680]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x6a0]
vmovdqu YMMWORD PTR [rsp+0x140],ymm0
vmovdqu YMMWORD PTR [rsp+0x160],ymm1
vmovdqu YMMWORD PTR [rsp+0x180],ymm2
vmovdqu YMMWORD PTR [rsp+0x1a0],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x1c0]
vmovdqu ymm1,YMMWORD PTR [rsp+0x1e0]
vmovdqu ymm2,YMMWORD PTR [rsp+0x200]
vmovdqu ymm3,YMMWORD PTR [rsp+0x220]
vpaddd ymm0,ymm0,YMMWORD PTR [rsp+0x6c0]
vpaddd ymm1,ymm1,YMMWORD PTR [rsp+0x6e0]
vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x700]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x720]
vmovdqu YMMWORD PTR [rsp+0x1c0],ymm0
vmovdqu YMMWORD PTR [rsp+0x1e0],ymm1
vmovdqu YMMWORD PTR [rsp+0x200],ymm2
vmovdqu YMMWORD PTR [rsp+0x220],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x240]
vmovdqu ymm1,YMMWORD PTR [rsp+0x260]
vmovdqu ymm2,YMMWORD PTR [rsp+0x280]
vmovdqu ymm3,YMMWORD PTR [rsp+0x2a0]
vpaddd ymm0,ymm0,YMMWORD PTR [rsp+0x740]
vpaddd ymm1,ymm1,YMMWORD PTR [rsp+0x760]
vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x780]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x7a0]
vmovdqu YMMWORD PTR [rsp+0x240],ymm0
vmovdqu YMMWORD PTR [rsp+0x260],ymm1
vmovdqu YMMWORD PTR [rsp+0x280],ymm2
vmovdqu YMMWORD PTR [rsp+0x2a0],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x2c0]
vmovdqu ymm1,YMMWORD PTR [rsp+0x2e0]
vmovdqu ymm2,YMMWORD PTR [rsp+0x300]
vmovdqu ymm3,YMMWORD PTR [rsp+0x320]
vpaddd ymm0,ymm0,YMMWORD PTR [rsp+0x7c0]
vpaddd ymm1,ymm1,YMMWORD PTR [rsp+0x7e0]
vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x800]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x820]
vmovdqu YMMWORD PTR [rsp+0x2c0],ymm0
vmovdqu YMMWORD PTR [rsp+0x2e0],ymm1
vmovdqu YMMWORD PTR [rsp+0x300],ymm2
vmovdqu YMMWORD PTR [rsp+0x320],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x340]
vmovdqu ymm1,YMMWORD PTR [rsp+0x360]
vmovdqu ymm2,YMMWORD PTR [rsp+0x380]
vmovdqu ymm3,YMMWORD PTR [rsp+0x3a0]
vpaddd ymm0,ymm0,YMMWORD PTR [rsp+0x840]
vpaddd ymm1,ymm1,YMMWORD PTR [rsp+0x860]
vpaddd ymm2,ymm2,YMMWORD PTR [rsp+0x880]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x8a0]
vmovdqu YMMWORD PTR [rsp+0x340],ymm0
vmovdqu YMMWORD PTR [rsp+0x360],ymm1
vmovdqu YMMWORD PTR [rsp+0x380],ymm2
vmovdqu YMMWORD PTR [rsp+0x3a0],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x3c0]
vmovdqu ymm1,YMMWORD PTR [rsp+0x3e0]
vmovdqu ymm2,YMMWORD PTR [rsp+0x400]
vmovdqu ymm3,YMMWORD PTR [rsp+0x420]
vpaddd ymm7,ymm0,YMMWORD PTR [rsp+0x8c0]
vpaddd ymm6,ymm1,YMMWORD PTR [rsp+0x8e0]
vpaddd ymm5,ymm2,YMMWORD PTR [rsp+0x900]
vpaddd ymm3,ymm3,YMMWORD PTR [rsp+0x920]
vmovdqu YMMWORD PTR [rsp+0x3c0],ymm7
vmovdqu YMMWORD PTR [rsp+0x3e0],ymm6
vmovdqu YMMWORD PTR [rsp+0x400],ymm5
vmovdqu YMMWORD PTR [rsp+0x420],ymm3
vmovdqu ymm0,YMMWORD PTR [rsp+0x440]
vmovdqu ymm1,YMMWORD PTR [rsp+0x460]
vmovdqu ymm8,YMMWORD PTR [rsp+0x480]
vmovdqu ymm9,YMMWORD PTR [rsp+0x4a0]
vpaddd ymm4,ymm0,YMMWORD PTR [rsp+0x940]
vpaddd ymm2,ymm1,YMMWORD PTR [rsp+0x960]
vpaddd ymm1,ymm8,YMMWORD PTR [rsp+0x980]
vmovdqa YMMWORD PTR [rsp+0x60],ymm1
vpaddd ymm0,ymm9,YMMWORD PTR [rsp+0x9a0]
vmovdqa YMMWORD PTR [rsp+0xa0],ymm0
vmovdqu YMMWORD PTR [rsp+0x440],ymm4
vmovdqu YMMWORD PTR [rsp+0x460],ymm2
vmovdqu YMMWORD PTR [rsp+0x480],ymm1
vmovdqu YMMWORD PTR [rsp+0x4a0],ymm0
vpmovzxdq ymm8,XMMWORD PTR [rsp+0xc0]
vpmovzxdq ymm9,XMMWORD PTR [rsp+0xd0]
vpmovzxdq ymm10,XMMWORD PTR [rsp+0xe0]
vpmovzxdq ymm11,XMMWORD PTR [rsp+0xf0]
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x100]
vpaddq ymm8,ymm8,ymm12
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x110]
vpaddq ymm9,ymm9,ymm12
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x120]
vpaddq ymm10,ymm10,ymm12
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x130]
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x140]
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x150]
vpmovzxdq ymm15,XMMWORD PTR [rsp+0x160]
vpaddq ymm11,ymm11,ymm12
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x180]
vpaddq ymm12,ymm13,ymm12
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x170]
vpmovzxdq ymm0,XMMWORD PTR [rsp+0x190]
vpaddq ymm8,ymm8,ymm12
vpaddq ymm0,ymm14,ymm0
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x1a0]
vpaddq ymm1,ymm9,ymm0
vpaddq ymm9,ymm15,ymm12
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x1b0]
vpaddq ymm10,ymm10,ymm9
vpaddq ymm9,ymm13,ymm12
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x1c0]
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x1d0]
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x1e0]
vpaddq ymm15,ymm11,ymm9
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x200]
vpaddq ymm9,ymm12,ymm9
vpmovzxdq ymm11,XMMWORD PTR [rsp+0x210]
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x220]
vpaddq ymm11,ymm13,ymm11
vpaddq ymm12,ymm14,ymm12
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x1f0]
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x230]
vpmovzxdq ymm0,XMMWORD PTR [rsp+0x240]
vpaddq ymm13,ymm13,ymm14
vpaddq ymm0,ymm9,ymm0
vpmovzxdq ymm9,XMMWORD PTR [rsp+0x250]
vpaddq ymm8,ymm8,ymm0
vpaddq ymm0,ymm11,ymm9
vpmovzxdq ymm11,XMMWORD PTR [rsp+0x260]
vpaddq ymm9,ymm1,ymm0
vpaddq ymm0,ymm12,ymm11
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x270]
vpaddq ymm11,ymm10,ymm0
vpaddq ymm0,ymm13,ymm1
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x280]
vpmovzxdq ymm10,XMMWORD PTR [rsp+0x290]
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x2a0]
vpaddq ymm12,ymm15,ymm0
vpmovzxdq ymm0,XMMWORD PTR [rsp+0x2c0]
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x2d0]
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x2e0]
vpaddq ymm1,ymm10,ymm1
vpaddq ymm10,ymm13,ymm14
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x2b0]
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x2f0]
vpmovzxdq ymm15,XMMWORD PTR [rsp+0x300]
vpaddq ymm13,ymm13,ymm14
vpaddq ymm0,ymm15,ymm0
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x310]
vpaddq ymm1,ymm14,ymm1
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x320]
vpaddq ymm14,ymm10,ymm14
vpmovzxdq ymm10,XMMWORD PTR [rsp+0x330]
vpmovzxdq ymm15,XMMWORD PTR [rsp+0x340]
vpaddq ymm13,ymm13,ymm10
vpaddq ymm0,ymm15,ymm0
vpmovzxdq ymm15,XMMWORD PTR [rsp+0x350]
vpaddq ymm10,ymm8,ymm0
vpaddq ymm0,ymm15,ymm1
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x360]
vpaddq ymm8,ymm9,ymm0
vpaddq ymm0,ymm14,ymm1
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x370]
vpaddq ymm11,ymm11,ymm0
vpaddq ymm0,ymm13,ymm1
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x380]
vpmovzxdq ymm13,XMMWORD PTR [rsp+0x390]
vpmovzxdq ymm14,XMMWORD PTR [rsp+0x3a0]
vpaddq ymm9,ymm12,ymm0
vpmovzxdq ymm0,xmm7
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x3d0]
vpaddq ymm0,ymm1,ymm0
vpaddq ymm1,ymm13,ymm7
vpmovzxdq ymm7,XMMWORD PTR [rsp+0x3b0]
vpmovzxdq ymm6,xmm6
vpaddq ymm6,ymm14,ymm6
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x3f0]
vpaddq ymm7,ymm12,ymm7
vpmovzxdq ymm5,xmm5
vpmovzxdq ymm12,XMMWORD PTR [rsp+0x410]
vpaddq ymm0,ymm0,ymm5
vpaddq ymm1,ymm12,ymm1
vpmovzxdq ymm3,xmm3
vpaddq ymm3,ymm6,ymm3
vpmovzxdq ymm5,XMMWORD PTR [rsp+0x430]
vpaddq ymm5,ymm7,ymm5
vpmovzxdq ymm4,xmm4
vpaddq ymm0,ymm0,ymm4
vpaddq ymm0,ymm10,ymm0
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x450]
vpaddq ymm1,ymm1,ymm4
vpmovzxdq ymm2,xmm2
vpaddq ymm2,ymm3,ymm2
vpaddq ymm2,ymm11,ymm2
vpmovzxdq ymm3,XMMWORD PTR [rsp+0x470]
vpaddq ymm3,ymm5,ymm3
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x60]
vpaddq ymm0,ymm0,ymm4
vpmovzxdq ymm4,XMMWORD PTR [rsp+0x490]
vpaddq ymm1,ymm1,ymm4
vpaddq ymm1,ymm8,ymm1
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0xa0]
vpaddq ymm1,ymm2,ymm1
vpaddq ymm0,ymm1,ymm0
vpmovzxdq ymm1,XMMWORD PTR [rsp+0x4b0]
vpaddq ymm1,ymm3,ymm1
vpaddq ymm1,ymm9,ymm1
vpaddq ymm0,ymm1,ymm0
vextracti128 xmm1,ymm0,0x1
vpaddq xmm0,xmm0,xmm1
vpshufd xmm1,xmm0,0xee
vpaddq xmm0,xmm0,xmm1
vmovq  rcx,xmm0
cmp    rcx,QWORD PTR [rsp+0x10]
ja     1bde7 <front_screen::variants::v::front::<16>+0x447>
mov    QWORD PTR [rax+0x10],rbx
lea    rdi,[rax+0x48]
lea    rsi,[rsp+0xc0]
mov    edx,0x400
mov    QWORD PTR [rsp+0x18],rcx
vzeroupper
call   QWORD PTR [rip+0x5abba]        # 77298 <memcpy@GLIBC_2.14>
mov    rcx,QWORD PTR [rsp+0x18]
mov    rax,QWORD PTR [rsp]
cmp    rcx,0x1000000
setb   BYTE PTR [rax+0x450]
mov    QWORD PTR [rax+0x448],rcx
mov    rdx,QWORD PTR [rsp+0x98]
movzx  edi,WORD PTR [rdx+0x108]
xor    ecx,ecx
mov    r8,rdi
sub    r8,0x1
mov    esi,0x0
cmovae rsi,r8
nop    DWORD PTR [rax]
cmp    rsi,0x100
ja     1ccbd <front_screen::variants::v::front::<16>+0x131d>
vpxor  xmm0,xmm0,xmm0
vmovdqa YMMWORD PTR [rsp+0x5c0],ymm0
mov    cl,0x1
nop    DWORD PTR [rax+0x0]
cmp    di,0x2
jb     1ccbd <front_screen::variants::v::front::<16>+0x131d>
xor    edi,edi
mov    r8d,0x1
data16 data16 data16 data16 cs nop WORD PTR [rax+rax*1+0x0]
movzx  r10d,BYTE PTR [rdx+rdi*1]
mov    r9d,r10d
shr    r9d,0x6
mov    r11,QWORD PTR [rsp+r9*8+0x5c0]
bt     r11,r10
jb     1ccbb <front_screen::variants::v::front::<16>+0x131b>
shlx   r10,r8,r10
or     r10,r11
mov    QWORD PTR [rsp+r9*8+0x5c0],r10
inc    rdi
cmp    rsi,rdi
jne    1c760 <front_screen::variants::v::front::<16>+0xdc0>
jmp    1ccbd <front_screen::variants::v::front::<16>+0x131d>
mov    rax,rbx
neg    rax
mov    QWORD PTR [rsp+0x90],rax
lea    r8,[rip+0xfffffffffffecd10]        # 94c0 <front_screen::variants::v5w::STEPS>
vmovdqa ymm0,YMMWORD PTR [rip+0xfffffffffffe99a8]        # 6160 <__abi_tag+0x5e64>
vmovdqa ymm3,YMMWORD PTR [rip+0xfffffffffffe98c0]        # 6080 <__abi_tag+0x5d84>
vmovdqa ymm4,YMMWORD PTR [rip+0xfffffffffffe9958]        # 6120 <__abi_tag+0x5e24>
vmovdqa ymm5,YMMWORD PTR [rip+0xfffffffffffe9870]        # 6040 <__abi_tag+0x5d44>
vmovdqa ymm6,YMMWORD PTR [rip+0xfffffffffffe9928]        # 6100 <__abi_tag+0x5e04>
jmp    1c7f4 <front_screen::variants::v::front::<16>+0xe54>
nop    WORD PTR [rax+rax*1+0x0]
mov    BYTE PTR [r15],dl
mov    BYTE PTR [r15+0x1],r10b
add    r15,0x2
test   r9b,r9b
jne    1bf2b <front_screen::variants::v::front::<16>+0x58b>
mov    rax,r13
shl    rax,0x6
mov    QWORD PTR [rsp+0x30],rax
lea    r11,[r12+rax*1]
mov    rax,QWORD PTR [rsp+0x60]
mov    rdi,QWORD PTR [rax+r13*8]
shr    rdi,1
mov    rax,rcx
movzx  r9d,BYTE PTR [r11+rcx*1]
cmp    r9,0x21
jae    1c860 <front_screen::variants::v::front::<16>+0xec0>
shl    r9d,0x6
vpshufb xmm7,xmm2,XMMWORD PTR [r9+r8*1-0x40]
vpshufb xmm8,xmm1,XMMWORD PTR [r9+r8*1-0x30]
vpshufb xmm9,xmm2,XMMWORD PTR [r9+r8*1-0x10]
vpor   xmm2,xmm8,xmm7
vpshufb xmm8,xmm1,XMMWORD PTR [r9+r8*1-0x20]
vpor   xmm1,xmm9,xmm8
vmovd  r10d,xmm2
test   rsi,rsi
jne    1ca29 <front_screen::variants::v::front::<16>+0x1089>
jmp    1cb30 <front_screen::variants::v::front::<16>+0x1190>
nop    WORD PTR [rax+rax*1+0x0]
mov    r10d,r9d
movzx  edx,BYTE PTR [rsp+r9*1+0x49f]
add    r9,0xffffffffffffffdf
vinserti128 ymm9,ymm1,xmm1,0x1
cmp    r10b,0x40
ja     1c8c0 <front_screen::variants::v::front::<16>+0xf20>
vmovdqa ymm7,YMMWORD PTR [rsp+0x4c0]
inc    r9b
vmovd  xmm8,r9d
vpbroadcastb ymm8,xmm8
vpcmpgtb ymm8,ymm8,ymm0
vperm2i128 ymm9,ymm9,ymm7,0x21
vpalignr ymm9,ymm7,ymm9,0xf
vpblendvb ymm7,ymm7,ymm9,ymm8
vmovdqa YMMWORD PTR [rsp+0x4c0],ymm7
jmp    1ca06 <front_screen::variants::v::front::<16>+0x1066>
cs nop WORD PTR [rax+rax*1+0x0]
vmovd  xmm7,r9d
vpbroadcastb ymm7,xmm7
vmovdqa ymm11,YMMWORD PTR [rsp+0x4c0]
vmovdqa ymm12,YMMWORD PTR [rsp+0x4e0]
vmovdqa ymm13,YMMWORD PTR [rsp+0x500]
vmovdqa ymm14,YMMWORD PTR [rsp+0x520]
vmovdqa ymm10,YMMWORD PTR [rsp+0x540]
vmovdqa ymm8,YMMWORD PTR [rsp+0x560]
vpmaxub ymm15,ymm7,ymm0
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm9,ymm9,ymm11,0x21
vpalignr ymm9,ymm11,ymm9,0xf
vpblendvb ymm9,ymm11,ymm9,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffe973e]        # 6060 <__abi_tag+0x5d64>
vpcmpeqb ymm15,ymm15,ymm7
vperm2i128 ymm11,ymm11,ymm12,0x21
vpalignr ymm11,ymm12,ymm11,0xf
vpblendvb ymm11,ymm11,ymm12,ymm15
vpminub ymm15,ymm7,YMMWORD PTR [rip+0xfffffffffffe97a0]        # 60e0 <__abi_tag+0x5de4>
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
vmovdqa ymm15,YMMWORD PTR [rsp+0x580]
vperm2i128 ymm8,ymm8,ymm15,0x21
vpalignr ymm8,ymm15,ymm8,0xf
vpblendvb ymm7,ymm8,ymm15,ymm7
vmovdqa YMMWORD PTR [rsp+0x4c0],ymm9
vmovdqa YMMWORD PTR [rsp+0x4e0],ymm11
vmovdqa YMMWORD PTR [rsp+0x500],ymm12
vmovdqa YMMWORD PTR [rsp+0x520],ymm13
vmovdqa YMMWORD PTR [rsp+0x540],ymm14
vmovdqa YMMWORD PTR [rsp+0x560],ymm10
vmovdqa YMMWORD PTR [rsp+0x580],ymm7
vpalignr xmm1,xmm1,xmm2,0xf
vpslldq xmm7,xmm2,0x1
vmovd  xmm8,edx
vpor   xmm2,xmm8,xmm7
vmovd  r10d,xmm2
xchg   ax,ax
test   rsi,rsi
je     1cb30 <front_screen::variants::v::front::<16>+0x1190>
tzcnt  rcx,rsi
blsr   rsi,rsi
bzhi   rdx,rdi,rcx
shrx   rdx,rdx,rax
nop    DWORD PTR [rax]
cmp    rdx,0x7f
ja     1ca56 <front_screen::variants::v::front::<16>+0x10b6>
mov    BYTE PTR [r15],dl
mov    BYTE PTR [r15+0x1],r10b
add    r15,0x2
jmp    1c810 <front_screen::variants::v::front::<16>+0xe70>
mov    r9,rcx
sub    r9,rax
nop    DWORD PTR [rax+0x0]
cmp    r9,0x16
ja     1ccb4 <front_screen::variants::v::front::<16>+0x1314>
mov    r8,r11
mov    rbx,QWORD PTR [rsp+0x10]
movabs rax,0x4081020408102041
mulx   rax,rax,rax
shr    rax,0x5
mov    r9,rdx
mov    r11,r14
movabs r14,0x7efdfbf7efdfbf7f
imul   r9,r14
mov    QWORD PTR [rsp+0x18],r11
xor    r14d,r14d
movabs r11,0x204081020408102
cmp    r9,r11
seta   r14b
add    rax,r14
dec    rax
mov    r14,QWORD PTR [rsp+0x18]
nop    DWORD PTR [rax]
sub    r14,rax
jb     1ccb4 <front_screen::variants::v::front::<16>+0x1314>
mov    r9,QWORD PTR [rsp+0x40]
add    r9,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x40],r9
cmp    r9,rbx
mov    rbx,QWORD PTR [rsp+0x20]
mov    r11,r8
lea    r8,[rip+0xfffffffffffec9d3]        # 94c0 <front_screen::variants::v5w::STEPS>
ja     1bde9 <front_screen::variants::v::front::<16>+0x449>
mov    eax,r10d
shl    rax,0x8
nop    WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
mov    r9d,0x7f
cmovb  r9,rdx
lea    r10d,[r9+rax*1]
mov    WORD PTR [r15],r10w
add    r15,0x2
sub    rdx,r9
jne    1cb00 <front_screen::variants::v::front::<16>+0x1160>
nop
jmp    1c810 <front_screen::variants::v::front::<16>+0xe70>
data16 cs nop WORD PTR [rax+rax*1+0x0]
mov    rcx,QWORD PTR [rsp+0x30]
add    rax,rcx
mov    r9b,0x1
nop    DWORD PTR [rax+rax*1+0x0]
cmp    r13,rbx
je     1cb86 <front_screen::variants::v::front::<16>+0x11e6>
inc    r13
mov    r11,0xffffffffffffffc0
sub    r11,rcx
mov    rsi,QWORD PTR [rsp+0x90]
nop    WORD PTR [rax+rax*1+0x0]
mov    rcx,QWORD PTR [rsp+0xa0]
mov    rdx,QWORD PTR [rcx+r13*8]
test   rdx,rdx
jne    1cb9e <front_screen::variants::v::front::<16>+0x11fe>
add    r11,0xffffffffffffffc0
lea    rdx,[rsi+r13*1]
inc    rdx
inc    r13
nop
cmp    rdx,0x1
jne    1cb60 <front_screen::variants::v::front::<16>+0x11c0>
mov    r13,rbx
mov    rdx,QWORD PTR [rsp+0x8]
xor    esi,esi
sub    rdx,rax
cmp    rdx,0x16
jbe    1cbbe <front_screen::variants::v::front::<16>+0x121e>
jmp    1ccb4 <front_screen::variants::v::front::<16>+0x1314>
tzcnt  rcx,rdx
blsr   rsi,rdx
mov    rdx,rcx
sub    rdx,r11
xor    r9d,r9d
sub    rdx,rax
cmp    rdx,0x16
ja     1ccb4 <front_screen::variants::v::front::<16>+0x1314>
inc    rax
mov    r11,rax
shr    r11,0x3
and    al,0x7
mov    rdi,QWORD PTR [rsp+0x60]
shrx   rax,QWORD PTR [rdi+r11*1],rax
bzhi   rdx,rax,rdx
nop    WORD PTR [rax+rax*1+0x0]
cmp    rdx,0x7f
jbe    1c7e0 <front_screen::variants::v::front::<16>+0xe40>
mov    ebx,r9d
movabs rax,0x204081020408103
mulx   rax,rax,rax
mov    r11,rdx
sub    r11,rax
shr    r11,1
add    r11,rax
shr    r11,0x6
mov    rax,rdx
movabs rdi,0x7efdfbf7efdfbf7f
imul   rax,rdi
xor    edi,edi
movabs r9,0x204081020408102
cmp    rax,r9
seta   dil
lea    rax,[r11+rdi*1]
dec    rax
sub    r14,rax
jb     1ccb4 <front_screen::variants::v::front::<16>+0x1314>
mov    rdi,QWORD PTR [rsp+0x40]
add    rdi,rdx
mov    eax,0x0
mov    QWORD PTR [rsp+0x40],rdi
cmp    rdi,QWORD PTR [rsp+0x10]
ja     1bde9 <front_screen::variants::v::front::<16>+0x449>
mov    eax,r10d
shl    rax,0x8
cmp    rdx,0x7f
mov    edi,0x7f
cmovb  rdi,rdx
lea    r10d,[rdi+rax*1]
mov    WORD PTR [r15],r10w
add    r15,0x2
sub    rdx,rdi
jne    1cc60 <front_screen::variants::v::front::<16>+0x12c0>
mov    r9d,ebx
mov    rbx,QWORD PTR [rsp+0x20]
test   r9b,r9b
je     1c7f4 <front_screen::variants::v::front::<16>+0xe54>
jmp    1bf2b <front_screen::variants::v::front::<16>+0x58b>
xor    esi,esi
mov    r13,rbx
mov    rax,QWORD PTR [rsp+0x8]
mov    r8,QWORD PTR [rsp+0x60]
vmovdqa ymm1,YMMWORD PTR [rsp+0x40]
vmovdqa xmm2,XMMWORD PTR [rsp+0x30]
jmp    1bde1 <front_screen::variants::v::front::<16>+0x441>
xor    eax,eax
jmp    1bde9 <front_screen::variants::v::front::<16>+0x449>
xor    ecx,ecx
mov    BYTE PTR [rax+0x451],cl
mov    eax,0x1
jmp    1bde9 <front_screen::variants::v::front::<16>+0x449>
lea    rax,[rcx+0x18]
mov    ecx,0x8
mov    r8d,0x8
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r14
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rdi,rbx
mov    rbx,QWORD PTR [rsp+0x20]
mov    rcx,QWORD PTR [rsp]
mov    QWORD PTR [rcx+0x40],0x0
cmp    r14,QWORD PTR [rcx+0x30]
jbe    1ba38 <front_screen::variants::v::front::<16>+0x98>
lea    rax,[rcx+0x30]
mov    ecx,0x8
mov    r8d,0x8
mov    rbx,rdi
mov    rdi,rax
xor    esi,esi
mov    rdx,r14
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rdi,rbx
mov    rbx,QWORD PTR [rsp+0x20]
mov    rcx,QWORD PTR [rsp]
jmp    1ba38 <front_screen::variants::v::front::<16>+0x98>
mov    ecx,0x2
mov    r8d,0x2
mov    rdi,QWORD PTR [rsp]
xor    esi,esi
vzeroupper
call   290a0 <<alloc::raw_vec::RawVecInner<_>>::reserve::do_reserve_and_handle::<alloc::alloc::Global>>
mov    rcx,QWORD PTR [rsp]
mov    r13,QWORD PTR [rcx+0x20]
mov    r14,QWORD PTR [rcx+0x38]
nop
jmp    1bd72 <front_screen::variants::v::front::<16>+0x3d2>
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
