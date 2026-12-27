# One lookup, 6 in r15 and no padding (from lanes.s, by edit_lanes.py)
.macro FSTEP buf, acc, tab, stop, inp, name, fr, top, last=0, again=0, p1=0, p2=0
    BYTES   cfe_load, 5, \tab
.ifc \stop, mem
    .set    cfe_store, 2
    .set    cfe_after, 10 + 5 + 2
.else
    BYTES   cfe_store, 4, \stop
    .set    cfe_after, 10 + cfe_store
.endif
    # (the fused pair has 9 bytes, and the last lookup has two pairs in a row)
    .set    cfe_most, 22 - 9 * \last

    shrx    rax, \buf, \tab
.if \last
    REFILL  \buf, \acc, \inp, \fr
.endif
    .fill   \p1, 1, 0x3e
    movzx   ebp, byte ptr [\tab + rax*4 - 54]
    .fill   \p2, 1, 0x3e
    mov     eax, dword ptr [\tab + rax*4 - 53]  # the three symbols, and a byte of the next entry
    shlx    \buf, \buf, rbp
    sarx    rbx, \acc, r15
.ifc \stop, mem
    add     rbx, qword ptr [rsp + \fr + 8]
    mov     dword ptr [rbx], eax
.else
    mov     dword ptr [\stop + rbx], eax
.endif
    add     \acc, rbp
    jc      \name\()_end
.if \last
    test    ebp, ebp
.if \again
    jnz     \top
    jmp     \name\()_odd
.else
    jz      \name\()_odd
.endif
.endif
\name\()_on:
.endm

# ---- the fused turns: what they share
.set FRAME, 88

.macro APPEND_IN
    mov     r13, qword ptr [rbx + 72]
    mov     rcx, qword ptr [rbx + 80]
    mov     rax, qword ptr [rbx + 88]
    mov     qword ptr [rsp + 64], rax
    mov     rsi, qword ptr [rbx + 104]
    mov     rdi, qword ptr [rbx + 112]
    mov     r15d, 6
    vmovdqa ymm6, ymmword ptr [rip + cfe_both]
    vmovdqa ymm9, ymmword ptr [rip + cfe_both64]
    vmovdqa ymm7, ymmword ptr [rip + cfe_ones]
    vmovdqa ymm0, ymmword ptr [rsi + ST_P]
    vmovdqa ymm1, ymmword ptr [rsi + ST_V]
.endm

    .section .rodata
    .p2align 5
cfe_both:
    .fill 16, 2, 0xE0FF
cfe_both64:
    .fill 16, 2, 0xC0FF
cfe_ones:
    .fill 32, 1, 1
cfe_c32:
    .fill 32, 1, 32
cfe_k1:
    .byte 32,33,34,35,36,37,38,39,40,41,42,43,44,45,46,47,48,49,50,51,52,53,54,55,56,57,58,59,60,61,62,63
    .text
    .p2align 6
