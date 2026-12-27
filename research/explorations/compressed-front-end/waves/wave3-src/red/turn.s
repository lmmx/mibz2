.intel_syntax noprefix
.Ltop:
vpand  ymm2,ymm6,YMMWORD PTR [r13+0x0]
vpmaddubsw ymm2,ymm2,ymm7
vpunpcklwd ymm3,ymm2,ymm2
vmovdqa YMMWORD PTR [rsi-0x40],ymm3
vpunpckhwd ymm2,ymm2,ymm2
vmovdqa YMMWORD PTR [rsi-0x20],ymm2
shrx   rax,r8,r10
movzx ebp,BYTE PTR [r10+rax*4-0x36]
mov eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x1]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x40]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x40]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx],eax
shrx   rax,r8,r10
movzx  ebp,BYTE PTR [r10+rax*4-0x36]
mov    eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x3]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x3c]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x3c]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x4],eax
shrx   rax,r8,r10
movzx  ebp,BYTE PTR [r10+rax*4-0x36]
mov    eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x5]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x38]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x38]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x8],eax
vpbroadcastb ymm2,BYTE PTR [r13+0x7]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x34]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x34]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0xc],eax
shrx   rax,r8,r10
mov    rbp,QWORD PTR [r14]
bswap  rbp
andn   rbx,r9,QWORD PTR [rsp+0x8]
shrx   rbp,rbp,rbx
or     r8,rbp
rorx   rbx,r9,0x3
and    ebx,0x7
add    r14,rbx
and    r9,0xffffffffffffffc7
movzx ebp,BYTE PTR [r10+rax*4-0x36]
mov eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
test   ebp,ebp
je .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x9]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x20]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x20]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x10],eax
shrx   rax,r8,r10
movzx ebp,BYTE PTR [r10+rax*4-0x36]
mov eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0xb]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x1c]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x1c]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x14],eax
shrx   rax,r8,r10
movzx  ebp,BYTE PTR [r10+rax*4-0x36]
mov    eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0xd]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x18]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x18]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x18],eax
vpbroadcastb ymm2,BYTE PTR [r13+0xf]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x14]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x14]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x1c],eax
shrx   rax,r8,r10
movzx  ebp,BYTE PTR [r10+rax*4-0x36]
mov    eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x11]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x30]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x30]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x20],eax
shrx   rax,r8,r10
mov    rbp,QWORD PTR [r14]
bswap  rbp
andn   rbx,r9,QWORD PTR [rsp+0x8]
shrx   rbp,rbp,rbx
or     r8,rbp
rorx   rbx,r9,0x3
and    ebx,0x7
add    r14,rbx
and    r9,0xffffffffffffffc7
movzx ebp,BYTE PTR [r10+rax*4-0x36]
mov eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
test   ebp,ebp
je .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x13]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x2c]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x2c]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x24],eax
shrx   rax,r8,r10
movzx ebp,BYTE PTR [r10+rax*4-0x36]
mov eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x15]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x28]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x28]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x28],eax
vpbroadcastb ymm2,BYTE PTR [r13+0x17]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x24]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x24]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x2c],eax
shrx   rax,r8,r10
movzx  ebp,BYTE PTR [r10+rax*4-0x36]
mov    eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x19]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov    eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x10]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x10]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x30],eax
shrx   rax,r8,r10
movzx  ebp,BYTE PTR [r10+rax*4-0x36]
mov    eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x1b]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0xc]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0xc]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x34],eax
shrx   rax,r8,r10
mov    rbp,QWORD PTR [r14]
bswap  rbp
andn   rbx,r9,QWORD PTR [rsp+0x8]
shrx   rbp,rbp,rbx
or     r8,rbp
rorx   rbx,r9,0x3
and    ebx,0x7
add    r14,rbx
and    r9,0xffffffffffffffc7
movzx ebp,BYTE PTR [r10+rax*4-0x36]
mov eax,DWORD PTR [r10+rax*4-0x35]
shlx   r8,r8,rbp
sarx   rbx,r9,r15
mov    DWORD PTR [r11+rbx*1],eax
add    r9,rbp
jb .Lcold
test   ebp,ebp
je .Lcold
vpbroadcastb ymm2,BYTE PTR [r13+0x1d]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x8]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x8]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x38],eax
vpbroadcastb ymm2,BYTE PTR [r13+0x1f]
vpcmpeqb ymm3,ymm0,ymm2
vpcmpgtb ymm2,ymm2,ymm0
vpsubb ymm0,ymm0,ymm2
vpandn ymm0,ymm3,ymm0
vpmovmskb edx,ymm3
tzcnt  edx,edx
mov eax,DWORD PTR [rsi+rdx*4]
vmovdqu YMMWORD PTR [rdi+rax*2],ymm1
add    al,BYTE PTR [rsi-0x4]
jb .Lcold
vpbroadcastd ymm2,DWORD PTR [rsi-0x4]
vpaddw ymm1,ymm1,ymm2
mov    DWORD PTR [rsi+rdx*4],eax
mov    DWORD PTR [rcx+0x3c],eax
add    r13,0x20
add    rcx,0x40
cmp    r13,QWORD PTR [rsp+0x40]
jb .Ltop
.Lcold:
