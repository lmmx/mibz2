.intel_syntax noprefix
vpbroadcastb ymm1,byte ptr [rdx+0]
vpcmpeqb ymm3,ymm4,ymm1
vpmovmskb r11d,ymm3
tzcnt r11d,r11d
jb .L1
vpcmpgtb ymm5,ymm1,ymm4
vpsubb ymm4,ymm4,ymm5
vpandn ymm4,ymm3,ymm4
vpbroadcastw ymm2,word ptr [rdi+2*0]
mov r12d,[rsp+r11*8+0x540]
vpaddw ymm2,ymm2,ymm0
vmovdqu [rbx+r12*2],ymm2
add r12d,[rsi+4*0]
mov [rsp+r11*8+0x540],r12d
mov [r14+4*0],r12d
mov r13d,[rsp+r11*8+0x544]
cmp r12d,r13d
ja .L1
vpbroadcastb ymm1,byte ptr [rdx+1]
vpcmpeqb ymm3,ymm4,ymm1
vpmovmskb r11d,ymm3
tzcnt r11d,r11d
jb .L1
vpcmpgtb ymm5,ymm1,ymm4
vpsubb ymm4,ymm4,ymm5
vpandn ymm4,ymm3,ymm4
vpbroadcastw ymm2,word ptr [rdi+2*1]
mov r12d,[rsp+r11*8+0x540]
vpaddw ymm2,ymm2,ymm0
vmovdqu [rbx+r12*2],ymm2
add r12d,[rsi+4*1]
mov [rsp+r11*8+0x540],r12d
mov [r14+4*1],r12d
mov r13d,[rsp+r11*8+0x544]
cmp r12d,r13d
ja .L1
vpbroadcastb ymm1,byte ptr [rdx+2]
vpcmpeqb ymm3,ymm4,ymm1
vpmovmskb r11d,ymm3
tzcnt r11d,r11d
jb .L1
vpcmpgtb ymm5,ymm1,ymm4
vpsubb ymm4,ymm4,ymm5
vpandn ymm4,ymm3,ymm4
vpbroadcastw ymm2,word ptr [rdi+2*2]
mov r12d,[rsp+r11*8+0x540]
vpaddw ymm2,ymm2,ymm0
vmovdqu [rbx+r12*2],ymm2
add r12d,[rsi+4*2]
mov [rsp+r11*8+0x540],r12d
mov [r14+4*2],r12d
mov r13d,[rsp+r11*8+0x544]
cmp r12d,r13d
ja .L1
vpbroadcastb ymm1,byte ptr [rdx+3]
vpcmpeqb ymm3,ymm4,ymm1
vpmovmskb r11d,ymm3
tzcnt r11d,r11d
jb .L1
vpcmpgtb ymm5,ymm1,ymm4
vpsubb ymm4,ymm4,ymm5
vpandn ymm4,ymm3,ymm4
vpbroadcastw ymm2,word ptr [rdi+2*3]
mov r12d,[rsp+r11*8+0x540]
vpaddw ymm2,ymm2,ymm0
vmovdqu [rbx+r12*2],ymm2
add r12d,[rsi+4*3]
mov [rsp+r11*8+0x540],r12d
mov [r14+4*3],r12d
mov r13d,[rsp+r11*8+0x544]
cmp r12d,r13d
ja .L1
add rdx,4
add rdi,8
add rsi,16
add r14,16
cmp rdx,r15
jb .L1
.L1:
