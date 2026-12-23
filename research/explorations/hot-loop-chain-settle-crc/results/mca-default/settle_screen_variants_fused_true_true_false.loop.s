.intel_syntax noprefix
L0:
  mov    r14,r9
  vmovdqu ymm6,YMMWORD PTR [rdx+rbx*1+0x40]
  vpcmpeqb ymm8,ymm6,YMMWORD PTR [rdx+rbx*1+0x41]
  vmovdqu ymm7,YMMWORD PTR [rdx+rbx*1+0x60]
  vpmovmskb r15d,ymm8
  vpcmpeqb ymm8,ymm7,YMMWORD PTR [rdx+rbx*1+0x61]
  shr    r14,0x1e
  vpmovmskb r9d,ymm8
  mov    r12,r9
  shl    r12,0x20
  or     r12,r15
  lea    r13,[r14+r15*4]
  mov    rbp,r12
  shr    rbp,1
  mov    r8,r12
  shr    r8,0x2
  and    r8,rbp
  and    r8,r12
  shr    r13,1
  and    r14d,r15d
  and    r14d,r13d
  or     r14,r8
  jne L0
  vpshufb ymm6,ymm6,ymm4
  vpshufb ymm7,ymm7,ymm4
  vextracti128 xmm8,ymm6,0x1
  vextracti128 xmm9,ymm7,0x1
  vpclmulhqhqdq xmm10,xmm3,xmm5
  vmovq  xmm11,r11
  vpclmullqlqdq xmm3,xmm3,xmm11
  vpxor  xmm3,xmm6,xmm3
  vpxor  xmm3,xmm10,xmm3
  vpclmulhqhqdq xmm6,xmm2,xmm5
  vpclmullqlqdq xmm2,xmm2,xmm11
  vpxor  xmm2,xmm8,xmm2
  vpxor  xmm2,xmm6,xmm2
  vpclmulhqhqdq xmm6,xmm1,xmm5
  vpclmullqlqdq xmm1,xmm1,xmm11
  vpxor  xmm1,xmm7,xmm1
  vpxor  xmm1,xmm6,xmm1
  vpclmulhqhqdq xmm6,xmm0,xmm5
  vpclmullqlqdq xmm0,xmm0,xmm11
  vpxor  xmm0,xmm9,xmm0
  vpxor  xmm0,xmm6,xmm0
  add    rbx,0x40
  cmp    r10,rbx
  jne L0
