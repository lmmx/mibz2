# The lookup loops of one lane and of two. Intel syntax; System V calling convention; BMI1 and BMI2.
#
# Lane 0: r8 buf, r9 acc, r10 tab, r11 stop, rsi inp. Lane 1: r12, r13, r14, r15, rdi. rcx = 6 and rdx = -1 throughout;
# rax, rbx, rbp are scratch. rsp holds the frame: [rsp] the `Regs`, then for each lane 32 bytes: next, trees, end, marks.
#
# buf   the next bits, first bit highest; 63 - k of them for certain, those below right or zero
# acc   (where the next symbol goes - stop) * 64 + k: negative until the run is over
# tab   the table's address + 54, so that its low six bits are the shift that leaves the root's ten bits
# stop  the address of the run's end
# inp   the next byte to load: the next bit is bit 8 * inp - 63 + k
#
# Bits: a refill leaves k <= 7. It stands inside the fourth lookup of a batch, after the root index is taken and before the bits are
# dropped, so a batch begins with k <= 7 + 10 (7 + 16 after a long code), and k <= 53 when the fourth lookup takes its ten bits: they are
# there. A run end within a batch only makes k smaller. A long code reads 20 bits right after a refill. What makes the loads
# and stores stay in their buffers is said in lanes.rs.

.macro REFILL buf, acc, accd, inp
    mov     rbp, qword ptr [\inp]
    bswap   rbp
    andn    rbx, \acc, rdx              # 63 - k in the low six bits, all that shrx reads
    shrx    rbp, rbp, rbx
    or      \buf, rbp
    rorx    ebx, \accd, 3
    and     ebx, 7                      # k / 8: whole bytes used
    add     \inp, rbx
    and     \acc, -57                   # k %= 8
.endm

# One lookup: up to three symbols stored, acc moved past them, or nothing moved at all (an entry whose low byte is 0).
# The add carries when the run's end is reached.
.macro STEP buf, acc, accd, tab, stop, inp, name, refill, top
    shrx    rax, \buf, \tab
    mov     eax, dword ptr [\tab + rax*4 - 54]
.if \refill
    REFILL  \buf, \acc, \accd, \inp
.endif
    movzx   ebp, al
    shlx    \buf, \buf, rax
    sarx    rbx, \acc, rcx
    bswap   eax                         # (ports 0 and 6 are short: shifts and branches go there, and this does not)
    mov     dword ptr [\stop + rbx], eax
    add     \acc, rbp
    jc      \name\()_end
.if \refill
    test    ebp, ebp
.ifb \top
    jz      \name\()_odd
\name\()_on:
.else
    jnz     \top
    jmp     \name\()_odd
.equiv \name\()_on, \top
.endif
.else
\name\()_on:
.endif
.endm

# The run is over; the last lookup may have gone 1 or 2 symbols past it. Take their bits back, start the next run at the exact bit.
# In: eax the symbols just stored, rbx where (from stop: -1 to -3, the symbols that count), acc = surplus * 64 + k. No branch but the guard's.
.macro RUNEND buf, acc, accd, tab, tabd, stop, inp, name, frame, guard
\name\()_end:
    neg     ebx
    shl     ebx, 3
    shrx    eax, eax, ebx               # the surplus ones
    movzx   ebx, al
    movzx   eax, ah
    movzx   ebx, byte ptr [\tab + rbx + 4096 - 54]
    movzx   eax, byte ptr [\tab + rax + 4096 - 54]
    xor     ebp, ebp
    cmp     \acc, 128
    cmovb   eax, ebp                    # fewer than two
    cmp     \acc, 64
    cmovb   ebx, ebp                    # none
    add     eax, ebx
    and     \accd, 63
    sub     \accd, eax                  # k without them (k holds the last lookup's bits, so not below 0)
    mov     \buf, qword ptr [\inp - 8]  # the 8 bytes before inp hold every bit that buf had, and those
    bswap   \buf
    add     \buf, \buf                  # (they end 64 bits before inp, and the next bit is 63 - k before it)
    shlx    \buf, \buf, \acc
    mov     rbp, qword ptr [rsp + \frame]
    mov     \tabd, dword ptr [rbp]
    mov     ebx, dword ptr [rbp + 4]    # symbols
    add     rbp, 8
    mov     qword ptr [rsp + \frame], rbp
    add     \tab, qword ptr [rsp + \frame + 8]
    add     \stop, rbx
    lea     rax, [\inp + rbx*4]         # 200 bytes a group: a group reads 125 at most
    shl     ebx, 6
    sub     \acc, rbx
    cmp     rax, qword ptr [rsp + \frame + 16]
    jbe     \name\()_on
    mov     eax, \guard
    jmp     \name\()_out
