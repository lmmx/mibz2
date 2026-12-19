.intel_syntax noprefix
L0:
  mov    rsi,rax
  vmovdqu ymm8,YMMWORD PTR [rdx+r14*1]
  vpcmpeqb ymm9,ymm8,YMMWORD PTR [rdx+r14*1+0x1]
  vmovdqu ymm7,YMMWORD PTR [rdx+r14*1+0x20]
  vpmovmskb r9d,ymm9
  vpcmpeqb ymm9,ymm7,YMMWORD PTR [rdx+r14*1+0x21]
  shr    rsi,0x1e
  vpmovmskb eax,ymm9
  mov    r10,rax
  shl    r10,0x20
  or     r10,r9
  lea    r11,[rsi+r9*4]
  mov    r15,r10
  shr    r15,1
  mov    r12,r10
  shr    r12,0x2
  and    r12,r15
  and    r12,r10
  shr    r11,1
  and    esi,r9d
  and    esi,r11d
  or     rsi,r12
  jne L0
  vpshufb xmm9,xmm8,xmm4
  vextracti128 xmm8,ymm8,0x1
  vpshufb xmm8,xmm8,xmm4
  vpshufb xmm10,xmm7,xmm4
  vextracti128 xmm7,ymm7,0x1
  vpshufb xmm7,xmm7,xmm4
  vpclmulhqhqdq xmm11,xmm0,xmm5
  vpclmullqlqdq xmm0,xmm0,xmm6
  vpxor  xmm0,xmm9,xmm0
  vpxor  xmm0,xmm11,xmm0
  vpclmulhqhqdq xmm9,xmm1,xmm5
  vpclmullqlqdq xmm1,xmm1,xmm6
  vpxor  xmm1,xmm8,xmm1
  vpxor  xmm1,xmm9,xmm1
  vpclmulhqhqdq xmm8,xmm2,xmm5
  vpclmullqlqdq xmm2,xmm2,xmm6
  vpxor  xmm2,xmm10,xmm2
  vpxor  xmm2,xmm8,xmm2
  vpclmulhqhqdq xmm8,xmm3,xmm5
  vpclmullqlqdq xmm3,xmm3,xmm6
  vpxor  xmm3,xmm7,xmm3
  vpxor  xmm3,xmm8,xmm3
  add    r14,0x40
  cmp    rbx,r14
  jne L0
