.intel_syntax noprefix
.text
X_NOP:
    nop
BBX:
    mov rax,[rsp+0x60]
    mov [rsp+0x60],rax
.p2align 5
S1:
    vpminub ymm0,ymm15,[rsi]
    vpminub ymm1,ymm15,[rsi+1]
    vpsllw ymm1,ymm1,2
    vpaddb ymm1,ymm1,ymm0
    vmovdqa [rdi],ymm1
    vpcmpeqb ymm0,ymm0,ymm15
    vpmovmskb eax,ymm0
    mov [r10],eax
    add rsi,32
    add rdi,32
    add r10,4
    cmp rdi,rdx
    jb S1
.p2align 5
S2:
    vmovdqu ymm0,[rdi+1]
    vmovdqu ymm1,[rdi+3]
    vmovdqu ymm2,[rdi+5]
    vpshufb ymm3,ymm10,ymm0
    vpshufb ymm4,ymm11,ymm0
    vpshufb ymm5,ymm12,ymm1
    vpshufb ymm6,ymm11,ymm1
    vpshufb ymm7,ymm13,ymm2
    vpand ymm7,ymm7,ymm6
    vpaddb ymm5,ymm5,ymm7
    vpand ymm5,ymm5,ymm4
    vpaddb ymm3,ymm3,ymm5
    vmovdqa [rdi+1088],ymm3
    vpcmpgtb ymm4,ymm3,ymm14
    vpmovmskb eax,ymm4
    test eax,eax
    jne S2X
S2B:
    movzx ecx,byte ptr [r10+0]
    vmovq xmm0,qword ptr [rsi+0]
    vmovq xmm1,qword ptr [rdi+1088]
    vmovq xmm2,qword ptr [r8+rcx*8]
    vpshufb xmm0,xmm0,xmm2
    vpshufb xmm1,xmm1,xmm2
    vmovq qword ptr [r9],xmm0
    vmovq qword ptr [r9+3136],xmm1
    add r9,[r11+rcx*8]
    movzx ecx,byte ptr [r10+1]
    vmovq xmm0,qword ptr [rsi+8]
    vmovq xmm1,qword ptr [rdi+1096]
    vmovq xmm2,qword ptr [r8+rcx*8]
    vpshufb xmm0,xmm0,xmm2
    vpshufb xmm1,xmm1,xmm2
    vmovq qword ptr [r9],xmm0
    vmovq qword ptr [r9+3136],xmm1
    add r9,[r11+rcx*8]
    movzx ecx,byte ptr [r10+2]
    vmovq xmm0,qword ptr [rsi+16]
    vmovq xmm1,qword ptr [rdi+1104]
    vmovq xmm2,qword ptr [r8+rcx*8]
    vpshufb xmm0,xmm0,xmm2
    vpshufb xmm1,xmm1,xmm2
    vmovq qword ptr [r9],xmm0
    vmovq qword ptr [r9+3136],xmm1
    add r9,[r11+rcx*8]
    movzx ecx,byte ptr [r10+3]
    vmovq xmm0,qword ptr [rsi+24]
    vmovq xmm1,qword ptr [rdi+1112]
    vmovq xmm2,qword ptr [r8+rcx*8]
    vpshufb xmm0,xmm0,xmm2
    vpshufb xmm1,xmm1,xmm2
    vmovq qword ptr [r9],xmm0
    vmovq qword ptr [r9+3136],xmm1
    add r9,[r11+rcx*8]
    add rsi,32
    add rdi,32
    add r10,4
    cmp rdi,rdx
    jb S2
S2X:
    tzcnt ecx,eax
    add rcx,rdi
    mov rax,[rsp+0x20]
    vmovdqu ymm0,[rsi]
    vpcmpeqb ymm1,ymm0,ymm9
    vpmovmskb eax,ymm1
    vpcmpeqb ymm2,ymm0,ymm15
    vpmovmskb ebx,ymm2
    or ebx,eax
    not ebx
    tzcnt ebx,ebx
    bzhi eax,eax,ebx
    add eax,ebx
    mov ebx,[r10]
    mov r12d,ebx
    popcnt r12d,r12d
    add r12,r9
    mov r13,[rsp+0x28]
    mov [r13],r12
    mov [r13+8],eax
    add r13,12
    mov [rsp+0x28],r13
    cmp ebx,22
    ja X_NOP
S2Y:
    jmp S2B
.p2align 5
S3:
    vmovdqu ymm0,[rdi+1]
    vmovdqu ymm1,[rdi+3]
    vmovdqu ymm2,[rdi+5]
    vpshufb ymm3,ymm10,ymm0
    vpshufb ymm4,ymm11,ymm0
    vpshufb ymm5,ymm12,ymm1
    vpshufb ymm6,ymm11,ymm1
    vpshufb ymm7,ymm13,ymm2
    vpand ymm7,ymm7,ymm6
    vpaddb ymm5,ymm5,ymm7
    vpand ymm5,ymm5,ymm4
    vpaddb ymm3,ymm3,ymm5
    vmovdqa [rdi+1088],ymm3
    vpcmpgtb ymm4,ymm3,ymm14
    vpmovmskb eax,ymm4
    test eax,eax
    jne S3X
S3B:
    movzx ecx,byte ptr [r10+0]
    movzx eax,byte ptr [r10+1]
    vmovq xmm2,qword ptr [r8+rcx*8]
    vmovhps xmm2,xmm2,qword ptr [r12+rax*8]
    vmovdqu xmm0,[rsi+0]
    vmovdqa xmm1,[rdi+1088]
    vpshufb xmm0,xmm0,xmm2
    vpshufb xmm1,xmm1,xmm2
    vmovq qword ptr [r9],xmm0
    vmovq qword ptr [r9+3136],xmm1
    add r9,[r11+rcx*8]
    vmovhps qword ptr [r9],xmm0
    vmovhps qword ptr [r9+3136],xmm1
    add r9,[r11+rax*8]
    movzx ecx,byte ptr [r10+2]
    movzx eax,byte ptr [r10+3]
    vmovq xmm2,qword ptr [r8+rcx*8]
    vmovhps xmm2,xmm2,qword ptr [r12+rax*8]
    vmovdqu xmm0,[rsi+16]
    vmovdqa xmm1,[rdi+1104]
    vpshufb xmm0,xmm0,xmm2
    vpshufb xmm1,xmm1,xmm2
    vmovq qword ptr [r9],xmm0
    vmovq qword ptr [r9+3136],xmm1
    add r9,[r11+rcx*8]
    vmovhps qword ptr [r9],xmm0
    vmovhps qword ptr [r9+3136],xmm1
    add r9,[r11+rax*8]
    add rsi,32
    add rdi,32
    add r10,4
    cmp rdi,rdx
    jb S3
S3X:
    tzcnt ecx,eax
    add rcx,rdi
    mov rax,[rsp+0x20]
    vmovdqu ymm0,[rsi]
    vpcmpeqb ymm1,ymm0,ymm9
    vpmovmskb eax,ymm1
    vpcmpeqb ymm2,ymm0,ymm15
    vpmovmskb ebx,ymm2
    or ebx,eax
    not ebx
    tzcnt ebx,ebx
    bzhi eax,eax,ebx
    add eax,ebx
    mov ebx,[r10]
    mov r12d,ebx
    popcnt r12d,r12d
    add r12,r9
    mov r13,[rsp+0x28]
    mov [r13],r12
    mov [r13+8],eax
    add r13,12
    mov [rsp+0x28],r13
    cmp ebx,22
    ja X_NOP
S3Y:
    jmp S3B
.p2align 5
SC:
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
.p2align 5
MV:
    vmovdqu ymm0,[rsi]
    vmovdqu ymm1,[rsi+3136]
    vmovdqu [rdi],ymm0
    vmovdqu [rdi+3136],ymm1
    add rsi,32
    add rdi,32
    cmp rsi,rdx
    jb MV
.p2align 5
P255:
    mov eax,[r8]
    add r8,4
    sub eax,[rsp+0x40]
    mov ecx,eax
    shr ecx,5
    mov edx,[rsp+rcx*4+0x4000]
    bzhi edx,edx,eax
    popcnt edx,edx
    movzx ecx,word ptr [rsp+rcx*2+0x4000]
    add edx,ecx
    mov byte ptr [rsp+rdx+0x1800],0
    cmp r8,r9
    jb P255
.p2align 5
TI:
    vmovdqu xmm0,[rsi+0]
    vinserti128 ymm0,ymm0,[rsi+0],1
    vmovdqu xmm1,[rsi+64]
    vinserti128 ymm1,ymm1,[rsi+64],1
    vmovdqu xmm2,[rsi+128]
    vinserti128 ymm2,ymm2,[rsi+128],1
    vmovdqu xmm3,[rsi+192]
    vinserti128 ymm3,ymm3,[rsi+192],1
    vmovdqu xmm4,[rsi+256]
    vinserti128 ymm4,ymm4,[rsi+256],1
    vmovdqu xmm5,[rsi+320]
    vinserti128 ymm5,ymm5,[rsi+320],1
    vmovdqu xmm6,[rsi+384]
    vinserti128 ymm6,ymm6,[rsi+384],1
    vmovdqu xmm7,[rsi+448]
    vinserti128 ymm7,ymm7,[rsi+448],1
    vpunpcklbw ymm8,ymm0,ymm4
    vpunpckhbw ymm0,ymm0,ymm4
    vpunpcklbw ymm9,ymm1,ymm5
    vpunpckhbw ymm1,ymm1,ymm5
    vpunpcklbw ymm10,ymm2,ymm6
    vpunpckhbw ymm2,ymm2,ymm6
    vpunpcklbw ymm11,ymm3,ymm7
    vpunpckhbw ymm3,ymm3,ymm7
    vpunpcklbw ymm12,ymm8,ymm10
    vpunpckhbw ymm8,ymm8,ymm10
    vpunpcklbw ymm13,ymm0,ymm2
    vpunpckhbw ymm0,ymm0,ymm2
    vpunpcklbw ymm14,ymm9,ymm11
    vpunpckhbw ymm9,ymm9,ymm11
    vpunpcklbw ymm15,ymm1,ymm3
    vpunpckhbw ymm1,ymm1,ymm3
    vpunpcklbw ymm4,ymm12,ymm14
    vpunpckhbw ymm12,ymm12,ymm14
    vpunpcklbw ymm5,ymm8,ymm9
    vpunpckhbw ymm8,ymm8,ymm9
    vpunpcklbw ymm6,ymm13,ymm15
    vpunpckhbw ymm13,ymm13,ymm15
    vpunpcklbw ymm7,ymm0,ymm1
    vpunpckhbw ymm0,ymm0,ymm1
    vmovdqa [rsp+17280],ymm4
    vmovdqa [rsp+17312],ymm12
    vmovdqa [rsp+17344],ymm5
    vmovdqa [rsp+17376],ymm8
    vmovdqa [rsp+17408],ymm6
    vmovdqa [rsp+17440],ymm13
    vmovdqa [rsp+17472],ymm7
    vmovdqa [rsp+17504],ymm0
    vmovdqu xmm0,[rsi+0]
    vinserti128 ymm0,ymm0,[rsi+0],1
    vmovdqu xmm1,[rsi+64]
    vinserti128 ymm1,ymm1,[rsi+64],1
    vmovdqu xmm2,[rsi+128]
    vinserti128 ymm2,ymm2,[rsi+128],1
    vmovdqu xmm3,[rsi+192]
    vinserti128 ymm3,ymm3,[rsi+192],1
    vmovdqu xmm4,[rsi+256]
    vinserti128 ymm4,ymm4,[rsi+256],1
    vmovdqu xmm5,[rsi+320]
    vinserti128 ymm5,ymm5,[rsi+320],1
    vmovdqu xmm6,[rsi+384]
    vinserti128 ymm6,ymm6,[rsi+384],1
    vmovdqu xmm7,[rsi+448]
    vinserti128 ymm7,ymm7,[rsi+448],1
    vpunpcklbw ymm8,ymm0,ymm4
    vpunpckhbw ymm0,ymm0,ymm4
    vpunpcklbw ymm9,ymm1,ymm5
    vpunpckhbw ymm1,ymm1,ymm5
    vpunpcklbw ymm10,ymm2,ymm6
    vpunpckhbw ymm2,ymm2,ymm6
    vpunpcklbw ymm11,ymm3,ymm7
    vpunpckhbw ymm3,ymm3,ymm7
    vpunpcklbw ymm12,ymm8,ymm10
    vpunpckhbw ymm8,ymm8,ymm10
    vpunpcklbw ymm13,ymm0,ymm2
    vpunpckhbw ymm0,ymm0,ymm2
    vpunpcklbw ymm14,ymm9,ymm11
    vpunpckhbw ymm9,ymm9,ymm11
    vpunpcklbw ymm15,ymm1,ymm3
    vpunpckhbw ymm1,ymm1,ymm3
    vpunpcklbw ymm4,ymm12,ymm14
    vpunpckhbw ymm12,ymm12,ymm14
    vpunpcklbw ymm5,ymm8,ymm9
    vpunpckhbw ymm8,ymm8,ymm9
    vpunpcklbw ymm6,ymm13,ymm15
    vpunpckhbw ymm13,ymm13,ymm15
    vpunpcklbw ymm7,ymm0,ymm1
    vpunpckhbw ymm0,ymm0,ymm1
    vpunpcklbw ymm10,ymm4,[rsp+17280]
    vpunpckhbw ymm4,ymm4,[rsp+17280]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm4,ymm4,[rsp+0x80]
    vmovdqa [rdi+0],ymm10
    vmovdqa [rdi+32],ymm4
    vpunpcklbw ymm10,ymm12,[rsp+17312]
    vpunpckhbw ymm12,ymm12,[rsp+17312]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm12,ymm12,[rsp+0x80]
    vmovdqa [rdi+64],ymm10
    vmovdqa [rdi+96],ymm12
    vpunpcklbw ymm10,ymm5,[rsp+17344]
    vpunpckhbw ymm5,ymm5,[rsp+17344]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm5,ymm5,[rsp+0x80]
    vmovdqa [rdi+128],ymm10
    vmovdqa [rdi+160],ymm5
    vpunpcklbw ymm10,ymm8,[rsp+17376]
    vpunpckhbw ymm8,ymm8,[rsp+17376]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm8,ymm8,[rsp+0x80]
    vmovdqa [rdi+192],ymm10
    vmovdqa [rdi+224],ymm8
    vpunpcklbw ymm10,ymm6,[rsp+17408]
    vpunpckhbw ymm6,ymm6,[rsp+17408]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm6,ymm6,[rsp+0x80]
    vmovdqa [rdi+256],ymm10
    vmovdqa [rdi+288],ymm6
    vpunpcklbw ymm10,ymm13,[rsp+17440]
    vpunpckhbw ymm13,ymm13,[rsp+17440]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm13,ymm13,[rsp+0x80]
    vmovdqa [rdi+320],ymm10
    vmovdqa [rdi+352],ymm13
    vpunpcklbw ymm10,ymm7,[rsp+17472]
    vpunpckhbw ymm7,ymm7,[rsp+17472]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm7,ymm7,[rsp+0x80]
    vmovdqa [rdi+384],ymm10
    vmovdqa [rdi+416],ymm7
    vpunpcklbw ymm10,ymm0,[rsp+17504]
    vpunpckhbw ymm0,ymm0,[rsp+17504]
    vpaddb ymm10,ymm10,[rsp+0x80]
    vpaddb ymm0,ymm0,[rsp+0x80]
    vmovdqa [rdi+448],ymm10
    vmovdqa [rdi+480],ymm0
    add rsi,16
    add rdi,512
    cmp rdi,rdx
    jb TI
.p2align 5
TO:
    vpsubb ymm0,ymm15,[rsi+256]
    vpsubb ymm1,ymm15,[rsi+288]
    vpsubb ymm2,ymm15,[rsi+320]
    vpsubb ymm3,ymm15,[rsi+352]
    vpsubb ymm4,ymm15,[rsi+384]
    vpsubb ymm5,ymm15,[rsi+416]
    vpsubb ymm6,ymm15,[rsi+448]
    vpsubb ymm7,ymm15,[rsi+480]
    vpunpcklbw ymm8,ymm0,ymm4
    vpunpckhbw ymm0,ymm0,ymm4
    vpunpcklbw ymm9,ymm1,ymm5
    vpunpckhbw ymm1,ymm1,ymm5
    vpunpcklbw ymm10,ymm2,ymm6
    vpunpckhbw ymm2,ymm2,ymm6
    vpunpcklbw ymm11,ymm3,ymm7
    vpunpckhbw ymm3,ymm3,ymm7
    vpunpcklbw ymm12,ymm8,ymm10
    vpunpckhbw ymm8,ymm8,ymm10
    vpunpcklbw ymm13,ymm0,ymm2
    vpunpckhbw ymm0,ymm0,ymm2
    vpunpcklbw ymm14,ymm9,ymm11
    vpunpckhbw ymm9,ymm9,ymm11
    vpunpcklbw ymm4,ymm1,ymm3
    vpunpckhbw ymm1,ymm1,ymm3
    vpunpcklbw ymm5,ymm12,ymm14
    vpunpckhbw ymm12,ymm12,ymm14
    vpunpcklbw ymm6,ymm8,ymm9
    vpunpckhbw ymm8,ymm8,ymm9
    vpunpcklbw ymm7,ymm13,ymm4
    vpunpckhbw ymm13,ymm13,ymm4
    vpunpcklbw ymm10,ymm0,ymm1
    vpunpckhbw ymm0,ymm0,ymm1
    vmovdqa [rsp+17280],ymm5
    vmovdqa [rsp+17312],ymm12
    vmovdqa [rsp+17344],ymm6
    vmovdqa [rsp+17376],ymm8
    vmovdqa [rsp+17408],ymm7
    vmovdqa [rsp+17440],ymm13
    vmovdqa [rsp+17472],ymm10
    vmovdqa [rsp+17504],ymm0
    vpsubb ymm0,ymm15,[rsi+0]
    vpsubb ymm1,ymm15,[rsi+32]
    vpsubb ymm2,ymm15,[rsi+64]
    vpsubb ymm3,ymm15,[rsi+96]
    vpsubb ymm4,ymm15,[rsi+128]
    vpsubb ymm5,ymm15,[rsi+160]
    vpsubb ymm6,ymm15,[rsi+192]
    vpsubb ymm7,ymm15,[rsi+224]
    vpunpcklbw ymm8,ymm0,ymm4
    vpunpckhbw ymm0,ymm0,ymm4
    vpunpcklbw ymm9,ymm1,ymm5
    vpunpckhbw ymm1,ymm1,ymm5
    vpunpcklbw ymm10,ymm2,ymm6
    vpunpckhbw ymm2,ymm2,ymm6
    vpunpcklbw ymm11,ymm3,ymm7
    vpunpckhbw ymm3,ymm3,ymm7
    vpunpcklbw ymm12,ymm8,ymm10
    vpunpckhbw ymm8,ymm8,ymm10
    vpunpcklbw ymm13,ymm0,ymm2
    vpunpckhbw ymm0,ymm0,ymm2
    vpunpcklbw ymm14,ymm9,ymm11
    vpunpckhbw ymm9,ymm9,ymm11
    vpunpcklbw ymm4,ymm1,ymm3
    vpunpckhbw ymm1,ymm1,ymm3
    vpunpcklbw ymm5,ymm12,ymm14
    vpunpckhbw ymm12,ymm12,ymm14
    vpunpcklbw ymm6,ymm8,ymm9
    vpunpckhbw ymm8,ymm8,ymm9
    vpunpcklbw ymm7,ymm13,ymm4
    vpunpckhbw ymm13,ymm13,ymm4
    vpunpcklbw ymm10,ymm0,ymm1
    vpunpckhbw ymm0,ymm0,ymm1
    vpunpcklbw ymm2,ymm5,[rsp+17280]
    vpunpckhbw ymm5,ymm5,[rsp+17280]
    vmovdqu [rdi+0],xmm2
    vextracti128 [r8+0],ymm2,1
    vmovdqu [rdi+64],xmm5
    vextracti128 [r8+64],ymm5,1
    vpunpcklbw ymm2,ymm12,[rsp+17312]
    vpunpckhbw ymm12,ymm12,[rsp+17312]
    vmovdqu [rdi+128],xmm2
    vextracti128 [r8+128],ymm2,1
    vmovdqu [rdi+192],xmm12
    vextracti128 [r8+192],ymm12,1
    vpunpcklbw ymm2,ymm6,[rsp+17344]
    vpunpckhbw ymm6,ymm6,[rsp+17344]
    vmovdqu [rdi+256],xmm2
    vextracti128 [r8+256],ymm2,1
    vmovdqu [rdi+320],xmm6
    vextracti128 [r8+320],ymm6,1
    vpunpcklbw ymm2,ymm8,[rsp+17376]
    vpunpckhbw ymm8,ymm8,[rsp+17376]
    vmovdqu [rdi+384],xmm2
    vextracti128 [r8+384],ymm2,1
    vmovdqu [rdi+448],xmm8
    vextracti128 [r8+448],ymm8,1
    vpunpcklbw ymm2,ymm7,[rsp+17408]
    vpunpckhbw ymm7,ymm7,[rsp+17408]
    vmovdqu [rdi+512],xmm2
    vextracti128 [r8+512],ymm2,1
    vmovdqu [rdi+576],xmm7
    vextracti128 [r8+576],ymm7,1
    vpunpcklbw ymm2,ymm13,[rsp+17440]
    vpunpckhbw ymm13,ymm13,[rsp+17440]
    vmovdqu [rdi+640],xmm2
    vextracti128 [r8+640],ymm2,1
    vmovdqu [rdi+704],xmm13
    vextracti128 [r8+704],ymm13,1
    vpunpcklbw ymm2,ymm10,[rsp+17472]
    vpunpckhbw ymm10,ymm10,[rsp+17472]
    vmovdqu [rdi+768],xmm2
    vextracti128 [r8+768],ymm2,1
    vmovdqu [rdi+832],xmm10
    vextracti128 [r8+832],ymm10,1
    vpunpcklbw ymm2,ymm0,[rsp+17504]
    vpunpckhbw ymm0,ymm0,[rsp+17504]
    vmovdqu [rdi+896],xmm2
    vextracti128 [r8+896],ymm2,1
    vmovdqu [rdi+960],xmm0
    vextracti128 [r8+960],ymm0,1
    add rdi,16
    add r8,16
    add rsi,512
    cmp rsi,rdx
    jb TO
