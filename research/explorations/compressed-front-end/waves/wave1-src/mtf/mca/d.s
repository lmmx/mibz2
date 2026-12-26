.intel_syntax noprefix
# 16 literals: widths to u32, and rows before each as u16
vpmovzxbd ymm0,[rsi]
vmovdqu [rdi],ymm0
vpmovzxbd ymm0,[rsi+8]
vmovdqu [rdi+32],ymm0
vpmovzxbw ymm1,[rsi]
vpslldq ymm2,ymm1,2
vpaddw ymm1,ymm1,ymm2
vpslldq ymm2,ymm1,4
vpaddw ymm1,ymm1,ymm2
vpslldq ymm2,ymm1,8
vpaddw ymm1,ymm1,ymm2
vpshufb ymm2,ymm1,ymm15
vperm2i128 ymm2,ymm2,ymm2,8
vpaddw ymm1,ymm1,ymm2
vpaddw ymm1,ymm1,ymm3
vmovdqu [rdx+2],ymm1
vpshufb ymm3,ymm1,ymm15
vpermq ymm3,ymm3,0xff
add rsi,16
add rdi,64
add rdx,32
cmp rsi,r15
jb .L1
.L1:
