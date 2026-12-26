.intel_syntax noprefix
movzx r11d,byte ptr [rdx+0]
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
movzx r11d,byte ptr [rdx+1]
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
movzx r11d,byte ptr [rdx+2]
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
movzx r11d,byte ptr [rdx+3]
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