.p2align 5
T1L:
    vpaddb ymm0,ymm12,[rsi+0]
    vpaddb ymm1,ymm12,[rsi+32]
    vpaddb ymm2,ymm12,[rsi+64]
    vpaddb ymm3,ymm12,[rsi+96]
    vpaddb ymm4,ymm12,[rsi+128]
    vpaddb ymm5,ymm12,[rsi+160]
    vpaddb ymm6,ymm12,[rsi+192]
    vpaddb ymm7,ymm12,[rsi+224]
.p2align 5
T2L:
    vpcmpgtb ymm14,ymm12,[rsi+0]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17024],ymm14
    vpaddb ymm0,ymm14,[rsi+0]
    vpaddb ymm0,ymm0,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+32]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17056],ymm14
    vpaddb ymm1,ymm14,[rsi+32]
    vpaddb ymm1,ymm1,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+64]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17088],ymm14
    vpaddb ymm2,ymm14,[rsi+64]
    vpaddb ymm2,ymm2,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+96]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17120],ymm14
    vpaddb ymm3,ymm14,[rsi+96]
    vpaddb ymm3,ymm3,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+128]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17152],ymm14
    vpaddb ymm4,ymm14,[rsi+128]
    vpaddb ymm4,ymm4,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+160]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17184],ymm14
    vpaddb ymm5,ymm14,[rsi+160]
    vpaddb ymm5,ymm5,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+192]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17216],ymm14
    vpaddb ymm6,ymm14,[rsi+192]
    vpaddb ymm6,ymm6,ymm11
    vpcmpgtb ymm14,ymm12,[rsi+224]
    vpand ymm14,ymm14,ymm13
    vmovdqa [rsp+17248],ymm14
    vpaddb ymm7,ymm14,[rsi+224]
    vpaddb ymm7,ymm7,ymm11
    vmovdqa ymm8,[rsp+17024]
    vmovdqa ymm9,[rsp+17056]
    vmovdqa ymm10,[rsp+17088]
    vmovdqa ymm11,[rsp+17120]
    vmovdqa ymm12,[rsp+17152]
    vmovdqa ymm13,[rsp+17184]
T1T:
    vmovdqa ymm15,[rsi+192]
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+160]
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+128]
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+96]
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+64]
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+32]
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+0]
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    test rcx,rcx
    je T1S
.p2align 5
T1R:
    vmovdqa ymm15,[rdx+224]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+192]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+160]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+128]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+96]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+64]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+32]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+0]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    sub rdx,256
    cmp rdx,rbx
    jae T1R
T1S:
    vmovdqa [rdi+0],ymm0
    vmovdqa [rdi+32],ymm1
    vmovdqa [rdi+64],ymm2
    vmovdqa [rdi+96],ymm3
    vmovdqa [rdi+128],ymm4
    vmovdqa [rdi+160],ymm5
    vmovdqa [rdi+192],ymm6
    vmovdqa [rdi+224],ymm7
    add rsi,256
    add rdi,256
    lea rdx,[rsi-256]
    add rcx,1
    cmp rdi,r8
    jb T1L
T2T:
    vmovdqa ymm15,[rsi+192]
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+160]
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+128]
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+96]
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+64]
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+32]
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rsi+0]
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    test rcx,rcx
    je T2S
.p2align 5
T2R:
    vmovdqa ymm15,[rdx+224]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+192]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+160]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+128]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+96]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+64]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+32]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    vmovdqa ymm15,[rdx+0]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    sub rdx,256
    cmp rdx,rbx
    jae T2R
T2S:
    vmovdqa [rdi+0],ymm0
    vmovdqa [rdi+32],ymm1
    vmovdqa [rdi+64],ymm2
    vmovdqa [rdi+96],ymm3
    vmovdqa [rdi+128],ymm4
    vmovdqa [rdi+160],ymm5
    vmovdqa [rdi+192],ymm6
    vmovdqa [rdi+224],ymm7
    add rsi,256
    add rdi,256
    lea rdx,[rsi-256]
    add rcx,1
    cmp rdi,r8
    jb T2L
.p2align 5
WD:
    vpaddb xmm2,xmm15,[rsi+0]
    vpmovzxbw ymm2,xmm2
    vpmovzxbw ymm1,[rdi+0]
    vpcmpgtw ymm2,ymm14,ymm2
    vpand ymm2,ymm2,ymm14
    vpaddw ymm1,ymm1,ymm2
    vmovdqa [rdx+0],ymm1
    vpaddb xmm2,xmm15,[rsi+16]
    vpmovzxbw ymm2,xmm2
    vpmovzxbw ymm1,[rdi+16]
    vpcmpgtw ymm2,ymm14,ymm2
    vpand ymm2,ymm2,ymm14
    vpaddw ymm1,ymm1,ymm2
    vmovdqa [rdx+32],ymm1
    vpaddb xmm2,xmm15,[rsi+32]
    vpmovzxbw ymm2,xmm2
    vpmovzxbw ymm1,[rdi+32]
    vpcmpgtw ymm2,ymm14,ymm2
    vpand ymm2,ymm2,ymm14
    vpaddw ymm1,ymm1,ymm2
    vmovdqa [rdx+64],ymm1
    vpaddb xmm2,xmm15,[rsi+48]
    vpmovzxbw ymm2,xmm2
    vpmovzxbw ymm1,[rdi+48]
    vpcmpgtw ymm2,ymm14,ymm2
    vpand ymm2,ymm2,ymm14
    vpaddw ymm1,ymm1,ymm2
    vmovdqa [rdx+96],ymm1
    add rsi,64
    add rdi,64
    add rdx,128
    cmp rdx,rcx
    jb WD
.p2align 5
W4:
    vpmovzxbd ymm0,[rdi+0]
    vmovdqa [rsp+23744],ymm0
    vpmovzxbd ymm0,[rdi+8]
    vmovdqa [rsp+23776],ymm0
    vpmovzxbd ymm0,[rdi+16]
    vmovdqa [rsp+23808],ymm0
    vpmovzxbd ymm0,[rdi+24]
    vmovdqa [rsp+23840],ymm0
    vpmovzxbd ymm0,[rdi+32]
    vmovdqa [rsp+23872],ymm0
    vpmovzxbd ymm0,[rdi+40]
    vmovdqa [rsp+23904],ymm0
    vpmovzxbd ymm0,[rdi+48]
    vmovdqa [rsp+23936],ymm0
    vpmovzxbd ymm0,[rdi+56]
    vmovdqa [rsp+23968],ymm0
.p2align 5
C1a:
    movzx eax,byte ptr [rsi+0]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+0],cl
    movzx edx,byte ptr [rdi+0]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+1]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+1],cl
    movzx edx,byte ptr [rdi+1]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+2]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+2],cl
    movzx edx,byte ptr [rdi+2]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+3]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+3],cl
    movzx edx,byte ptr [rdi+3]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+4]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+4],cl
    movzx edx,byte ptr [rdi+4]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+5]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+5],cl
    movzx edx,byte ptr [rdi+5]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+6]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+6],cl
    movzx edx,byte ptr [rdi+6]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+7]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+7],cl
    movzx edx,byte ptr [rdi+7]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+8]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+8],cl
    movzx edx,byte ptr [rdi+8]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+9]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+9],cl
    movzx edx,byte ptr [rdi+9]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+10]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+10],cl
    movzx edx,byte ptr [rdi+10]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+11]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+11],cl
    movzx edx,byte ptr [rdi+11]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+12]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+12],cl
    movzx edx,byte ptr [rdi+12]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+13]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+13],cl
    movzx edx,byte ptr [rdi+13]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+14]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+14],cl
    movzx edx,byte ptr [rdi+14]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+15]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+15],cl
    movzx edx,byte ptr [rdi+15]
    add [rsp+rcx*4+5632],edx
    add rsi,16
    add rdi,16
    add r8,16
    cmp r8,r9
    jb C1a
.p2align 5
C1b:
    movzx eax,byte ptr [rsi+0]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+0],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+0]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+1]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+1],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+4]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+2]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+2],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+8]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+3]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+3],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+12]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+4]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+4],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+16]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+5]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+5],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+20]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+6]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+6],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+24]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+7]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+7],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+28]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+8]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+8],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+32]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+9]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+9],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+36]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+10]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+10],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+40]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+11]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+11],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+44]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+12]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+12],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+48]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+13]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+13],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+52]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+14]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+14],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+56]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+15]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+15],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+60]
    mov [rsp+rcx*4+5632],edx
    add rsi,16
    add rdi,64
    add r8,16
    cmp r8,r9
    jb C1b
.p2align 5
C2a:
    movzx eax,word ptr [rsi+0]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+0],cl
    movzx edx,byte ptr [rdi+0]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+2]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+1],cl
    movzx edx,byte ptr [rdi+1]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+4]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+2],cl
    movzx edx,byte ptr [rdi+2]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+6]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+3],cl
    movzx edx,byte ptr [rdi+3]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+8]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+4],cl
    movzx edx,byte ptr [rdi+4]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+10]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+5],cl
    movzx edx,byte ptr [rdi+5]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+12]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+6],cl
    movzx edx,byte ptr [rdi+6]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+14]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+7],cl
    movzx edx,byte ptr [rdi+7]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+16]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+8],cl
    movzx edx,byte ptr [rdi+8]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+18]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+9],cl
    movzx edx,byte ptr [rdi+9]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+20]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+10],cl
    movzx edx,byte ptr [rdi+10]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+22]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+11],cl
    movzx edx,byte ptr [rdi+11]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+24]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+12],cl
    movzx edx,byte ptr [rdi+12]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+26]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+13],cl
    movzx edx,byte ptr [rdi+13]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+28]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+14],cl
    movzx edx,byte ptr [rdi+14]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+30]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+15],cl
    movzx edx,byte ptr [rdi+15]
    add [rsp+rcx*4+5632],edx
    add rsi,32
    add rdi,16
    add r8,16
    cmp r8,r9
    jb C2a
.p2align 5
C2b:
    movzx eax,word ptr [rsi+0]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+0],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+0]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+2]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+1],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+4]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+4]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+2],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+8]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+6]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+3],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+12]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+8]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+4],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+16]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+10]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+5],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+20]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+12]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+6],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+24]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+14]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+7],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+28]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+16]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+8],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+32]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+18]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+9],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+36]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+20]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+10],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+40]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+22]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+11],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+44]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+24]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+12],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+48]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+26]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+13],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+52]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+28]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+14],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+56]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+30]
    movzx ecx,byte ptr [rsp+rax+4096]
    mov byte ptr [rsp+rax+4480],r15b
    mov byte ptr [r8+15],cl
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+60]
    mov [rsp+rcx*4+5632],edx
    add rsi,32
    add rdi,64
    add r8,16
    cmp r8,r9
    jb C2b
.p2align 5
REC:
    vmovdqu ymm0,[r8+0]
    vmovdqu ymm1,[rdi+0]
    vpunpcklbw ymm2,ymm1,ymm0
    vpunpckhbw ymm3,ymm1,ymm0
    vperm2i128 ymm4,ymm2,ymm3,32
    vperm2i128 ymm5,ymm2,ymm3,49
    vmovdqu [r14+0],ymm4
    vmovdqu [r14+32],ymm5
    vmovdqu ymm0,[r8+32]
    vmovdqu ymm1,[rdi+32]
    vpunpcklbw ymm2,ymm1,ymm0
    vpunpckhbw ymm3,ymm1,ymm0
    vperm2i128 ymm4,ymm2,ymm3,32
    vperm2i128 ymm5,ymm2,ymm3,49
    vmovdqu [r14+64],ymm4
    vmovdqu [r14+96],ymm5
    add r14,128
    mov rax,[rsp+0x30]
    cmp r12,[rax]
    jae RECX
REC2:
    mov rsi,[rsp+0x48]
RECX:
    mov rcx,[rax]
    add rax,12
    mov [rsp+0x30],rax
    sub rcx,r12
    movzx edx,byte ptr [r8+rcx]
    mov r10d,[rax-4]
    lea r10d,[r10-127]
    add [rsp+rdx*4+0x1480],r10d
    shl edx,8
    or edx,127
    vmovd xmm0,edx
    vpbroadcastw ymm0,xmm0
    lea r11,[r14+2*rcx-126]
    mov rax,r10
    imul rax,rax,0x204082
    shr rax,28
    sub [rsp+0x50],rax
    jb X_NOP
RECP:
    vmovdqu [r11],ymm0
    add r11,32
    sub r10d,2032
    ja RECP
RECQ:
    vmovdqu ymm0,[r8+0]
    vmovdqu ymm1,[rdi+0]
    vpunpcklbw ymm2,ymm1,ymm0
    vpunpckhbw ymm3,ymm1,ymm0
    vperm2i128 ymm4,ymm2,ymm3,32
    vperm2i128 ymm5,ymm2,ymm3,49
    vmovdqu [r14+0],ymm4
    vmovdqu [r14+32],ymm5
    vmovdqu ymm0,[r8+32]
    vmovdqu ymm1,[rdi+32]
    vpunpcklbw ymm2,ymm1,ymm0
    vpunpckhbw ymm3,ymm1,ymm0
    vperm2i128 ymm4,ymm2,ymm3,32
    vperm2i128 ymm5,ymm2,ymm3,49
    vmovdqu [r14+64],ymm4
    vmovdqu [r14+96],ymm5
    lea r14,[r11+2*r10+64]
    mov [r14-2],dx
    mov rax,[rsp+0x30]
    cmp r12,[rax]
    jae RECX
RECR:
    jmp REC2
.p2align 5
B32:
    vmovdqa ymm0,[rsi+384]
    vmovdqa [rsi+384],ymm15
    vpmovmskb eax,ymm0
    movzx ecx,al
    movzx edx,ah
    shr eax,16
    movzx r8d,al
    movzx eax,ah
    vmovq xmm1,qword ptr [r10+rcx*8]
    vmovhps xmm1,xmm1,qword ptr [r11+rdx*8]
    vmovdqa xmm2,[rsi+0]
    vpshufb xmm2,xmm2,xmm1
    vmovq qword ptr [rdi],xmm2
    add rdi,[r13+rcx*8]
    vmovhps qword ptr [rdi],xmm2
    add rdi,[r13+rdx*8]
    vmovq xmm1,qword ptr [r10+r8*8]
    vmovhps xmm1,xmm1,qword ptr [r11+rax*8]
    vmovdqa xmm2,[rsi+16]
    vpshufb xmm2,xmm2,xmm1
    vmovq qword ptr [rdi],xmm2
    add rdi,[r13+r8*8]
    vmovhps qword ptr [rdi],xmm2
    add rdi,[r13+rax*8]
    add rsi,32
    cmp rsi,rbx
    jb B32
B16:
    vmovdqa xmm0,[rsi+384]
    vmovdqa [rsi+384],xmm15
    vpmovmskb eax,xmm0
    movzx ecx,al
    movzx edx,ah
    vmovq xmm1,qword ptr [r10+rcx*8]
    vmovhps xmm1,xmm1,qword ptr [r11+rdx*8]
    vmovdqa xmm2,[rsi+0]
    vpshufb xmm2,xmm2,xmm1
    vmovq qword ptr [rdi],xmm2
    add rdi,[r13+rcx*8]
    vmovhps qword ptr [rdi],xmm2
    add rdi,[r13+rdx*8]
.p2align 5
N32:
    vpcmpeqb ymm0,ymm15,[rsi+384]
    vpmovmskb eax,ymm0
    movzx ecx,al
    movzx edx,ah
    shr eax,16
    movzx r8d,al
    movzx eax,ah
    vmovq xmm1,qword ptr [r10+rcx*8]
    vmovhps xmm1,xmm1,qword ptr [r11+rdx*8]
    vmovdqa xmm2,[rsi+0]
    vpshufb xmm2,xmm2,xmm1
    vmovq qword ptr [rdi],xmm2
    add rdi,[r13+rcx*8]
    vmovhps qword ptr [rdi],xmm2
    add rdi,[r13+rdx*8]
    vmovq xmm1,qword ptr [r10+r8*8]
    vmovhps xmm1,xmm1,qword ptr [r11+rax*8]
    vmovdqa xmm2,[rsi+16]
    vpshufb xmm2,xmm2,xmm1
    vmovq qword ptr [rdi],xmm2
    add rdi,[r13+r8*8]
    vmovhps qword ptr [rdi],xmm2
    add rdi,[r13+rax*8]
    add rsi,32
    cmp rsi,rbx
    jb N32
N16:
    vpcmpeqb xmm0,xmm15,[rsi+384]
    vpmovmskb eax,xmm0
    movzx ecx,al
    movzx edx,ah
    vmovq xmm1,qword ptr [r10+rcx*8]
    vmovhps xmm1,xmm1,qword ptr [r11+rdx*8]
    vmovdqa xmm2,[rsi+0]
    vpshufb xmm2,xmm2,xmm1
    vmovq qword ptr [rdi],xmm2
    add rdi,[r13+rcx*8]
    vmovhps qword ptr [rdi],xmm2
    add rdi,[r13+rdx*8]
WN:
    mov rsi,[rsp+0x48]
    mov rdi,[rsp+0x50]
    mov r8,[rsp+0x58]
    add rdi,64
    mov [rsp+0x50],rdi
    mov [rsp+0x48],rsi
    lea r9,[r8+64]
    cmp rdi,[rsp+0x60]
    jb X_NOP
.p2align 5
BT:
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
    mov rax,[rsp+0x100]
    lea rcx,[rax+64]
    add rdx,rcx
    cmp rdx,[rsp+0x108]
    mov [rsp+0x108],rdx
.p2align 5
F1a:
    movzx eax,byte ptr [rsi+0]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+0],cl
    vmovdqa ymm15,[rbx]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx edx,byte ptr [rdi+0]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+1]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+1],cl
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx edx,byte ptr [rdi+1]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+2]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+2],cl
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx edx,byte ptr [rdi+2]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+3]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+3],cl
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx edx,byte ptr [rdi+3]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+4]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+4],cl
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx edx,byte ptr [rdi+4]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+5]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+5],cl
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx edx,byte ptr [rdi+5]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+6]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+6],cl
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx edx,byte ptr [rdi+6]
    add [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+7]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+7],cl
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    movzx edx,byte ptr [rdi+7]
    add [rsp+rcx*4+5632],edx
    add rsi,8
    add rdi,8
    add r8,8
    sub rbx,32
    cmp r8,r9
    jb F1a
.p2align 5
F1b:
    movzx eax,byte ptr [rsi+0]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+0],cl
    vmovdqa ymm15,[rbx]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+0]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+1]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+1],cl
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+4]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+2]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+2],cl
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+8]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+3]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+3],cl
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+12]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+4]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+4],cl
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+16]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+5]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+5],cl
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+20]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+6]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+6],cl
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+24]
    mov [rsp+rcx*4+5632],edx
    movzx eax,byte ptr [rsi+7]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+7],cl
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+28]
    mov [rsp+rcx*4+5632],edx
    add rsi,8
    add rdi,32
    add r8,8
    sub rbx,32
    cmp r8,r9
    jb F1b
.p2align 5
F2a:
    movzx eax,word ptr [rsi+0]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+0],cl
    vmovdqa ymm15,[rbx]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx edx,byte ptr [rdi+0]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+2]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+1],cl
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx edx,byte ptr [rdi+1]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+4]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+2],cl
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx edx,byte ptr [rdi+2]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+6]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+3],cl
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx edx,byte ptr [rdi+3]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+8]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+4],cl
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx edx,byte ptr [rdi+4]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+10]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+5],cl
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx edx,byte ptr [rdi+5]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+12]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+6],cl
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx edx,byte ptr [rdi+6]
    add [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+14]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+7],cl
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    movzx edx,byte ptr [rdi+7]
    add [rsp+rcx*4+5632],edx
    add rsi,16
    add rdi,8
    add r8,8
    sub rbx,32
    cmp r8,r9
    jb F2a
.p2align 5
F2b:
    movzx eax,word ptr [rsi+0]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+0],cl
    vmovdqa ymm15,[rbx]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+0]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+2]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+1],cl
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+4]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+4]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+2],cl
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+8]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+6]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+3],cl
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+12]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+8]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+4],cl
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+16]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+10]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+5],cl
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+20]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+12]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+6],cl
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+24]
    mov [rsp+rcx*4+5632],edx
    movzx eax,word ptr [rsi+14]
    movzx ecx,byte ptr [rbp+rax]
    mov byte ptr [rbp+rax+384],r15b
    mov byte ptr [r8+7],cl
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    mov edx,[rsp+rcx*4+5632]
    add edx,[rdi+28]
    mov [rsp+rcx*4+5632],edx
    add rsi,16
    add rdi,32
    add r8,8
    sub rbx,32
    cmp r8,r9
    jb F2b
