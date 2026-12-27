.intel_syntax noprefix
.p2align 5
turn:
    vpand ymm2, ymm6, ymmword ptr [r12 + r13 + 20480]
    vpmaddubsw ymm2, ymm2, ymm9
    vpunpcklwd ymm3, ymm2, ymm2
    vmovdqa ymmword ptr [r12 + 13312], ymm3
    vpunpckhwd ymm2, ymm2, ymm2
    vmovdqa ymmword ptr [r12 + 13312+32], ymm2
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20481]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13312]
    jc full0
back0:
    vpbroadcastd ymm2, dword ptr [r12 + 13312]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26624], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end0
on0:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20483]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13316]
    jc full1
back1:
    vpbroadcastd ymm2, dword ptr [r12 + 13316]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26628], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end1
on1:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20485]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13320]
    jc full2
back2:
    vpbroadcastd ymm2, dword ptr [r12 + 13320]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26632], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end2
on2:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20487]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13324]
    jc full3
back3:
    vpbroadcastd ymm2, dword ptr [r12 + 13324]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26636], eax
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20489]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13344]
    jc full4
back4:
    vpbroadcastd ymm2, dword ptr [r12 + 13344]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26640], eax
    shrx rax, r8, r10
    mov rbp, qword ptr [rsi]
    bswap rbp
    andn rbx, r9, qword ptr [rsp + 8]
    shrx rbp, rbp, rbx
    or r8, rbp
    rorx rbx, r9, 3
    and ebx, 7
    add rsi, rbx
    and r9, -57
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end3
    test ebp, ebp
    jz odd3
on3:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20491]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13348]
    jc full5
back5:
    vpbroadcastd ymm2, dword ptr [r12 + 13348]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26644], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end4
on4:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20493]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13352]
    jc full6
back6:
    vpbroadcastd ymm2, dword ptr [r12 + 13352]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26648], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end5
on5:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20495]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13356]
    jc full7
back7:
    vpbroadcastd ymm2, dword ptr [r12 + 13356]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26652], eax
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20497]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13328]
    jc full8
back8:
    vpbroadcastd ymm2, dword ptr [r12 + 13328]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26656], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end6
on6:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20499]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13332]
    jc full9
back9:
    vpbroadcastd ymm2, dword ptr [r12 + 13332]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26660], eax
    shrx rax, r8, r10
    mov rbp, qword ptr [rsi]
    bswap rbp
    andn rbx, r9, qword ptr [rsp + 8]
    shrx rbp, rbp, rbx
    or r8, rbp
    rorx rbx, r9, 3
    and ebx, 7
    add rsi, rbx
    and r9, -57
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end7
    test ebp, ebp
    jz odd7
on7:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20501]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13336]
    jc full10
back10:
    vpbroadcastd ymm2, dword ptr [r12 + 13336]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26664], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end8
on8:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20503]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13340]
    jc full11
back11:
    vpbroadcastd ymm2, dword ptr [r12 + 13340]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26668], eax
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20505]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13360]
    jc full12
back12:
    vpbroadcastd ymm2, dword ptr [r12 + 13360]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26672], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end9
on9:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20507]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13364]
    jc full13
back13:
    vpbroadcastd ymm2, dword ptr [r12 + 13364]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26676], eax
    shrx rax, r8, r10
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end10
on10:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20509]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13368]
    jc full14
back14:
    vpbroadcastd ymm2, dword ptr [r12 + 13368]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26680], eax
    shrx rax, r8, r10
    mov rbp, qword ptr [rsi]
    bswap rbp
    andn rbx, r9, qword ptr [rsp + 8]
    shrx rbp, rbp, rbx
    or r8, rbp
    rorx rbx, r9, 3
    and ebx, 7
    add rsi, rbx
    and r9, -57
    movzx ebp, byte ptr [r10 + rax*4 - 54]
    mov eax, dword ptr [r10 + rax*4 - 53]
    shlx r8, r8, rbp
    sarx rbx, r9, rcx
    mov dword ptr [r11 + rbx], eax
    add r9, rbp
    jc end11
    test ebp, ebp
    jz odd11
on11:
    vpbroadcastb ymm2, byte ptr [r12 + r13 + 20511]
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb ymm0, ymm0, ymm2
    vpandn ymm0, ymm3, ymm0
    vpmovmskb ebx, ymm3
    tzcnt ebx, ebx
    mov eax, dword ptr [r12 + 4*rbx]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add al, byte ptr [r12 + 13372]
    jc full15
back15:
    vpbroadcastd ymm2, dword ptr [r12 + 13372]
    vpaddw ymm1, ymm1, ymm2
    mov dword ptr [r12 + 4*rbx], eax
    mov dword ptr [r12 + 2*r13 + 26684], eax
    add r13, 32
    cmp r13, qword ptr [rsp + 64]
    jb turn
    ud2
end0: jmp on0
end1: jmp on1
end2: jmp on2
end3: jmp on3
end4: jmp on4
end5: jmp on5
end6: jmp on6
end7: jmp on7
end8: jmp on8
end9: jmp on9
end10: jmp on10
end11: jmp on11
odd3: jmp on3
odd7: jmp on7
odd11: jmp on11
full0: jmp back0
full1: jmp back1
full2: jmp back2
full3: jmp back3
full4: jmp back4
full5: jmp back5
full6: jmp back6
full7: jmp back7
full8: jmp back8
full9: jmp back9
full10: jmp back10
full11: jmp back11
full12: jmp back12
full13: jmp back13
full14: jmp back14
full15: jmp back15
