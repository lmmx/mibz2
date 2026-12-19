.intel_syntax noprefix
L0:
  vmovdqu ymm5,YMMWORD PTR [rsi+rcx*1+0x40]
  vmovdqu ymm6,YMMWORD PTR [rsi+rcx*1+0x60]
  vpshufb ymm5,ymm5,ymm2
  vpclmulhqhqdq ymm7,ymm1,ymm3
  vpxor  ymm5,ymm7,ymm5
  vpclmullqlqdq ymm1,ymm1,ymm4
  vpxor  ymm1,ymm5,ymm1
  vpshufb ymm5,ymm6,ymm2
  vpclmulhqhqdq ymm6,ymm0,ymm3
  vpxor  ymm5,ymm6,ymm5
  vpclmullqlqdq ymm0,ymm0,ymm4
  vpxor  ymm0,ymm5,ymm0
  add    rcx,0x40
  cmp    rax,rcx
  jne L0
