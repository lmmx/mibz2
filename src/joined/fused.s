# A block's lookups and its own literal front in one loop, and a lane that stops at a goal. Intel syntax; System V calling convention;
# AVX2, BMI1, BMI2 and LZCNT. It stands behind `lanes.s`, whose macros it uses. `FUSED local, name, far` at the end of the assembly makes
# `name_turns` and `name_goal`: `local` as for `LANE`, `far` the function that `DEEP` calls.
#
# Four lookups wait for each other all the way; sixteen literals of `append` (dense.rs) wait for little. A turn is twelve of the first and
# sixteen of the second by turns, so that each fills the other's gaps. They share no value: no scratch register is live between a lookup and
# a literal, and neither is ever left half done but by its own rare ways, which come back to where they left.
#
# The lane, as in lanes.s:   r8 buf   r9 acc   r10 tab   r11 stop   r14 inp   r15 six       scratch rax, rbx, rbp
# The literals:              r13 the turn's pairs        rcx the turn's log                 scratch rax, rdx, ymm2, ymm3
#                            (in DEEP also rbx, rbp, r12, ymm4, ymm5)
#                            rsi `State::slots`, from which all of `State` is reached; the turn's widths stand right before it
#                            rdi the queues' buffer less `LEAD`
#                            ymm0 `P`   ymm1 the next 16 ranks   ymm6, ymm7 constants
# Frame, 72 bytes: [rsp] the `Turns`, [rsp + 8] all ones, [rsp + 16] the lane's six (lanes.s, `fr`), [rsp + 64] the end of the pairs. It
# leaves rsp a multiple of 16, which the call in DEEP wants.
#
# `name_turns` returns in rax why it stopped: 8 after the turn that reached the end of the pairs, else what the lane says (lanes.s: 4 its
# guard, 0 an entry that is not for the loop). `Turns` then has the lane, exact to the bit, and the first pair and log entry not done.
#
# No block with a symbol 256 comes here (`made_beside` in dense.rs), so neither loop has the way for it.

# Literal `i` of a turn: `append`'s `literal`, its width's word at `w` from `slots`. The list step is over before the carry is tested, and
# nothing after the test is done.
.macro LITERAL i, w, name, top
    vpbroadcastb ymm2, byte ptr [r13 + 2*\i + 1]    # its rank
    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb  ymm0, ymm0, ymm2                        # every byte before it one place on
    vpandn  ymm0, ymm3, ymm0                        # and its own to the front
    vpmovmskb edx, ymm3
    tzcnt   edx, edx                                # its slot; 32 if it has none
    PAD     \top, 8, 22, 2
    mov     eax, dword ptr [rsi + 4*rdx]            # the slot's cursor
    PAD     \top, 5, 22, 1
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add     al, byte ptr [rsi + \w]
    jc      \name\()_full
\name\()_on:
    vpbroadcastd ymm2, dword ptr [rsi + \w]
\name\()_deep:
    vpaddw  ymm1, ymm1, ymm2
    mov     dword ptr [rsi + 4*rdx], eax
    mov     dword ptr [rcx + 4*\i], eax
.endm

# Its carry (`append`'s `full`): a quarter of a chunk is full, and the next begins; or the chunk is, or the literal has no slot
.macro CARRY i, name, deep
\name\()_full:
    add     eax, 256
    test    eax, 768
    jnz     \name\()_on
    lea     rbx, [r13 + 2*\i]
    call    \deep
    jmp     \name\()_deep
.endm

# Lookup `k` of a turn; LOOKR the fourth of a batch, with the refill
.macro LOOK k, p
    STEP    r8, r9, r10, r11, r14, \p\()a\k, 16, \p\()top, 0, 0, r15
.endm
.macro LOOKR k, p
    STEP    r8, r9, r10, r11, r14, \p\()a\k, 16, \p\()top, 1, 0, r15
.endm

# Its rare ways. They return behind it, or leave the turn, in which `done` literals stand before it
.macro RARE k, done, p
    RUNEND  r8, r9, r10, r11, r14, \p\()a\k, 16, 0, \p\()a\k\()_out
\p\()a\k\()_out:
    mov     edx, \done
    jmp     \p\()left
.endm
.macro RARER k, done, p
    ODD     r8, r9, r10, r11, r14, \p\()a\k, 16, 0, \p\()a\k\()_out, , 0
    RARE    \k, \done, \p
.endm

# A literal whose sum carried where no quarter ends (`append`'s 91 to 94): its rank is past the slots, or its chunk full.
# In: rbx its pair, edx its slot or 32; its list step is done. Out: edx its slot, eax its cursor, ymm2 its width in every word; its ranks
# are stored. A rank of 32 to 95 with room is done here: its byte takes the slot whose byte has passed the last place, and the tail moves on
# by one, up to where that byte was. The rest is `far`'s. The numbers are from `slots` to other fields of `State`, and dense.rs asserts
# them.
.macro DEEP p, far, list=-160, next=-96, name=288, tail=352, by=14432, deep=34552
    .p2align 6
