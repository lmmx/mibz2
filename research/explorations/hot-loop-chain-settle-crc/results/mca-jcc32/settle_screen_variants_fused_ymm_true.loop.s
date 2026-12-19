.intel_syntax noprefix
L0:
  mov    rax,rcx
  sub    rax,rbx
  jb L0
  add    rdx,rbx
  vpclmulhqhqdq xmm4,xmm0,XMMWORD PTR [rip+0xfffffffffffe298d]
  mov    ecx,0x8c3828a8
  vmovq  xmm5,rcx
  vpclmullqlqdq xmm0,xmm0,xmm5
  vpxor  xmm0,xmm4,xmm0
  vpclmulhqhqdq xmm4,xmm1,XMMWORD PTR [rip+0xfffffffffffe284f]
  mov    ecx,0x75be46b7
  vmovq  xmm5,rcx
  vpclmullqlqdq xmm1,xmm1,xmm5
  vpxor  xmm1,xmm4,xmm1
  vpxor  xmm0,xmm0,xmm1
  vpclmulhqhqdq xmm4,xmm2,XMMWORD PTR [rip+0xfffffffffffe277d]
  mov    ecx,0xe8a45605
  vmovq  xmm1,rcx
  vpclmullqlqdq xmm2,xmm2,xmm1
  vpxor  xmm2,xmm4,xmm2
  vpxor  xmm2,xmm2,xmm3
  vpxor  xmm0,xmm0,xmm2
  mov    r14,rdi
  cmp    rax,0x10
  jb L0
  vmovdqa xmm2,XMMWORD PTR [rip+0xfffffffffffe2960]
  vmovdqa xmm3,XMMWORD PTR [rip+0xfffffffffffe2748]
  nop    DWORD PTR [rax+rax*1+0x0]
  vmovdqu xmm4,XMMWORD PTR [rdx]
  vpshufb xmm4,xmm4,xmm2
  vpclmulhqhqdq xmm5,xmm0,xmm3
  vpclmullqlqdq xmm0,xmm0,xmm1
  vpxor  xmm0,xmm0,xmm4
  vpxor  xmm0,xmm0,xmm5
  add    rax,0xfffffffffffffff0
  add    rdx,0x10
  cmp    rax,0xf
  ja L0
  vpshufb xmm1,xmm0,XMMWORD PTR [rip+0xfffffffffffe27fc]
  vmovd  ebx,xmm1
  bswap  ebx
  mov    edi,ebx
  mov    esi,ebx
  shr    esi,0x18
  lea    rcx,[rip+0xfffffffffffe4730]
  shr    edi,0xe
  and    edi,0x3fc
  mov    edi,DWORD PTR [rdi+rcx*1+0x3800]
  xor    edi,DWORD PTR [rcx+rsi*4+0x3c00]
  movzx  esi,bh
  xor    edi,DWORD PTR [rcx+rsi*4+0x3400]
  movzx  esi,bl
  xor    edi,DWORD PTR [rcx+rsi*4+0x3000]
  vpextrb esi,xmm0,0xb
  xor    edi,DWORD PTR [rcx+rsi*4+0x2c00]
  vpextrb esi,xmm0,0xa
  xor    edi,DWORD PTR [rcx+rsi*4+0x2800]
  vpextrb esi,xmm0,0x9
  xor    edi,DWORD PTR [rcx+rsi*4+0x2400]
  vpextrb esi,xmm0,0x8
  xor    edi,DWORD PTR [rcx+rsi*4+0x2000]
  vpextrb esi,xmm0,0x7
  xor    edi,DWORD PTR [rcx+rsi*4+0x1c00]
  vpextrb esi,xmm0,0x6
  xor    edi,DWORD PTR [rcx+rsi*4+0x1800]
  vpextrb esi,xmm0,0x5
  xor    edi,DWORD PTR [rcx+rsi*4+0x1400]
  vpextrb esi,xmm0,0x4
  xor    edi,DWORD PTR [rcx+rsi*4+0x1000]
  vpextrb esi,xmm0,0x3
  xor    edi,DWORD PTR [rcx+rsi*4+0xc00]
  vpextrb esi,xmm0,0x2
  xor    edi,DWORD PTR [rcx+rsi*4+0x800]
  vpextrb esi,xmm0,0x1
  xor    edi,DWORD PTR [rcx+rsi*4+0x400]
  vpextrb esi,xmm0,0x0
  xor    edi,DWORD PTR [rcx+rsi*4]
  mov    rsi,rdx
  mov    rdx,rax
  vzeroupper
  call   2fc60 
  mov    DWORD PTR [r14+0x8],eax
  mov    QWORD PTR [r14],0x2
  add    rsp,0x8
  pop    rbx
  pop    r12
  pop    r14
  pop    r15
  vzeroupper
  ret
  movzx  esi,BYTE PTR [rdx+rax*1]
  mov    rax,rbx
  jmp L0
  nop    DWORD PTR [rax+0x0]
  inc    rax
  cmp    r8,rax
  je L0
