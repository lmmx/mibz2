00000000000017c0 <residue32>:
mov    rax,rdi
shr    rax,0x20
vmovd  xmm0,eax
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1e4b]
vpsrlq xmm0,xmm0,0x20
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1e4c]
vmovd  eax,xmm0
xor    eax,edi
ret

00000000000017f0 <chosen64>:
mov    rax,rdi
shr    rax,0x20
xor    esi,eax
vmovd  xmm0,esi
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1e19]
vpsrlq xmm0,xmm0,0x20
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1e2a]
vmovq  rax,xmm0
xor    rax,rdi
ret

0000000000001820 <project32>:
cmp    edi,0xfffff
ja     1080 <project32.cold>
mov    eax,edi
shr    edi,0xa
lea    rdx,[rip+0x3948]
vmovdqa xmm2,xmm0
and    eax,0x3ff
shl    rdi,0x4
vmovdqa xmm3,XMMWORD PTR [rdi+rdx*1+0xc000]
shl    rax,0x4
vmovdqa xmm1,XMMWORD PTR [rax+rdx*1+0x8000]
vpclmullqlqdq xmm0,xmm1,xmm3
vpclmulhqlqdq xmm1,xmm1,xmm3
vpclmullqhqdq xmm1,xmm1,xmm2
vpclmullqlqdq xmm0,xmm0,xmm2
vpxor  xmm0,xmm0,xmm1
vmovdqa xmm1,XMMWORD PTR [rip+0x20541]
vpclmulhqhqdq xmm2,xmm0,xmm1
vpclmullqlqdq xmm0,xmm0,xmm1
vpxor  xmm0,xmm0,xmm2
vpclmulhqhqdq xmm1,xmm0,XMMWORD PTR [rip+0x204e7]
vpxor  xmm1,xmm1,xmm0
vpsrlq xmm0,xmm1,0x20
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1d74]
vpsrlq xmm0,xmm0,0x20
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1d75]
vpxor  xmm0,xmm0,xmm1
vmovd  eax,xmm0
ret

00000000000018d0 <project64>:
cmp    edi,0xfffff
ja     10a0 <project64.cold>
mov    eax,edi
shr    edi,0xa
lea    rdx,[rip+0x3898]
vmovdqa xmm2,xmm0
and    eax,0x3ff
shl    rdi,0x4
vmovdqa xmm3,XMMWORD PTR [rdi+rdx*1+0xc000]
shl    rax,0x4
vmovdqa xmm1,XMMWORD PTR [rax+rdx*1+0x8000]
vpclmullqlqdq xmm0,xmm1,xmm3
vpclmulhqlqdq xmm1,xmm1,xmm3
vpclmullqhqdq xmm1,xmm1,xmm2
vpclmullqlqdq xmm0,xmm0,xmm2
vpxor  xmm0,xmm0,xmm1
vmovdqa xmm1,XMMWORD PTR [rip+0x20491]
vpclmulhqhqdq xmm2,xmm0,xmm1
vpclmullqlqdq xmm0,xmm0,xmm1
vpxor  xmm0,xmm0,xmm2
vpclmulhqhqdq xmm1,xmm0,XMMWORD PTR [rip+0x20437]
vpxor  xmm0,xmm1,xmm0
vmovq  rdx,xmm0
mov    rax,rdx
shr    rax,0x20
xor    esi,eax
vmovd  xmm0,esi
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1cb7]
vpsrlq xmm0,xmm0,0x20
vpclmullqlqdq xmm0,xmm0,XMMWORD PTR [rip+0x1cc8]
vmovq  rax,xmm0
xor    rax,rdx
ret