\p\()deep:
    .cfi_startproc
    movzx   ebp, byte ptr [rbx + 1]
    cmp     edx, 32
    jb      \p\()far
    cmp     ebp, 96
    jae     \p\()far
    cmp     ebp, 64
    adc     dword ptr [rsi + \deep], 0
    vpcmpeqb ymm3, ymm0, ymmword ptr [rip + \p\()c32]
    vpandn  ymm0, ymm3, ymm0
    vpmovmskb edx, ymm3
    tzcnt   edx, edx
    vpbroadcastb ymm2, byte ptr [rbx + 1]
    vmovdqu ymm4, ymmword ptr [rsi + \tail - 1]
    vmovdqu ymm5, ymmword ptr [rsi + \tail + 31]
    vpsubb  ymm3, ymm2, ymmword ptr [rip + \p\()k1]
    vpblendvb ymm4, ymm4, ymmword ptr [rsi + \tail], ymm3
    vpsubb  ymm3, ymm3, ymmword ptr [rip + \p\()c32]
    vpblendvb ymm5, ymm5, ymmword ptr [rsi + \tail + 32], ymm3
    movzx   ebp, byte ptr [rsi + rbp + \tail - 32]
    movzx   r12d, byte ptr [rsi + rdx + \name]
    vmovdqu ymmword ptr [rsi + \tail], ymm4
    vmovdqu ymmword ptr [rsi + \tail + 32], ymm5
    mov     byte ptr [rsi + \tail], r12b
    mov     byte ptr [rsi + rdx + \name], bpl
    mov     eax, dword ptr [rsi + 4*rdx]
    mov     dword ptr [rsi + 4*r12 + \by], eax
    mov     eax, dword ptr [rsi + 4*rbp + \by]
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    movzx   ebp, byte ptr [rbx]
    vmovd   xmm2, ebp
    vpbroadcastw ymm2, xmm2
    add     al, bpl
    jc      \p\()quarter
    ret
\p\()quarter:
    add     eax, 256
    test    eax, 768
    jz      \p\()chunk
    ret
\p\()chunk:                             # as one that had its slot, from the cursor before
    sub     eax, ebp
    mov     dword ptr [rsi + 4*rdx], eax
\p\()far:
.irp reg, rcx, rsi, rdi, r8, r9, r10, r11
    PUSH    \reg
.endr
    vmovdqa ymmword ptr [rsi + \list], ymm0
    vmovdqa ymmword ptr [rsi + \next], ymm1
    xchg    rdi, rsi                    # `slots` and the buffer; edx is the slot
    mov     rcx, rbx
    call    \far                        # the cursor in rax, the slot in rdx
.irp reg, r11, r10, r9, r8, rdi, rsi, rcx
    pop     \reg
    .cfi_adjust_cfa_offset -8
    .cfi_restore \reg
.endr
    vmovdqa ymm6, ymmword ptr [rip + \p\()both]
    vmovdqa ymm7, ymmword ptr [rip + \p\()ones]
    vmovdqa ymm0, ymmword ptr [rsi + \list]
    vmovdqa ymm1, ymmword ptr [rsi + \next]
    movzx   ebp, byte ptr [rbx]
    vmovd   xmm2, ebp
    vpbroadcastw ymm2, xmm2
    ret
    .cfi_endproc

    .pushsection .rodata
    .p2align 5
\p\()both:                              # of a pair its width, and the bits of its rank that a slot's has not: with them the sum of a rank of no slot carries, whatever its width
    .fill   16, 2, 0xE0FF
\p\()ones:
    .fill   32, 1, 1
\p\()c32:
    .fill   32, 1, 32
\p\()k1:
    .byte   32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63
    .popsection
.endm

.macro TURNS p, name, list=-160, next=-96
    ENTER   \name, 72
    TAKE    r8, r9, r10, r11, r14, 16, 0
    mov     r13, qword ptr [rbx + 72]
    mov     rcx, qword ptr [rbx + 80]
    mov     rax, qword ptr [rbx + 88]
    mov     qword ptr [rsp + 64], rax
    mov     rsi, qword ptr [rbx + 96]
    mov     rdi, qword ptr [rbx + 104]
    mov     r15d, 6
    vmovdqa ymm6, ymmword ptr [rip + \p\()both]
    vmovdqa ymm7, ymmword ptr [rip + \p\()ones]
    vmovdqa ymm0, ymmword ptr [rsi + \list]
    vmovdqa ymm1, ymmword ptr [rsi + \next]
    .p2align 6
