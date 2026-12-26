.intel_syntax noprefix
.text
# ---- shipped fill (control), byte for byte the loop of the shipped binary
.p2align 4
F0:
 mov rsi,r9
 movzx r10d,word ptr [rdi]
 movzx r11d,r10b
 shr r10d,8
 mov ebx,[rcx+r10*4]
 add r9,r11
 add r11d,ebx
 mov [rcx+r10*4],r11d
 shl ebx,8
 or ebx,r10d
 vmovd xmm2,ebx
 vpbroadcastd ymm2,xmm2
 vpaddd ymm2,ymm2,ymm0
F1:
 vmovdqu [rax+rsi*4],ymm2
 add rsi,8
 vpaddd ymm2,ymm2,ymm1
 cmp rsi,r9
 jb F1
F2:
 add rdi,2
 cmp rdi,rdx
 jne F0
# ---- S: one store a run into a tile indexed by row
.p2align 5
S0:
.rept 4
.endr
 movzx eax,byte ptr [rsi]
 movzx ecx,byte ptr [rsi+1]
 mov edx,[rdi+rcx*4]
 lea r9d,[rdx+rax]
 mov [rdi+rcx*4],r9d
 sub edx,ebx
 mov [r8+rbx*4],edx
 add ebx,eax
 movzx eax,byte ptr [rsi+2]
 movzx ecx,byte ptr [rsi+3]
 mov edx,[rdi+rcx*4]
 lea r9d,[rdx+rax]
 mov [rdi+rcx*4],r9d
 sub edx,ebx
 mov [r8+rbx*4],edx
 add ebx,eax
 movzx eax,byte ptr [rsi+4]
 movzx ecx,byte ptr [rsi+5]
 mov edx,[rdi+rcx*4]
 lea r9d,[rdx+rax]
 mov [rdi+rcx*4],r9d
 sub edx,ebx
 mov [r8+rbx*4],edx
 add ebx,eax
 movzx eax,byte ptr [rsi+6]
 movzx ecx,byte ptr [rsi+7]
 mov edx,[rdi+rcx*4]
 lea r9d,[rdx+rax]
 mov [rdi+rcx*4],r9d
 sub edx,ebx
 mov [r8+rbx*4],edx
 add ebx,eax
S1:
 add rsi,8
 cmp ebx,r12d
 jb S0
# between the two passes: the second half's carry (scan back for the last head), limits, the remainder
S2:
 lea r10,[r13]
 mov eax,ebx
 and eax,-16
 shr eax,1
 lea r15,[r10+rax*2]
 lea r11,[rbp]
 lea rcx,[r11+rax*2]
 vmovd xmm3,eax
 vpbroadcastd ymm3,xmm3
 vpaddd ymm8,ymm7,ymm3
S3:
 vpcmpeqd ymm4,ymm15,[r15]
 vmovmskps eax,ymm4
 sub r15,32
 cmp eax,255
 je S3
S4:
 bsr eax,eax
 vpbroadcastd ymm9,[r15+rax*4]
 lea r15,[r10+rdx*2]
.p2align 5
# one step: 8 rows of each half
SG:
 vpcmpeqd ymm4,ymm15,[r10]
 vmovmskps eax,ymm4
 vpcmpeqd ymm10,ymm15,[r15]
 vmovmskps edx,ymm10
 shl eax,5
 shl edx,5
 vmovdqa ymm4,[r14+rax]
 vmovdqa ymm10,[r14+rdx]
 vpermd ymm5,ymm4,[r10]
 vpermd ymm11,ymm10,[r15]
 vmovdqa [r10],ymm15
 vmovdqa [r15],ymm15
 vblendvps ymm5,ymm5,ymm6,ymm4
 vblendvps ymm11,ymm11,ymm9,ymm10
 vpermd ymm6,ymm14,ymm5
 vpermd ymm9,ymm14,ymm11
 vpaddd ymm5,ymm5,ymm7
 vpaddd ymm11,ymm11,ymm8
 vpaddd ymm7,ymm7,ymm12
 vpaddd ymm8,ymm8,ymm12
 vpshufb ymm5,ymm5,ymm13
 vpshufb ymm11,ymm11,ymm13
 vmovdqa [r11],ymm5
 vmovdqa [rcx],ymm11
 add r10,32
 add r15,32
 add r11,32
 add rcx,32
 cmp r10,r9
 jb SG
S5:
 vmovdqa ymm4,[r15]
 vmovdqa ymm5,[r15+32]
 vmovdqa [r15],ymm15
 vmovdqa [r15+32],ymm15
 vmovdqa [r13],ymm4
 vmovdqa [r13+32],ymm5
 vmovdqa ymm6,ymm9
 vmovdqa ymm7,ymm8
 lea rbp,[rcx]
 mov eax,ebx
 and eax,-16
 shl rax,2
 sub r8,rax
 lea r12d,[ebx+2048]
 cmp rsi,[rsp+8]
 jb S0
# ---- R: the add of each byte's base to the runs' values, in place
.p2align 5
R0:
.macro RR k
 mov eax,[rsi+4*\k]
 mov ecx,eax
 shr ecx,24
 add eax,[rdi+rcx*4]
 mov [rsi+4*\k],eax
.endm
 RR 0
 RR 1
 RR 2
 RR 3
 RR 4
 RR 5
 RR 6
 RR 7
R1:
 add rsi,32
 cmp rsi,rdx
 jb R0