.p2align 5
FL:
    vmovdqa ymm0,[rsi+0]
    vmovdqa ymm1,[rsi+32]
    vmovdqa ymm2,[rsi+64]
    vmovdqa ymm3,[rsi+96]
    vmovdqa ymm4,[rsi+128]
    vmovdqa ymm5,[rsi+160]
    vmovdqa ymm6,[rsi+192]
    vmovdqa ymm7,[rsi+224]
    vmovdqa ymm8,[rsi+2048]
    vmovdqa ymm9,[rsi+2080]
    vmovdqa ymm10,[rsi+2112]
    vmovdqa ymm11,[rsi+2144]
    vmovdqa ymm12,[rsi+2176]
    vmovdqa ymm13,[rsi+2208]
FS:
    vmovdqa [rdi+0],ymm0
    vmovdqa [rdi+32],ymm1
    vmovdqa [rdi+64],ymm2
    vmovdqa [rdi+96],ymm3
    vmovdqa [rdi+128],ymm4
    vmovdqa [rdi+160],ymm5
    vmovdqa [rdi+192],ymm6
    vmovdqa [rdi+224],ymm7
.p2align 5
WS:
    vbroadcasti128 ymm0,[rdi+0]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30208],ymm1
    vmovdqa [rsp+30240],ymm2
    vbroadcasti128 ymm0,[rdi+16]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30272],ymm1
    vmovdqa [rsp+30304],ymm2
    vbroadcasti128 ymm0,[rdi+32]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30336],ymm1
    vmovdqa [rsp+30368],ymm2
    vbroadcasti128 ymm0,[rdi+48]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30400],ymm1
    vmovdqa [rsp+30432],ymm2
.p2align 5
D1:
    movzx eax,byte ptr [rsi+0]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+0]
    mov byte ptr [r10+rax],r15b
    mov [r8+0],ecx
    movzx eax,byte ptr [rsi+1]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+4]
    mov byte ptr [r10+rax],r15b
    mov [r8+4],ecx
    movzx eax,byte ptr [rsi+2]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+8]
    mov byte ptr [r10+rax],r15b
    mov [r8+8],ecx
    movzx eax,byte ptr [rsi+3]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+12]
    mov byte ptr [r10+rax],r15b
    mov [r8+12],ecx
    movzx eax,byte ptr [rsi+4]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+16]
    mov byte ptr [r10+rax],r15b
    mov [r8+16],ecx
    movzx eax,byte ptr [rsi+5]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+20]
    mov byte ptr [r10+rax],r15b
    mov [r8+20],ecx
    movzx eax,byte ptr [rsi+6]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+24]
    mov byte ptr [r10+rax],r15b
    mov [r8+24],ecx
    movzx eax,byte ptr [rsi+7]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+28]
    mov byte ptr [r10+rax],r15b
    mov [r8+28],ecx
    movzx eax,byte ptr [rsi+8]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+32]
    mov byte ptr [r10+rax],r15b
    mov [r8+32],ecx
    movzx eax,byte ptr [rsi+9]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+36]
    mov byte ptr [r10+rax],r15b
    mov [r8+36],ecx
    movzx eax,byte ptr [rsi+10]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+40]
    mov byte ptr [r10+rax],r15b
    mov [r8+40],ecx
    movzx eax,byte ptr [rsi+11]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+44]
    mov byte ptr [r10+rax],r15b
    mov [r8+44],ecx
    movzx eax,byte ptr [rsi+12]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+48]
    mov byte ptr [r10+rax],r15b
    mov [r8+48],ecx
    movzx eax,byte ptr [rsi+13]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+52]
    mov byte ptr [r10+rax],r15b
    mov [r8+52],ecx
    movzx eax,byte ptr [rsi+14]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+56]
    mov byte ptr [r10+rax],r15b
    mov [r8+56],ecx
    movzx eax,byte ptr [rsi+15]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+60]
    mov byte ptr [r10+rax],r15b
    mov [r8+60],ecx
    add rsi,16
    add rdi,64
    add r8,64
    cmp r8,r9
    jb D1
.p2align 5
G1:
    movzx eax,byte ptr [rsi+0]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+0]
    mov byte ptr [r10+rax],r15b
    mov [r8+0],ecx
    vmovdqa ymm15,[rbx]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx eax,byte ptr [rsi+1]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+4]
    mov byte ptr [r10+rax],r15b
    mov [r8+4],ecx
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx eax,byte ptr [rsi+2]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+8]
    mov byte ptr [r10+rax],r15b
    mov [r8+8],ecx
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx eax,byte ptr [rsi+3]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+12]
    mov byte ptr [r10+rax],r15b
    mov [r8+12],ecx
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx eax,byte ptr [rsi+4]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+16]
    mov byte ptr [r10+rax],r15b
    mov [r8+16],ecx
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx eax,byte ptr [rsi+5]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+20]
    mov byte ptr [r10+rax],r15b
    mov [r8+20],ecx
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx eax,byte ptr [rsi+6]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+24]
    mov byte ptr [r10+rax],r15b
    mov [r8+24],ecx
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx eax,byte ptr [rsi+7]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+28]
    mov byte ptr [r10+rax],r15b
    mov [r8+28],ecx
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    add rsi,8
    add rdi,32
    add r8,32
    sub rbx,32
    cmp r8,r9
    jb G1
.p2align 5
D2:
    movzx eax,word ptr [rsi+0]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+0]
    mov byte ptr [r10+rax],r15b
    mov [r8+0],ecx
    movzx eax,word ptr [rsi+2]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+4]
    mov byte ptr [r10+rax],r15b
    mov [r8+4],ecx
    movzx eax,word ptr [rsi+4]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+8]
    mov byte ptr [r10+rax],r15b
    mov [r8+8],ecx
    movzx eax,word ptr [rsi+6]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+12]
    mov byte ptr [r10+rax],r15b
    mov [r8+12],ecx
    movzx eax,word ptr [rsi+8]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+16]
    mov byte ptr [r10+rax],r15b
    mov [r8+16],ecx
    movzx eax,word ptr [rsi+10]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+20]
    mov byte ptr [r10+rax],r15b
    mov [r8+20],ecx
    movzx eax,word ptr [rsi+12]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+24]
    mov byte ptr [r10+rax],r15b
    mov [r8+24],ecx
    movzx eax,word ptr [rsi+14]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+28]
    mov byte ptr [r10+rax],r15b
    mov [r8+28],ecx
    movzx eax,word ptr [rsi+16]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+32]
    mov byte ptr [r10+rax],r15b
    mov [r8+32],ecx
    movzx eax,word ptr [rsi+18]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+36]
    mov byte ptr [r10+rax],r15b
    mov [r8+36],ecx
    movzx eax,word ptr [rsi+20]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+40]
    mov byte ptr [r10+rax],r15b
    mov [r8+40],ecx
    movzx eax,word ptr [rsi+22]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+44]
    mov byte ptr [r10+rax],r15b
    mov [r8+44],ecx
    movzx eax,word ptr [rsi+24]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+48]
    mov byte ptr [r10+rax],r15b
    mov [r8+48],ecx
    movzx eax,word ptr [rsi+26]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+52]
    mov byte ptr [r10+rax],r15b
    mov [r8+52],ecx
    movzx eax,word ptr [rsi+28]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+56]
    mov byte ptr [r10+rax],r15b
    mov [r8+56],ecx
    movzx eax,word ptr [rsi+30]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+60]
    mov byte ptr [r10+rax],r15b
    mov [r8+60],ecx
    add rsi,32
    add rdi,64
    add r8,64
    cmp r8,r9
    jb D2
.p2align 5
G2:
    movzx eax,word ptr [rsi+0]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+0]
    mov byte ptr [r10+rax],r15b
    mov [r8+0],ecx
    vmovdqa ymm15,[rbx]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx eax,word ptr [rsi+2]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+4]
    mov byte ptr [r10+rax],r15b
    mov [r8+4],ecx
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx eax,word ptr [rsi+4]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+8]
    mov byte ptr [r10+rax],r15b
    mov [r8+8],ecx
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx eax,word ptr [rsi+6]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+12]
    mov byte ptr [r10+rax],r15b
    mov [r8+12],ecx
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx eax,word ptr [rsi+8]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+16]
    mov byte ptr [r10+rax],r15b
    mov [r8+16],ecx
    vpaddsb ymm14,ymm15,ymm12
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx eax,word ptr [rsi+10]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+20]
    mov byte ptr [r10+rax],r15b
    mov [r8+20],ecx
    vpaddsb ymm14,ymm15,ymm13
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx eax,word ptr [rsi+12]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+24]
    mov byte ptr [r10+rax],r15b
    mov [r8+24],ecx
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx eax,word ptr [rsi+14]
    mov ecx,[rbp+rax*4]
    add ecx,[rsp+30208+rdi+28]
    mov byte ptr [r10+rax],r15b
    mov [r8+28],ecx
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    add rsi,16
    add rdi,32
    add r8,32
    sub rbx,32
    cmp r8,r9
    jb G2
.p2align 5
RC:
    vmovdqu ymm0,[r8+0]
    vmovdqu [r14+0],ymm0
    vmovdqu ymm0,[r8+32]
    vmovdqu [r14+32],ymm0
    vmovdqu ymm0,[r8+64]
    vmovdqu [r14+64],ymm0
    vmovdqu ymm0,[r8+96]
    vmovdqu [r14+96],ymm0
    vmovdqu ymm0,[r8+128]
    vmovdqu [r14+128],ymm0
    vmovdqu ymm0,[r8+160]
    vmovdqu [r14+160],ymm0
    vmovdqu ymm0,[r8+192]
    vmovdqu [r14+192],ymm0
    vmovdqu ymm0,[r8+224]
    vmovdqu [r14+224],ymm0
    add r14,256
    mov rax,[rsp+0x30]
    cmp r12,[rax]
    jae RLX
RC2:
    mov rsi,[rsp+0x48]
.p2align 5
RR:
    vpand ymm0,ymm15,[r8+0]
    vpand ymm1,ymm15,[r8+32]
    vpand ymm2,ymm15,[r8+64]
    vpand ymm3,ymm15,[r8+96]
    vpackusdw ymm0,ymm0,ymm1
    vpackusdw ymm2,ymm2,ymm3
    vpackuswb ymm0,ymm0,ymm2
    vpermd ymm0,ymm14,ymm0
    vmovdqu ymm1,[rdi+0]
    vpunpcklbw ymm2,ymm1,ymm0
    vpunpckhbw ymm3,ymm1,ymm0
    vperm2i128 ymm4,ymm2,ymm3,32
    vperm2i128 ymm5,ymm2,ymm3,49
    vmovdqu [r14+0],ymm4
    vmovdqu [r14+32],ymm5
    vpand ymm0,ymm15,[r8+128]
    vpand ymm1,ymm15,[r8+160]
    vpand ymm2,ymm15,[r8+192]
    vpand ymm3,ymm15,[r8+224]
    vpackusdw ymm0,ymm0,ymm1
    vpackusdw ymm2,ymm2,ymm3
    vpackuswb ymm0,ymm0,ymm2
    vpermd ymm0,ymm14,ymm0
    vmovdqu ymm1,[rdi+32]
    vpunpcklbw ymm2,ymm1,ymm0
    vpunpckhbw ymm3,ymm1,ymm0
    vperm2i128 ymm4,ymm2,ymm3,32
    vperm2i128 ymm5,ymm2,ymm3,49
    vmovdqu [r14+64],ymm4
    vmovdqu [r14+96],ymm5
    add r14,128
    mov rax,[rsp+0x30]
    cmp r12,[rax]
    jae RLX
