.intel_syntax noprefix
L0:
  mov    r9,rax
  vmovdqu ymm6,YMMWORD PTR [rdx+r14*1]
  vpcmpeqb ymm8,ymm6,YMMWORD PTR [rdx+r14*1+0x1]
  vmovdqu ymm7,YMMWORD PTR [rdx+r14*1+0x20]
  vpmovmskb r10d,ymm8
  vpcmpeqb ymm8,ymm7,YMMWORD PTR [rdx+r14*1+0x21]
  shr    r9,0x1e
  vpmovmskb eax,ymm8
  mov    r11,rax
  shl    r11,0x20
  or     r11,r10
  lea    r15,[r9+r10*4]
  mov    r12,r11
  shr    r12,1
  mov    r13,r11
  shr    r13,0x2
  and    r13,r12
  and    r13,r11
  shr    r15,1
  and    r9d,r10d
  and    r9d,r15d
  or     r9,r13
  jne L0
  vpshufb ymm6,ymm6,ymm4
  vpshufb ymm7,ymm7,ymm4
  vextracti128 xmm8,ymm6,0x1
  vextracti128 xmm9,ymm7,0x1
  vpclmulhqhqdq xmm10,xmm0,xmm5
  vmovq  xmm11,rsi
  vpclmullqlqdq xmm0,xmm0,xmm11
  vpxor  xmm0,xmm6,xmm0
  vpxor  xmm0,xmm10,xmm0
  vpclmulhqhqdq xmm6,xmm1,xmm5
  vpclmullqlqdq xmm1,xmm1,xmm11
  vpxor  xmm1,xmm8,xmm1
  vpxor  xmm1,xmm6,xmm1
  vpclmulhqhqdq xmm6,xmm2,xmm5
  vpclmullqlqdq xmm2,xmm2,xmm11
  vpxor  xmm2,xmm7,xmm2
  vpxor  xmm2,xmm6,xmm2
  vpclmulhqhqdq xmm6,xmm3,xmm5
  vpclmullqlqdq xmm3,xmm3,xmm11
  vpxor  xmm3,xmm9,xmm3
  vpxor  xmm3,xmm6,xmm3
  add    r14,0x40
  cmp    rbx,r14
  jne L0
