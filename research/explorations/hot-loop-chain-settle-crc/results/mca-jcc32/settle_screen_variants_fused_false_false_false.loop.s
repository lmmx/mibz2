.intel_syntax noprefix
L0:
  mov    rbx,r9
  vmovdqu ymm8,YMMWORD PTR [rdx+r11*1+0x40]
  vpcmpeqb ymm9,ymm8,YMMWORD PTR [rdx+r11*1+0x41]
  vmovdqu ymm7,YMMWORD PTR [rdx+r11*1+0x60]
  vpmovmskb r14d,ymm9
  vpcmpeqb ymm9,ymm7,YMMWORD PTR [rdx+r11*1+0x61]
  shr    rbx,0x1e
  vpmovmskb r9d,ymm9
  mov    r15,r9
  shl    r15,0x20
  or     r15,r14
  lea    r12,[rbx+r14*4]
  mov    r13,r15
  shr    r13,1
  mov    rbp,r15
  shr    rbp,0x2
  and    rbp,r13
  and    rbp,r15
  shr    r12,1
  and    ebx,r14d
  and    ebx,r12d
  or     rbx,rbp
  jne L0
  vpshufb xmm9,xmm8,xmm3
  vextracti128 xmm8,ymm8,0x1
  vpshufb xmm8,xmm8,xmm3
  vpshufb xmm10,xmm7,xmm3
  vextracti128 xmm7,ymm7,0x1
  vpshufb xmm7,xmm7,xmm3
  vpclmulhqhqdq xmm11,xmm4,xmm5
  vpclmullqlqdq xmm4,xmm4,xmm6
  vpxor  xmm4,xmm9,xmm4
  vpxor  xmm4,xmm11,xmm4
  vpclmulhqhqdq xmm9,xmm2,xmm5
  vpclmullqlqdq xmm2,xmm2,xmm6
  vpxor  xmm2,xmm8,xmm2
  vpxor  xmm2,xmm9,xmm2
  vpclmulhqhqdq xmm8,xmm1,xmm5
  vpclmullqlqdq xmm1,xmm1,xmm6
  vpxor  xmm1,xmm10,xmm1
  vpxor  xmm1,xmm8,xmm1
  vpclmulhqhqdq xmm8,xmm0,xmm5
  vpclmullqlqdq xmm0,xmm0,xmm6
  vpxor  xmm0,xmm7,xmm0
  vpxor  xmm0,xmm8,xmm0
  add    r11,0x40
  cmp    r10,r11
  jne L0