RR2:
    mov rsi,[rsp+0x48]
RLX:
    mov rcx,[rax]
    add rax,12
    mov [rsp+0x30],rax
    sub rcx,r12
    mov edx,[r8+4*rcx]
    mov r10d,[rax-4]
    sub r10d,127
    mov r9d,r10d
    shl r9d,8
    vmovd xmm0,edx
    vpbroadcastd ymm0,xmm0
    lea r11,[r14+4*rcx-252]
    mov rax,r10
    imul rax,rax,0x204082
    shr rax,28
    sub [rsp+0x50],rax
    jb X_NOP
RCP:
    vmovdqu [r11],ymm0
    vpaddd ymm0,ymm0,ymm1
    add r11,32
    sub r10d,1016
    ja RCP
RCQ:
    add [rbp+rcx*4],r9d
    vmovdqu ymm0,[r8+0]
    vmovdqu [r14+0],ymm0
    vmovdqu ymm0,[r8+32]
    vmovdqu [r14+32],ymm0
    vmovdqu ymm0,[r8+64]
    vmovdqu [r14+64],ymm0
    vmovdqu ymm0,[r8+96]
    vmovdqu [r14+96],ymm0
    vmovdqu ymm0,[r8+128]
    vmovdqu [r14+128],ymm0
    vmovdqu ymm0,[r8+160]
    vmovdqu [r14+160],ymm0
    vmovdqu ymm0,[r8+192]
    vmovdqu [r14+192],ymm0
    vmovdqu ymm0,[r8+224]
    vmovdqu [r14+224],ymm0
    lea r14,[r11+4*r10+64]
    mov rax,[rsp+0x30]
    cmp r12,[rax]
    jae RLX
RCR:
    jmp RC2
.p2align 5
Q32:
    vpcmpeqb ymm0,ymm15,[rbx]
    vpmovmskb eax,ymm0
    movzx ecx,al
    movzx edx,ah
    shr eax,16
    movzx r8d,al
    movzx eax,ah
    vpbroadcastd ymm1,dword ptr [r10+rcx*4]
    vpsrlvd ymm1,ymm1,ymm14
    vpermd ymm1,ymm1,[rsi+0]
    vmovdqu [rdi],ymm1
    add rdi,[r13+rcx*8]
    vpbroadcastd ymm1,dword ptr [r10+rdx*4]
    vpsrlvd ymm1,ymm1,ymm14
    vpermd ymm1,ymm1,[rsi+32]
    vmovdqu [rdi],ymm1
    add rdi,[r13+rdx*8]
    vpbroadcastd ymm1,dword ptr [r10+r8*4]
    vpsrlvd ymm1,ymm1,ymm14
    vpermd ymm1,ymm1,[rsi+64]
    vmovdqu [rdi],ymm1
    add rdi,[r13+r8*8]
    vpbroadcastd ymm1,dword ptr [r10+rax*4]
    vpsrlvd ymm1,ymm1,ymm14
    vpermd ymm1,ymm1,[rsi+96]
    vmovdqu [rdi],ymm1
    add rdi,[r13+rax*8]
    add rsi,128
    add rbx,32
    cmp rbx,r9
    jb Q32
Q16:
    vpcmpeqb xmm0,xmm15,[rbx]
    vpmovmskb eax,xmm0
    movzx ecx,al
    movzx edx,ah
    vpbroadcastd ymm1,dword ptr [r10+rcx*4]
    vpsrlvd ymm1,ymm1,ymm14
    vpermd ymm1,ymm1,[rsi+0]
    vmovdqu [rdi],ymm1
    add rdi,[r13+rcx*8]
    vpbroadcastd ymm1,dword ptr [r10+rdx*4]
    vpsrlvd ymm1,ymm1,ymm14
    vpermd ymm1,ymm1,[rsi+32]
    vmovdqu [rdi],ymm1
    add rdi,[r13+rdx*8]
WN3:
    mov rsi,[rsp+0x48]
    mov rdi,[rsp+0x50]
    mov r8,[rsp+0x58]
    add rdi,64
    mov [rsp+0x50],rdi
    mov [rsp+0x48],rsi
    xchg rbp,r11
    inc r15b
    cmp rdi,[rsp+0x60]
    jb X_NOP
.p2align 5
SU:
    vpsadbw ymm1,ymm15,[rsi]
    vpaddq ymm0,ymm0,ymm1
    vpsadbw ymm1,ymm15,[rsi+32]
    vpaddq ymm0,ymm0,ymm1
    add rsi,64
    cmp rsi,rdx
    jb SU
.p2align 5
FO:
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
.p2align 5
FO1:
    vmovdqu [rax+rsi*4],ymm2
    add rsi,8
    vpaddd ymm2,ymm2,ymm1
    cmp rsi,r9
    jb FO1
FO2:
    add rdi,2
    cmp rdi,rdx
    jne FO
.p2align 5
N8_:
N8_0:
    movzx eax,byte ptr [rdi-1]
    movzx ecx,byte ptr [rsi-4]
    vpbroadcastd ymm1,dword ptr [rsi-4]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    sub rdx,rax
    cmp eax,8
    ja N8_0X
N8_1:
    movzx eax,byte ptr [rdi-2]
    movzx ecx,byte ptr [rsi-8]
    vpbroadcastd ymm1,dword ptr [rsi-8]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    sub rdx,rax
    cmp eax,8
    ja N8_1X
N8_2:
    movzx eax,byte ptr [rdi-3]
    movzx ecx,byte ptr [rsi-12]
    vpbroadcastd ymm1,dword ptr [rsi-12]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    sub rdx,rax
    cmp eax,8
    ja N8_2X
N8_3:
    movzx eax,byte ptr [rdi-4]
    movzx ecx,byte ptr [rsi-16]
    vpbroadcastd ymm1,dword ptr [rsi-16]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    sub rdx,rax
    cmp eax,8
    ja N8_3X
N8_9:
    sub rdi,4
    sub rsi,16
    cmp rdi,r9
    ja N8_
N8_0X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm14
    sub rcx,8
N8_0Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N8_0Y
N8_0Z:
    jmp N8_1
N8_1X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm14
    sub rcx,8
N8_1Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N8_1Y
N8_1Z:
    jmp N8_2
N8_2X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm14
    sub rcx,8
N8_2Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N8_2Y
N8_2Z:
    jmp N8_3
N8_3X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm14
    sub rcx,8
N8_3Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N8_3Y
N8_3Z:
    jmp N8_9
.p2align 5
N16_:
N16_0:
    movzx eax,byte ptr [rdi-1]
    movzx ecx,byte ptr [rsi-4]
    vpbroadcastd ymm1,dword ptr [rsi-4]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4-64],ymm2
    sub rdx,rax
    cmp eax,16
    ja N16_0X
N16_1:
    movzx eax,byte ptr [rdi-2]
    movzx ecx,byte ptr [rsi-8]
    vpbroadcastd ymm1,dword ptr [rsi-8]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4-64],ymm2
    sub rdx,rax
    cmp eax,16
    ja N16_1X
N16_2:
    movzx eax,byte ptr [rdi-3]
    movzx ecx,byte ptr [rsi-12]
    vpbroadcastd ymm1,dword ptr [rsi-12]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4-64],ymm2
    sub rdx,rax
    cmp eax,16
    ja N16_2X
N16_3:
    movzx eax,byte ptr [rdi-4]
    movzx ecx,byte ptr [rsi-16]
    vpbroadcastd ymm1,dword ptr [rsi-16]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4-32],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4-64],ymm2
    sub rdx,rax
    cmp eax,16
    ja N16_3X
N16_9:
    sub rdi,4
    sub rsi,16
    cmp rdi,r9
    ja N16_
N16_0X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm12
    sub rcx,16
N16_0Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N16_0Y
N16_0Z:
    jmp N16_1
N16_1X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm12
    sub rcx,16
N16_1Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N16_1Y
N16_1Z:
    jmp N16_2
N16_2X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm12
    sub rcx,16
N16_2Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N16_2Y
N16_2Z:
    jmp N16_3
N16_3X:
    lea rcx,[rdx+rax]
    vpaddd ymm2,ymm1,ymm12
    sub rcx,16
N16_3Y:
    vmovdqu [rbx+rcx*4-32],ymm2
    vpaddd ymm2,ymm2,ymm13
    sub rcx,8
    cmp rcx,rdx
    jg N16_3Y
N16_3Z:
    jmp N16_9
.p2align 5
M8_:
M8_0:
    movzx eax,byte ptr [rdi+0]
    movzx ecx,byte ptr [rsi+0]
    vpbroadcastd ymm1,dword ptr [rsi+0]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    add rdx,rax
    cmp eax,8
    ja M8_0X
M8_1:
    movzx eax,byte ptr [rdi+1]
    movzx ecx,byte ptr [rsi+4]
    vpbroadcastd ymm1,dword ptr [rsi+4]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    add rdx,rax
    cmp eax,8
    ja M8_1X
M8_2:
    movzx eax,byte ptr [rdi+2]
    movzx ecx,byte ptr [rsi+8]
    vpbroadcastd ymm1,dword ptr [rsi+8]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    add rdx,rax
    cmp eax,8
    ja M8_2X
M8_3:
    movzx eax,byte ptr [rdi+3]
    movzx ecx,byte ptr [rsi+12]
    vpbroadcastd ymm1,dword ptr [rsi+12]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    add rdx,rax
    cmp eax,8
    ja M8_3X
M8_9:
    add rdi,4
    add rsi,16
    cmp rdi,r9
    jb M8_
M8_0X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm14
    add rcx,8
M8_0Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M8_0Y
M8_0Z:
    jmp M8_1
M8_1X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm14
    add rcx,8
M8_1Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M8_1Y
M8_1Z:
    jmp M8_2
M8_2X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm14
    add rcx,8
M8_2Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M8_2Y
M8_2Z:
    jmp M8_3
M8_3X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm14
    add rcx,8
M8_3Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M8_3Y
M8_3Z:
    jmp M8_9
.p2align 5
M16_:
M16_0:
    movzx eax,byte ptr [rdi+0]
    movzx ecx,byte ptr [rsi+0]
    vpbroadcastd ymm1,dword ptr [rsi+0]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4+32],ymm2
    add rdx,rax
    cmp eax,16
    ja M16_0X