# ---- G: 8 rows from the bitmap (heads of rows i+1..i+8) and the dense values
.p2align 5
.macro GG k
 movzx eax,byte ptr [r10+\k]
 popcnt ecx,eax
 shl eax,5
 vmovdqa ymm5,[r14+rax]
 vpermd ymm5,ymm5,[r9]
 lea r9,[r9+rcx*4]
 vpaddd ymm5,ymm5,ymm7
 vpaddd ymm7,ymm7,ymm12
 vpshufb ymm5,ymm5,ymm13
 vmovdqa [r11+32*\k],ymm5
.endm
G0:
 GG 0
 GG 1
 GG 2
 GG 3
G1:
 add r10,4
 add r11,128
 cmp r9,r15
 jb G0
# ---- E: what the front does with a run's byte (rcx) and width (eax). shipped, then new
.p2align 5
E0:
 mov byte ptr [r8],al
 mov byte ptr [r8+1],cl
 add r8,2
 add [rsp+rcx*4+0x100],eax
.p2align 5
E1:
 mov edx,[rsp+rcx*4+0x100]
 lea r9d,[rdx+rax]
 mov [rsp+rcx*4+0x100],r9d
 sub edx,ebx
 mov [r8],edx
 add r8,4
 mov byte ptr [r11+rbx],0xff
 add ebx,eax
# ---- B: the front's marks to bits, 32 rows
.p2align 5
B0:
 vmovdqa ymm4,[r10]
 vmovdqa [r10],ymm15
 vpmovmskb eax,ymm4
 mov [r11],eax
 add r10,32
 add r11,4
 cmp r10,r15
 jb B0
B1:
 nop
.p2align 5
# ---- W: one lane's step of the walk, shipped form
W0:
 mov eax,[rsp+0x40]
 mov ecx,[r14+rax*4]
 test ecx,ecx
 js W0
 mov [r10+rdx],cl
 shr ecx,8
 mov [rsp+0x40],ecx
 prefetcht0 [r14+rcx*4]
W1:
 inc rdx
 cmp rdx,r9
 jne W0
.p2align 5
# ---- V: one lane's step over the runs' values: phase 1 row -> run, phase 2 run -> row
V0:
 mov eax,[rsp+0x40]
 mov ecx,eax
 shr ecx,6
 shl ecx,4
 bzhi rdx,[r14+rcx],rax
 popcnt rdx,rdx
 add edx,[r14+rcx+8]
 mov [rsp+0x140],edx
 prefetcht0 [r15+rdx*4]
V1:
 mov edx,[rsp+0x140]
 mov ecx,[r15+rdx*4]
 add ecx,[rsp+0x40]
 js V1
 rorx eax,ecx,24
 mov [r10+rdi],al
 and ecx,0xffffff
 mov [rsp+0x40],ecx
 shr ecx,6
 shl ecx,4
 prefetcht0 [r14+rcx]
V2:
 inc rdi
 cmp rdi,r9
 jne V0
.p2align 5
# window of R1 (entries [rdi], widths [rsi]) to offsets [r9] and rows [r10]; ymm6 the rows so far
C0:
 vpmovzxbd ymm0,[rsi]
 vpslldq ymm1,ymm0,4
 vpaddd ymm1,ymm1,ymm0
 vpslldq ymm2,ymm1,8
 vpaddd ymm1,ymm1,ymm2
 vpermd ymm2,ymm8,ymm1
 vpand ymm2,ymm2,ymm9
 vpaddd ymm1,ymm1,ymm2
 vpaddd ymm1,ymm1,ymm6
 vpermd ymm6,ymm10,ymm1
 vpsubd ymm1,ymm1,ymm0
 vmovdqa [r10],ymm1
 vmovdqa ymm3,[rdi]
 vpshufb ymm3,ymm3,ymm13
 vpsubd ymm3,ymm3,ymm1
 vmovdqu [r9],ymm3
C1:
 add r9,256
 cmp r9,r11
 jb C0
.p2align 5
C2:
.irp k,0,1,2,3,4,5,6,7
 mov eax,[rsp+4*\k]
 mov byte ptr [r8+rax],r15b
.endr
C3:
 add r10,32
 cmp r10,r12
 jb C2
C4:
 nop
END:
 nop
.p2align 5
# ---- X: the front's hand-over in the shipped registers, new form
X0:
 mov eax,[rsp+rcx*4+0x1c0]
 mov byte ptr [r12+rbp],0xff
 sub eax,ebp
 add ebp,edx
 lea edx,[rax+rbp]
 mov [rsp+rcx*4+0x1c0],edx
 mov [rsi],eax
 add rsi,4
X1:
# with a width byte in place of the mark (dense arrays)
 mov eax,[rsp+rcx*4+0x1c0]
 mov byte ptr [r12],dl
 sub eax,ebp
 add ebp,edx
 lea edx,[rax+rbp]
 mov [rsp+rcx*4+0x1c0],edx
 mov [rsi],eax
 inc r12
 add rsi,4
X2:
# the flush of marked rows to bits, once a word of symbols
 mov eax,ebp
 cmp rax,r9
 jae X2
X3:
 nop
.p2align 5
.macro R2 k
 mov rax,[rsi+8*\k]
 movzx edx,byte ptr [rsi+8*\k+3]
 mov rcx,rax
 shr rcx,56
 add rax,[rdi+rdx*8]
 add rax,[r8+rcx*8]
 mov [rsi+8*\k],rax
.endm
Q0:
 R2 0
 R2 1
 R2 2
 R2 3
Q1:
 add rsi,32
 cmp rsi,r9
 jb Q0
Q2:
 nop
