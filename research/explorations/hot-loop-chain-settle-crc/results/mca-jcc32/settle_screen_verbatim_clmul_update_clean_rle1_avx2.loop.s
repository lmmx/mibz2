.intel_syntax noprefix
L0:
  mov    r11,r8
  vmovdqu ymm8,YMMWORD PTR [rsi+r10*1+0x40]
  vpcmpeqb ymm9,ymm8,YMMWORD PTR [rsi+r10*1+0x41]
  vmovdqu ymm7,YMMWORD PTR [rsi+r10*1+0x60]
  vpmovmskb ebx,ymm9
  vpcmpeqb ymm9,ymm7,YMMWORD PTR [rsi+r10*1+0x61]
  shr    r11,0x1e
  vpmovmskb r8d,ymm9
  mov    r14,r8
  shl    r14,0x20
  or     r14,rbx
  lea    r15,[r11+rbx*4]
  mov    r12,r14
  shr    r12,1
  mov    r13,r14
  shr    r13,0x2
  and    r13,r12
  and    r13,r14
  shr    r15,1
  and    r11d,ebx
  and    r11d,r15d
  or     r11,r13
  nop    WORD PTR [rax+rax*1+0x0]
  jne L0
  vpshufb xmm9,xmm8,xmm4
  vpclmulhqhqdq xmm10,xmm3,xmm5
  vpclmullqlqdq xmm3,xmm3,xmm6
  vpxor  xmm3,xmm9,xmm3
  vpxor  xmm3,xmm10,xmm3
  vextracti128 xmm8,ymm8,0x1
  vpshufb xmm8,xmm8,xmm4
  vpclmulhqhqdq xmm9,xmm2,xmm5
  vpclmullqlqdq xmm2,xmm2,xmm6
  vpxor  xmm2,xmm8,xmm2
  vpxor  xmm2,xmm9,xmm2
  vpshufb xmm8,xmm7,xmm4
  vpclmulhqhqdq xmm9,xmm1,xmm5
  vpclmullqlqdq xmm1,xmm1,xmm6
  vpxor  xmm1,xmm8,xmm1
  vpxor  xmm1,xmm9,xmm1
  vextracti128 xmm7,ymm7,0x1
  vpshufb xmm7,xmm7,xmm4
  vpclmulhqhqdq xmm8,xmm0,xmm5
  vpclmullqlqdq xmm0,xmm0,xmm6
  vpxor  xmm0,xmm7,xmm0
  vpxor  xmm0,xmm8,xmm0
  add    r10,0x40
  nop    WORD PTR [rax+rax*1+0x0]
  cmp    r9,r10
  jne L0