M16_1:
    movzx eax,byte ptr [rdi+1]
    movzx ecx,byte ptr [rsi+4]
    vpbroadcastd ymm1,dword ptr [rsi+4]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4+32],ymm2
    add rdx,rax
    cmp eax,16
    ja M16_1X
M16_2:
    movzx eax,byte ptr [rdi+2]
    movzx ecx,byte ptr [rsi+8]
    vpbroadcastd ymm1,dword ptr [rsi+8]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4+32],ymm2
    add rdx,rax
    cmp eax,16
    ja M16_2X
M16_3:
    movzx eax,byte ptr [rdi+3]
    movzx ecx,byte ptr [rsi+12]
    vpbroadcastd ymm1,dword ptr [rsi+12]
    vpbroadcastd ymm2,dword ptr [r8+rcx*4]
    vpaddd ymm1,ymm1,ymm2
    vpaddd ymm2,ymm1,ymm15
    vmovdqu [rbx+rdx*4],ymm2
    vpaddd ymm2,ymm1,ymm14
    vmovdqu [rbx+rdx*4+32],ymm2
    add rdx,rax
    cmp eax,16
    ja M16_3X
M16_9:
    add rdi,4
    add rsi,16
    cmp rdi,r9
    jb M16_
M16_0X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm12
    add rcx,16
M16_0Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M16_0Y
M16_0Z:
    jmp M16_1
M16_1X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm12
    add rcx,16
M16_1Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M16_1Y
M16_1Z:
    jmp M16_2
M16_2X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm12
    add rcx,16
M16_2Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M16_2Y
M16_2Z:
    jmp M16_3
M16_3X:
    mov rcx,rdx
    sub rcx,rax
    vpaddd ymm2,ymm1,ymm12
    add rcx,16
M16_3Y:
    vmovdqu [rbx+rcx*4],ymm2
    vpaddd ymm2,ymm2,ymm13
    add rcx,8
    cmp rcx,rdx
    jl M16_3Y
M16_3Z:
    jmp M16_9
.p2align 5
HP:
    movzx eax,byte ptr [rsi+0]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+0]
    vpbroadcastw ymm12,word ptr [r14+0]
    mov byte ptr [r10+rax],r15b
    mov [r8+0],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+1]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+4]
    vpbroadcastw ymm12,word ptr [r14+4]
    mov byte ptr [r10+rax],r15b
    mov [r8+4],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+2]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+8]
    vpbroadcastw ymm12,word ptr [r14+8]
    mov byte ptr [r10+rax],r15b
    mov [r8+8],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+3]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+12]
    vpbroadcastw ymm12,word ptr [r14+12]
    mov byte ptr [r10+rax],r15b
    mov [r8+12],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+4]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+16]
    vpbroadcastw ymm12,word ptr [r14+16]
    mov byte ptr [r10+rax],r15b
    mov [r8+16],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+5]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+20]
    vpbroadcastw ymm12,word ptr [r14+20]
    mov byte ptr [r10+rax],r15b
    mov [r8+20],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+6]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+24]
    vpbroadcastw ymm12,word ptr [r14+24]
    mov byte ptr [r10+rax],r15b
    mov [r8+24],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+7]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+28]
    vpbroadcastw ymm12,word ptr [r14+28]
    mov byte ptr [r10+rax],r15b
    mov [r8+28],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+8]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+32]
    vpbroadcastw ymm12,word ptr [r14+32]
    mov byte ptr [r10+rax],r15b
    mov [r8+32],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+9]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+36]
    vpbroadcastw ymm12,word ptr [r14+36]
    mov byte ptr [r10+rax],r15b
    mov [r8+36],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+10]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+40]
    vpbroadcastw ymm12,word ptr [r14+40]
    mov byte ptr [r10+rax],r15b
    mov [r8+40],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+11]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+44]
    vpbroadcastw ymm12,word ptr [r14+44]
    mov byte ptr [r10+rax],r15b
    mov [r8+44],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+12]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+48]
    vpbroadcastw ymm12,word ptr [r14+48]
    mov byte ptr [r10+rax],r15b
    mov [r8+48],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+13]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+52]
    vpbroadcastw ymm12,word ptr [r14+52]
    mov byte ptr [r10+rax],r15b
    mov [r8+52],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+14]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+56]
    vpbroadcastw ymm12,word ptr [r14+56]
    mov byte ptr [r10+rax],r15b
    mov [r8+56],ecx
    vpaddw ymm13,ymm13,ymm12
    movzx eax,byte ptr [rsi+15]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+60]
    vpbroadcastw ymm12,word ptr [r14+60]
    mov byte ptr [r10+rax],r15b
    mov [r8+60],ecx
    vpaddw ymm13,ymm13,ymm12
    add rsi,16
    add rdi,64
    add r14,64
    add r8,64
    cmp r8,r9
    jb HP
.p2align 5
HG:
    movzx eax,byte ptr [rsi+0]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+0]
    vpbroadcastw ymm12,word ptr [r14+0]
    mov byte ptr [r10+rax],r15b
    mov [r8+0],ecx
    vpaddw ymm13,ymm13,ymm12
    vmovdqa ymm15,[rbx]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx eax,byte ptr [rsi+1]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+4]
    vpbroadcastw ymm12,word ptr [r14+4]
    mov byte ptr [r10+rax],r15b
    mov [r8+4],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx eax,byte ptr [rsi+2]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+8]
    vpbroadcastw ymm12,word ptr [r14+8]
    mov byte ptr [r10+rax],r15b
    mov [r8+8],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx eax,byte ptr [rsi+3]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+12]
    vpbroadcastw ymm12,word ptr [r14+12]
    mov byte ptr [r10+rax],r15b
    mov [r8+12],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx eax,byte ptr [rsi+4]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+16]
    vpbroadcastw ymm12,word ptr [r14+16]
    mov byte ptr [r10+rax],r15b
    mov [r8+16],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx eax,byte ptr [rsi+5]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+20]
    vpbroadcastw ymm12,word ptr [r14+20]
    mov byte ptr [r10+rax],r15b
    mov [r8+20],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx eax,byte ptr [rsi+6]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+24]
    vpbroadcastw ymm12,word ptr [r14+24]
    mov byte ptr [r10+rax],r15b
    mov [r8+24],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx eax,byte ptr [rsi+7]
    mov ecx,[rbp+rax*4]
    vmovdqu [r11+rcx*2],ymm13
    add ecx,[rsp+30208+rdi+28]
    vpbroadcastw ymm12,word ptr [r14+28]
    mov byte ptr [r10+rax],r15b
    mov [r8+28],ecx
    vpaddw ymm13,ymm13,ymm12
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    add rsi,8
    add rdi,32
    add r14,32
    add r8,32
    sub rbx,32
    cmp r8,r9
    jb HG
.p2align 5
RM:
    vpsadbw ymm1,ymm15,[rsi]
    vpsadbw ymm2,ymm15,[rsi+32]
    vpaddq ymm1,ymm1,ymm2
    vextracti128 xmm2,ymm1,1
    vpaddq xmm1,xmm1,xmm2
    vpunpckhqdq xmm2,xmm1,xmm1
    vpaddq xmm1,xmm1,xmm2
    vpbroadcastd ymm1,xmm1
    vpsubd ymm1,ymm14,ymm1
    vpxor ymm3,ymm3,ymm3
.p2align 5
RM1:
    vpand ymm2,ymm13,[rdi]
    vpcmpgtd ymm2,ymm2,ymm1
    vpor ymm3,ymm3,ymm2
    add rdi,32
    cmp rdi,rdx
    jb RM1
RM2:
    vpmovmskb eax,ymm3
    test eax,eax
    jne RMX
RMX:
    mov rax,[rsp+0x20]
    cmp rax,[rsp+0x24]
    je X_NOP
RMY:
    lea edx,[rax+1]
    mov [rsp+0x20],edx
    mov ecx,[rdi]
    mov ebx,ecx
    and ebx,1023
    shr ecx,10
    mov [rsp+rcx*4+0x7000],ebx
    mov [rsp+rcx*4+0x7800],eax
    shl eax,10
    mov [rdi],eax
    mov eax,[rsp+0x20]
    mov [rsp+0x28],eax
    mov ecx,[rsp+0x2c]
    add ecx,ebx
    mov [rsp+0x2c],ecx
    vpand ymm2,ymm13,[rdi]
    vpcmpgtd ymm2,ymm2,ymm1
    vpmovmskb eax,ymm2
    test eax,eax
    jne RMX
RMZ:
    jmp RM2
.p2align 5
FW:
    mov rsi,r9
    movzx r10d,word ptr [rdi]
    movzx r11d,r10b
    shr r10d,8
    mov ebx,[rcx+r10*4]
    add r9,r11
    mov r12d,r11d
    add r11d,ebx
    mov [rcx+r10*4],r11d
    shl ebx,8
    or ebx,r10d
    vmovd xmm2,ebx
    vpbroadcastd ymm2,xmm2
    vpaddd ymm3,ymm2,ymm0
    vmovdqu [rax+rsi*4],ymm3
    vpaddd ymm3,ymm2,ymm4
    vmovdqu [rax+rsi*4+32],ymm3
    cmp r12d,16
    ja FWX
FW2:
    add rdi,2
    cmp rdi,rdx
    jne FW
FWX:
    add rsi,16
    vpaddd ymm2,ymm2,ymm5
.p2align 5
FWY:
    vmovdqu [rax+rsi*4],ymm2
    add rsi,8
    vpaddd ymm2,ymm2,ymm1
    cmp rsi,r9
    jb FWY
FWZ:
    jmp FW2
.p2align 5
WV:
    vbroadcasti128 ymm0,[rdi+0]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30208],ymm1
    vmovdqa [rsp+30240],ymm2
    vpshufb ymm1,ymm0,ymm14
    vpshufb ymm2,ymm0,ymm15
    vmovdqa [rsp+30464],ymm1
    vmovdqa [rsp+30496],ymm2
    vbroadcasti128 ymm0,[rdi+16]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30272],ymm1
    vmovdqa [rsp+30304],ymm2
    vpshufb ymm1,ymm0,ymm14
    vpshufb ymm2,ymm0,ymm15
    vmovdqa [rsp+30528],ymm1
    vmovdqa [rsp+30560],ymm2
    vbroadcasti128 ymm0,[rdi+32]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30336],ymm1
    vmovdqa [rsp+30368],ymm2
    vpshufb ymm1,ymm0,ymm14
    vpshufb ymm2,ymm0,ymm15
    vmovdqa [rsp+30592],ymm1
    vmovdqa [rsp+30624],ymm2
    vbroadcasti128 ymm0,[rdi+48]
    vpshufb ymm1,ymm0,ymm12
    vpshufb ymm2,ymm0,ymm13
    vmovdqa [rsp+30400],ymm1
    vmovdqa [rsp+30432],ymm2
    vpshufb ymm1,ymm0,ymm14
    vpshufb ymm2,ymm0,ymm15
    vmovdqa [rsp+30656],ymm1
    vmovdqa [rsp+30688],ymm2
    mov rax,[rsp+0x30]
    cmp r12,[rax]
    jae X_NOP