\p\()top:
    # the turn's widths, each in both halves of a word, in the order that an unpacking inside 16 bytes leaves: LITERAL's `w`
    vpand   ymm2, ymm6, ymmword ptr [r13]
    vpmaddubsw ymm2, ymm2, ymm7
    vpunpcklwd ymm3, ymm2, ymm2
    vmovdqa ymmword ptr [rsi - 64], ymm3
    vpunpckhwd ymm2, ymm2, ymm2
    vmovdqa ymmword ptr [rsi - 32], ymm2

    LOOK    0, \p
    LITERAL 0, -64, \p\()l0, \p\()top
    LOOK    1, \p
    LITERAL 1, -60, \p\()l1, \p\()top
    LOOK    2, \p
    LITERAL 2, -56, \p\()l2, \p\()top
    LITERAL 3, -52, \p\()l3, \p\()top
    LOOKR   3, \p
    LITERAL 4, -32, \p\()l4, \p\()top
    LOOK    4, \p
    LITERAL 5, -28, \p\()l5, \p\()top
    LOOK    5, \p
    LITERAL 6, -24, \p\()l6, \p\()top
    LITERAL 7, -20, \p\()l7, \p\()top
    LOOK    6, \p
    LITERAL 8, -48, \p\()l8, \p\()top
    LOOKR   7, \p
    LITERAL 9, -44, \p\()l9, \p\()top
    LOOK    8, \p
    LITERAL 10, -40, \p\()l10, \p\()top
    LITERAL 11, -36, \p\()l11, \p\()top
    LOOK    9, \p
    LITERAL 12, -16, \p\()l12, \p\()top
    LOOK    10, \p
    LITERAL 13, -12, \p\()l13, \p\()top
    LOOKR   11, \p
    LITERAL 14, -8, \p\()l14, \p\()top
    LITERAL 15, -4, \p\()l15, \p\()top

    add     r13, 32
    PAD     \p\()top, 4, 20, 1
    add     rcx, 64
    cmp     r13, qword ptr [rsp + 64]
    jb      \p\()top
    mov     eax, 8
    xor     edx, edx
\p\()left:                              # rax why; rdx the literals of this turn that are done
    lea     r13, [r13 + 2*rdx]
    lea     rcx, [rcx + 4*rdx]
    vmovdqa ymmword ptr [rsi + \list], ymm0
    vmovdqa ymmword ptr [rsi + \next], ymm1
    vzeroupper
    mov     rbx, qword ptr [rsp]
    mov     qword ptr [rbx + 72], r13
    mov     qword ptr [rbx + 80], rcx
    GIVE    r8, r9, r10, r11, r14, 16, 0
    jmp     \p\()gone

    # a lookup and the literals before it
    RARE    0, 0, \p
    RARE    1, 1, \p
    RARE    2, 2, \p
    RARER   3, 4, \p
    RARE    4, 5, \p
    RARE    5, 6, \p
    RARE    6, 8, \p
    RARER   7, 9, \p
    RARE    8, 10, \p
    RARE    9, 12, \p
    RARE    10, 13, \p
    RARER   11, 14, \p
.irp i, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15
    CARRY   \i, \p\()l\i, \p\()deep
.endr
\p\()gone:
    LEAVES  \name, 72
.endm

# The loop of `ONE` up to a goal: 8 is returned at the first run that begins there or later. (Not in the middle of a run, so it reads on by
# some hundred symbols.) It stands behind one of the first three lookups of a batch then, with more bits used than a batch may begin with:
# it is to be set up again before it goes on.
.macro GOAL p, name
    ENTER   \name, 72
    mov     rax, qword ptr [rbx + 72]
    mov     qword ptr [rsp + 64], rax
    TAKE    r8, r9, r10, r11, rsi, 16, 0
    .p2align 6
\p\()gtop:
.irp k, 0, 1, 2
    STEP    r8, r9, r10, r11, rsi, \p\()g\k, 16, \p\()gtop
.endr
    STEP    r8, r9, r10, r11, rsi, \p\()g3, 16, \p\()gtop, 1, 1
.irp k, 0, 1, 2
    RUNEND  r8, r9, r10, r11, rsi, \p\()g\k, 16, 0, \p\()gout, , 64
.endr
    RUNEND  r8, r9, r10, r11, rsi, \p\()g3, 16, 0, \p\()gout, \p\()gtop, 64
    ODD     r8, r9, r10, r11, rsi, \p\()g3, 16, 0, \p\()gout, \p\()gtop, 0
\p\()gout:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, r11, rsi, 16, 0
    LEAVES  \name, 72
.endm

.macro FUSED local, name, far
    .text
    DEEP    \local, \far
    TURNS   \local, \name\()_turns
    GOAL    \local, \name\()_goal
.endm