# A literal whose sum carried and is not a quarter's end. In: rbx its pair, edx its slot or 32. Out: edx its slot, eax its cursor, ymm2 its width in every word;
# its list step done (as it is before the test) and its ranks stored. Uses rbp and r12. (dense.rs, 91 to 94)
cfe_deep:
    movzx   ebp, byte ptr [rbx + 1]
    cmp     edx, 32
    jb      .Ldeep_far
    cmp     ebp, 96
    jae     .Ldeep_far
    cmp     ebp, 64
    adc     dword ptr [rsi + ST_DEEP], 0
    vpcmpeqb ymm3, ymm0, ymmword ptr [rip + cfe_c32]
    vpandn  ymm0, ymm3, ymm0
    vpmovmskb edx, ymm3
    tzcnt   edx, edx
    vpbroadcastb ymm2, byte ptr [rbx + 1]
    vmovdqu ymm4, ymmword ptr [rsi + ST_TAIL - 1]
    vmovdqu ymm5, ymmword ptr [rsi + ST_TAIL + 31]
    vpsubb  ymm3, ymm2, ymmword ptr [rip + cfe_k1]
    vpblendvb ymm4, ymm4, ymmword ptr [rsi + ST_TAIL], ymm3
    vpsubb  ymm3, ymm3, ymmword ptr [rip + cfe_c32]
    vpblendvb ymm5, ymm5, ymmword ptr [rsi + ST_TAIL + 32], ymm3
    movzx   ebp, byte ptr [rsi + rbp + ST_TAIL - 32]
    movzx   r12d, byte ptr [rsi + rdx + ST_NAME]
    vmovdqu ymmword ptr [rsi + ST_TAIL], ymm4
    vmovdqu ymmword ptr [rsi + ST_TAIL + 32], ymm5
    mov     byte ptr [rsi + ST_TAIL], r12b
    mov     byte ptr [rsi + rdx + ST_NAME], bpl
    mov     eax, dword ptr [rsi + 4*rdx]
    mov     dword ptr [rsi + 4*r12 + ST_BY], eax
    mov     eax, dword ptr [rsi + 4*rbp + ST_BY]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    movzx   ebp, byte ptr [rbx]
    vmovd   xmm2, ebp
    vpbroadcastw ymm2, xmm2
    add     al, bpl
    jc      .Ldeep_carry
    ret
.Ldeep_carry:
    add     eax, 256
    test    eax, 768
    jz      .Ldeep_full
    ret
.Ldeep_full:
    sub     eax, ebp
    mov     dword ptr [rsi + 4*rdx], eax
.Ldeep_far:                             # the chunk is full, or the rank past 95: in Rust
    push    rcx
    push    rsi
    push    rdi
    push    r8
    push    r9
    push    r10
    push    r11
    vmovdqa ymmword ptr [rsi + ST_P], ymm0
    vmovdqa ymmword ptr [rsi + ST_V], ymm1
    mov     rax, rsi
    mov     rsi, rdi
    mov     rdi, rax
    mov     rcx, rbx
    call    cfe_cold
    pop     r11
    pop     r10
    pop     r9
    pop     r8
    pop     rdi
    pop     rsi
    pop     rcx
    vmovdqa ymm6, ymmword ptr [rip + cfe_both]
    vmovdqa ymm7, ymmword ptr [rip + cfe_ones]
    vmovdqa ymm0, ymmword ptr [rsi + ST_P]
    vmovdqa ymm1, ymmword ptr [rsi + ST_V]
    movzx   ebp, byte ptr [rbx]
    vmovd   xmm2, ebp
    vpbroadcastw ymm2, xmm2
    ret
# The same with 64 slots: all of it in Rust
cfe_deep64:
    push    rcx
    push    rsi
    push    rdi
    push    r8
    push    r9
    push    r10
    push    r11
    vmovdqa ymmword ptr [rsi + ST_P], ymm0
    vmovdqa ymmword ptr [rsi + ST_P + 32], ymm4
    vmovdqa ymmword ptr [rsi + ST_V], ymm1
    mov     rax, rsi
    mov     rsi, rdi
    mov     rdi, rax
    mov     rcx, rbx
    call    cfe_cold64
    pop     r11
    pop     r10
    pop     r9
    pop     r8
    pop     rdi
    pop     rsi
    pop     rcx
    vmovdqa ymm9, ymmword ptr [rip + cfe_both64]
    vmovdqa ymm7, ymmword ptr [rip + cfe_ones]
    vmovdqa ymm0, ymmword ptr [rsi + ST_P]
    vmovdqa ymm4, ymmword ptr [rsi + ST_P + 32]
    vmovdqa ymm1, ymmword ptr [rsi + ST_V]
    movzx   ebp, byte ptr [rbx]
    vmovd   xmm2, ebp
    vpbroadcastw ymm2, xmm2
    ret