.endm

# The lane stands still: a code over ten bits (one symbol, by the second level), or something that is not for this loop.
# In: eax the entry's data, rbx where the next symbol goes (from stop).
.macro ODD buf, acc, accd, tab, stop, inp, name, look, frame
\name\()_odd:
    mov     rbp, \buf
    shl     rbp, 10
    shrx    rbp, rbp, rax               # the d bits after the ten
    shr     eax, 8
    add     eax, ebp
    movzx   eax, word ptr [\tab + rax*2 + 4352 - 54]
    movzx   ebp, al
    test    ebp, ebp
    jz      \name\()_look
    shlx    \buf, \buf, rax
    shr     eax, 8
    mov     byte ptr [\stop + rbx], al
    add     \acc, rbp
    cmp     ebp, 64 + 17                # 56 bits or more before; up to 16 used leave the 40 that a batch needs
    jae     \name\()_long
\name\()_full:
    test    \acc, \acc
    js      \name\()_on
    jmp     \name\()_end                # (one symbol, so none to take back, whatever rbx holds)
\name\()_long:
    REFILL  \buf, \acc, \accd, \inp
    jmp     \name\()_full
\name\()_look:
    shr     eax, 8
    jnz     \name\()_256
    mov     eax, \look
    jmp     \name\()_out
\name\()_256:                          # symbol 256, eax its bits: a stand-in stored, and where it stands noted
    shlx    \buf, \buf, rax
    lea     \acc, [\acc + rax + 64]
    lea     rax, [\stop + rbx]
    mov     byte ptr [rax], 255
    mov     rbp, qword ptr [rsp + \frame + 24]
    mov     dword ptr [rbp], eax
    add     rbp, 4
    mov     qword ptr [rsp + \frame + 24], rbp
    xor     eax, eax
    jmp     \name\()_long
.endm

.macro ENTER
    push    rbx
    push    rbp
    push    r12
    push    r13
    push    r14
    push    r15
    sub     rsp, 72
    mov     qword ptr [rsp], rdi
.endm

.macro LEAVE_
    add     rsp, 72
    pop     r15
    pop     r14
    pop     r13
    pop     r12
    pop     rbp
    pop     rbx
    ret
.endm

.macro TAKE buf, acc, tab, stop, inp, frame, at
    mov     rax, qword ptr [rbx + \at + 40]
    mov     qword ptr [rsp + \frame], rax
    mov     rax, qword ptr [rbx + \at + 48]
    mov     qword ptr [rsp + \frame + 8], rax
    mov     rax, qword ptr [rbx + \at + 56]
    mov     qword ptr [rsp + \frame + 16], rax
    mov     rax, qword ptr [rbx + \at + 64]
    mov     qword ptr [rsp + \frame + 24], rax
    mov     \buf, qword ptr [rbx + \at]
    mov     \acc, qword ptr [rbx + \at + 8]
    mov     \tab, qword ptr [rbx + \at + 16]
    mov     \stop, qword ptr [rbx + \at + 24]
    mov     \inp, qword ptr [rbx + \at + 32]
.endm

