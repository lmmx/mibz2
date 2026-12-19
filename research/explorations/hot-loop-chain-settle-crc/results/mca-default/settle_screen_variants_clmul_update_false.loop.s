.intel_syntax noprefix
L0:
  movdqu xmm8,XMMWORD PTR [rsi+rcx*1+0x40]
  movdqu xmm9,XMMWORD PTR [rsi+rcx*1+0x50]
  movdqu xmm10,XMMWORD PTR [rsi+rcx*1+0x60]
  movdqu xmm7,XMMWORD PTR [rsi+rcx*1+0x70]
  pshufb xmm8,xmm2
  movdqa xmm11,xmm4
  pclmulhqhqdq xmm11,xmm5
  pclmullqlqdq xmm4,xmm6
  pxor   xmm4,xmm8
  pxor   xmm4,xmm11
  pshufb xmm9,xmm2
  movdqa xmm8,xmm3
  pclmulhqhqdq xmm8,xmm5
  pclmullqlqdq xmm3,xmm6
  pxor   xmm3,xmm9
  pxor   xmm3,xmm8
  pshufb xmm10,xmm2
  movdqa xmm8,xmm1
  pclmulhqhqdq xmm8,xmm5
  pclmullqlqdq xmm1,xmm6
  pxor   xmm1,xmm10
  pxor   xmm1,xmm8
  pshufb xmm7,xmm2
  movdqa xmm8,xmm0
  pclmulhqhqdq xmm8,xmm5
  pclmullqlqdq xmm0,xmm6
  pxor   xmm0,xmm7
  pxor   xmm0,xmm8
  add    rcx,0x40
  cmp    rax,rcx
  jne L0