WP:
    mov rcx,[rax]
    add rax,12
    mov [rsp+0x30],rax
    sub rcx,r12
    mov r10d,[rax-4]
    mov [rsp+rcx*4+0x1000],r10d
    shl r10d,8
    mov [rsp+rcx*4+0x1100],r10d
    cmp r12,[rax]
    jae WP
.p2align 5
XG1:
    mov [r13],rdx
    add r13,8
    movzx eax,byte ptr [rsi+0]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+0]
    mov ecx,[rsp+30464+rdi+0]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+0],xmm12
    movzx eax,byte ptr [rsi+1]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+4]
    mov ecx,[rsp+30464+rdi+4]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+4],xmm12
    movzx eax,byte ptr [rsi+2]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+8]
    mov ecx,[rsp+30464+rdi+8]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+8],xmm12
    movzx eax,byte ptr [rsi+3]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+12]
    mov ecx,[rsp+30464+rdi+12]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+12],xmm12
    movzx eax,byte ptr [rsi+4]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+16]
    mov ecx,[rsp+30464+rdi+16]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+16],xmm12
    movzx eax,byte ptr [rsi+5]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+20]
    mov ecx,[rsp+30464+rdi+20]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+20],xmm12
    movzx eax,byte ptr [rsi+6]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+24]
    mov ecx,[rsp+30464+rdi+24]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+24],xmm12
    movzx eax,byte ptr [rsi+7]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+28]
    mov ecx,[rsp+30464+rdi+28]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+28],xmm12
    add rsi,8
    add rdi,32
    add r8,32
    cmp r8,r9
    jb XG1
.p2align 5
XF1:
    mov [r13],rdx
    add r13,8
    movzx eax,byte ptr [rsi+0]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+0]
    mov ecx,[rsp+30464+rdi+0]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+0],xmm12
    vmovdqa ymm15,[rbx]
    vpcmpgtb ymm14,ymm15,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx eax,byte ptr [rsi+1]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+4]
    mov ecx,[rsp+30464+rdi+4]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+4],xmm12
    vpcmpgtb ymm14,ymm15,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx eax,byte ptr [rsi+2]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+8]
    mov ecx,[rsp+30464+rdi+8]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+8],xmm12
    vpcmpgtb ymm14,ymm15,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx eax,byte ptr [rsi+3]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+12]
    mov ecx,[rsp+30464+rdi+12]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+12],xmm12
    vpcmpgtb ymm14,ymm15,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx eax,byte ptr [rsi+4]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+16]
    mov ecx,[rsp+30464+rdi+16]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+16],xmm12
    vpcmpgtb ymm14,ymm15,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx eax,byte ptr [rsi+5]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+20]
    mov ecx,[rsp+30464+rdi+20]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+20],xmm12
    vpcmpgtb ymm14,ymm15,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx eax,byte ptr [rsi+6]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+24]
    mov ecx,[rsp+30464+rdi+24]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+24],xmm12
    vpcmpgtb ymm14,ymm15,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx eax,byte ptr [rsi+7]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+28]
    mov ecx,[rsp+30464+rdi+28]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+28],xmm12
    vpcmpgtb ymm14,ymm15,ymm7
    vpaddb ymm7,ymm7,ymm14
    add rsi,8
    add rdi,32
    add r8,32
    sub rbx,32
    cmp r8,r9
    jb XF1
.p2align 5
XG2:
    mov [r13],rdx
    add r13,8
    movzx eax,word ptr [rsi+0]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+0]
    mov ecx,[rsp+30464+rdi+0]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+0],xmm12
    movzx eax,word ptr [rsi+2]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+4]
    mov ecx,[rsp+30464+rdi+4]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+4],xmm12
    movzx eax,word ptr [rsi+4]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+8]
    mov ecx,[rsp+30464+rdi+8]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+8],xmm12
    movzx eax,word ptr [rsi+6]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+12]
    mov ecx,[rsp+30464+rdi+12]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+12],xmm12
    movzx eax,word ptr [rsi+8]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+16]
    mov ecx,[rsp+30464+rdi+16]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+16],xmm12
    movzx eax,word ptr [rsi+10]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+20]
    mov ecx,[rsp+30464+rdi+20]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+20],xmm12
    movzx eax,word ptr [rsi+12]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+24]
    mov ecx,[rsp+30464+rdi+24]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+24],xmm12
    movzx eax,word ptr [rsi+14]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+28]
    mov ecx,[rsp+30464+rdi+28]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+28],xmm12
    add rsi,16
    add rdi,32
    add r8,32
    cmp r8,r9
    jb XG2
.p2align 5
XF2:
    mov [r13],rdx
    add r13,8
    movzx eax,word ptr [rsi+0]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+0]
    mov ecx,[rsp+30464+rdi+0]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+0],xmm12
    vmovdqa ymm15,[rbx]
    vpaddsb ymm14,ymm15,ymm8
    vpcmpgtb ymm14,ymm14,ymm0
    vpaddb ymm0,ymm0,ymm14
    movzx eax,word ptr [rsi+2]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+4]
    mov ecx,[rsp+30464+rdi+4]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+4],xmm12
    vpaddsb ymm14,ymm15,ymm9
    vpcmpgtb ymm14,ymm14,ymm1
    vpaddb ymm1,ymm1,ymm14
    movzx eax,word ptr [rsi+4]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+8]
    mov ecx,[rsp+30464+rdi+8]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+8],xmm12
    vpaddsb ymm14,ymm15,ymm10
    vpcmpgtb ymm14,ymm14,ymm2
    vpaddb ymm2,ymm2,ymm14
    movzx eax,word ptr [rsi+6]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+12]
    mov ecx,[rsp+30464+rdi+12]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+12],xmm12
    vpaddsb ymm14,ymm15,ymm11
    vpcmpgtb ymm14,ymm14,ymm3
    vpaddb ymm3,ymm3,ymm14
    movzx eax,word ptr [rsi+8]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+16]
    mov ecx,[rsp+30464+rdi+16]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+16],xmm12
    vpaddsb ymm14,ymm15,[rsp+17152]
    vpcmpgtb ymm14,ymm14,ymm4
    vpaddb ymm4,ymm4,ymm14
    movzx eax,word ptr [rsi+10]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+20]
    mov ecx,[rsp+30464+rdi+20]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+20],xmm12
    vpaddsb ymm14,ymm15,[rsp+17184]
    vpcmpgtb ymm14,ymm14,ymm5
    vpaddb ymm5,ymm5,ymm14
    movzx eax,word ptr [rsi+12]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+24]
    mov ecx,[rsp+30464+rdi+24]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+24],xmm12
    vpaddsb ymm14,ymm15,[rsp+17216]
    vpcmpgtb ymm14,ymm14,ymm6
    vpaddb ymm6,ymm6,ymm14
    movzx eax,word ptr [rsi+14]
    vpbroadcastd ymm12,dword ptr [rbp+rax*4]
    mov byte ptr [r10+rax],r15b
    vpaddd ymm14,ymm12,ymm13
    vmovdqu [rdx],ymm14
    vpaddd xmm12,xmm12,[rsp+30208+rdi+28]
    mov ecx,[rsp+30464+rdi+28]
    lea rdx,[rdx+rcx*4]
    vmovd dword ptr [r8+28],xmm12
    vpaddsb ymm14,ymm15,[rsp+17248]
    vpcmpgtb ymm14,ymm14,ymm7
    vpaddb ymm7,ymm7,ymm14
    add rsi,16
    add rdi,32
    add r8,32
    sub rbx,32
    cmp r8,r9
    jb XF2
H0:
    vmovdqu ymm0,[rsi]
    vpcmpgtb ymm0,ymm0,ymm13
    vpmovmskb eax,ymm0
    vmovdqu ymm0,[rsi+32]
    vpcmpgtb ymm0,ymm0,ymm13
    vpmovmskb ecx,ymm0
    shl rcx,32
    or rax,rcx
    je H9
.p2align 5
H1:
    tzcnt rcx,rax
    blsr rax,rax
    mov edx,ecx
    shr edx,3
    mov rdi,[rsp+rdx*8+0x900]
    mov rbp,[rsi+rdx*8]
    lea r8d,[rcx*8]
    and r8d,56
    bzhi rbp,rbp,r8
    vmovq xmm0,rbp
    vpsadbw xmm0,xmm0,xmm12
    vmovd ebp,xmm0
    lea rdi,[rdi+rbp*4]
    mov edx,[rsp+rcx*4+0x600]
    vpbroadcastd ymm0,[rdi]
    vpaddd ymm0,ymm0,ymm15
    mov ebp,edx
    shl ebp,8
    vmovd xmm2,ebp
    vpbroadcastd ymm2,xmm2
    vpaddd ymm2,ymm2,ymm0
    vmovdqu [rdi+rdx*4-32],ymm2
    cmp edx,16
    ja H3
H2:
    test rax,rax
    jne H1
H3:
    add rdi,32
    sub edx,8
    vpaddd ymm1,ymm0,ymm10
.p2align 5
H4:
    vmovdqu [rdi],ymm1
    vpaddd ymm1,ymm1,ymm10
    add rdi,32
    sub edx,8
    cmp edx,8
    ja H4
H5:
    jmp H2
.p2align 5
I1:
    tzcnt rcx,rax
    blsr rax,rax
    mov edx,ecx
    shr edx,3
    mov rdi,[rsp+rdx*8+0x900]
    mov rbp,[rsi+rdx*8]
    lea r8d,[rcx*8]
    and r8d,56
    bzhi rbp,rbp,r8
    vmovq xmm0,rbp
    vpsadbw xmm0,xmm0,xmm12
    vmovd ebp,xmm0
    lea rdi,[rdi+rbp*4]
    mov edx,[rsp+rcx*4+0x600]
    vpbroadcastd ymm0,[rdi]
    vpaddd ymm0,ymm0,ymm15
    lea ecx,[rdx-8]
    cmp ecx,8
    cmova ecx,r14d
    mov r9d,ecx
    shl r9d,8
    vmovd xmm1,r9d
    vpbroadcastd ymm1,xmm1
    vpaddd ymm1,ymm1,ymm0
    vmovdqu [rdi+rcx*4],ymm1
    mov ebp,edx
    shl ebp,8
    vmovd xmm2,ebp
    vpbroadcastd ymm2,xmm2
    vpaddd ymm2,ymm2,ymm0
    vmovdqu [rdi+rdx*4-32],ymm2
    cmp edx,24
    ja I3
I2:
    test rax,rax
    jne I1
I3:
    add rdi,64
    sub edx,16
    vpaddd ymm1,ymm0,ymm10
.p2align 5
I4:
    vmovdqu [rdi],ymm1
    vpaddd ymm1,ymm1,ymm10
    add rdi,32
    sub edx,8
    cmp edx,8
    ja I4
I5:
    jmp I2
H9:
    nop
END:
    nop