.macro GIVE buf, acc, tab, stop, inp, frame, at
    mov     qword ptr [rbx + \at], \buf
    mov     qword ptr [rbx + \at + 8], \acc
    mov     qword ptr [rbx + \at + 16], \tab
    mov     qword ptr [rbx + \at + 24], \stop
    mov     qword ptr [rbx + \at + 32], \inp
    mov     rcx, qword ptr [rsp + \frame]
    mov     qword ptr [rbx + \at + 40], rcx
    mov     rcx, qword ptr [rsp + \frame + 24]
    mov     qword ptr [rbx + \at + 64], rcx
.endm

.text
.p2align 6
.globl cfe_lane_one
.type cfe_lane_one, @function
cfe_lane_one:
    ENTER
    mov     rbx, rdi
    TAKE    r8, r9, r10, r11, rsi, 8, 0
    mov     rdx, -1
    mov     ecx, 6
.p2align 6
.Lo_top:
    STEP    r8, r9, r9d, r10, r11, rsi, .Lo0, 0
    STEP    r8, r9, r9d, r10, r11, rsi, .Lo1, 0
    STEP    r8, r9, r9d, r10, r11, rsi, .Lo2, 0
    STEP    r8, r9, r9d, r10, r11, rsi, .Lo3, 1, .Lo_top
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .Lo0, 8, 2
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .Lo1, 8, 2
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .Lo2, 8, 2
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .Lo3, 8, 2
    ODD     r8, r9, r9d, r10, r11, rsi, .Lo3, 0, 8
.Lo0_out:
.Lo1_out:
.Lo2_out:
.Lo3_out:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, r11, rsi, 8, 0
    LEAVE_
.size cfe_lane_one, . - cfe_lane_one

.p2align 6
.globl cfe_lane_two
.type cfe_lane_two, @function
cfe_lane_two:
    ENTER
    mov     rbx, rdi
    TAKE    r8, r9, r10, r11, rsi, 8, 0
    TAKE    r12, r13, r14, r15, rdi, 40, 72
    mov     rdx, -1
    mov     ecx, 6
.p2align 6
.Lt_top:
    STEP    r8, r9, r9d, r10, r11, rsi, .La0, 0
    STEP    r12, r13, r13d, r14, r15, rdi, .Lb0, 0
    STEP    r8, r9, r9d, r10, r11, rsi, .La1, 0
    STEP    r12, r13, r13d, r14, r15, rdi, .Lb1, 0
    STEP    r8, r9, r9d, r10, r11, rsi, .La2, 0
    STEP    r12, r13, r13d, r14, r15, rdi, .Lb2, 0
    STEP    r8, r9, r9d, r10, r11, rsi, .La3, 1
    STEP    r12, r13, r13d, r14, r15, rdi, .Lb3, 1, .Lt_top
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .La0, 8, 2
    RUNEND  r12, r13, r13d, r14, r14d, r15, rdi, .Lb0, 40, 3
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .La1, 8, 2
    RUNEND  r12, r13, r13d, r14, r14d, r15, rdi, .Lb1, 40, 3
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .La2, 8, 2
    RUNEND  r12, r13, r13d, r14, r14d, r15, rdi, .Lb2, 40, 3
    RUNEND  r8, r9, r9d, r10, r10d, r11, rsi, .La3, 8, 2
    RUNEND  r12, r13, r13d, r14, r14d, r15, rdi, .Lb3, 40, 3
    ODD     r8, r9, r9d, r10, r11, rsi, .La3, 0, 8
    ODD     r12, r13, r13d, r14, r15, rdi, .Lb3, 1, 40
.La0_out:
.La1_out:
.La2_out:
.La3_out:
.Lb0_out:
.Lb1_out:
.Lb2_out:
.Lb3_out:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, r11, rsi, 8, 0
    GIVE    r12, r13, r14, r15, rdi, 40, 72
    LEAVE_
.size cfe_lane_two, . - cfe_lane_two
