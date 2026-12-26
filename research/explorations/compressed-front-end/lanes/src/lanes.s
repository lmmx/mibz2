# The lookup loops of one, two and three lanes, each lane over a block of its own. Intel syntax; System V calling convention on every
# system; BMI1 and BMI2. `LANES local, name` at the end of the assembly makes `name_one`, `name_two` and `name_three`: `local` is what makes a label
# local in the object format, and OBJ says which that is (1 ELF, 2 Mach-O, 3 COFF).
#
# A lane is five values, each in a register or, where they run out, in the frame (`mem`):
#
# buf   the next bits, first bit highest; 63 - k of them for certain, those below right or zero
# acc   (where the next symbol goes - stop) * 64 + k: negative until the run is over
# tab   the table's address + 54, so that its low six bits are the shift that leaves the root's ten bits
# stop  the address of the run's end
# inp   the next byte to load: the next bit is bit 8 * inp - 63 + k
#
# rcx = 6 throughout; rax, rbx, rbp are scratch. Frame: [rsp] the `Regs`, [rsp + 8] all ones, then `fr`, 48 bytes a lane: inp, stop, next, trees, end, marks.
# What a loop returns: the lane that left, and 4 if its guard stopped it.
#
# Bits: a refill leaves k <= 7. It stands inside the fourth lookup of a batch, after the root index is taken and before the bits are
# dropped, so a batch begins with k <= 7 + 10 (7 + 16 after a long code), and k <= 53 when the fourth lookup takes its ten bits: they are
# there. A run end within a batch only makes k smaller. A long code reads 20 bits right after a refill. What makes the loads
# and stores stay in their buffers is said in lanes.rs.

.macro REFILL buf, acc, inp, fr
.ifc \inp, mem
    mov     rbp, qword ptr [rsp + \fr]
    mov     rbp, qword ptr [rbp]
.else
    mov     rbp, qword ptr [\inp]
.endif
    bswap   rbp
    andn    rbx, \acc, qword ptr [rsp + 8]  # 63 - k in the low six bits, all that shrx reads
    shrx    rbp, rbp, rbx
    or      \buf, rbp
    rorx    rbx, \acc, 3
    and     ebx, 7                      # k / 8: whole bytes used
.ifc \inp, mem
    add     qword ptr [rsp + \fr], rbx
.else
    add     \inp, rbx
.endif
    and     \acc, -57                   # k %= 8
.endm

# Prefixes without a meaning before the next instruction, so that a jump and the instruction fused with it, `ahead` bytes on, lie in one window of 32 bytes and
# do not end it. The cache of decoded instructions keeps no window whose end such a jump touches (Intel's erratum SKX102), and the loops have
# few other jumps. `most` is the last place in a window that will do; places are counted from `top`, which is aligned. A share of 1 / `d` is put here, and the next PAD
# sees what is left.
.macro PAD top, ahead, most, d
    .fill   (-((((. + \ahead) - \top) & 31) > \most) * (32 - (((. + \ahead) - \top) & 31))) / \d, 1, 0x3e
.endm

# `name` = `value`, less 1 if the register needs no prefix byte
.macro BYTES name, value, reg
    .set    \name, \value
.irp short, rdx, rsi, rdi
.ifc \reg, \short
    .set    \name, \value - 1
.endif
.endr
.endm

# One lookup: up to three symbols stored, acc moved past them, or nothing moved at all (an entry whose low byte is 0).
# The add carries when the run's end is reached. `last`: the lookup with the refill and the test for an entry that stands still; `again`: the last lane's,
# which closes the loop.
.macro STEP buf, acc, tab, stop, inp, name, fr, top, last=0, again=0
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
    PAD     \top, cfe_load + 1 + cfe_load + cfe_after, cfe_most, 3
.endif
    movzx   ebp, byte ptr [\tab + rax*4 - 54]
    PAD     \top, cfe_load + cfe_after, cfe_most, 2
    mov     eax, dword ptr [\tab + rax*4 - 53]  # the three symbols, and a byte of the next entry
    shlx    \buf, \buf, rbp
    sarx    rbx, \acc, rcx
.ifc \stop, mem
    add     rbx, qword ptr [rsp + \fr + 8]
    PAD     \top, cfe_store, cfe_most, 1
    mov     dword ptr [rbx], eax
.else
    PAD     \top, cfe_store, cfe_most, 1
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

# The run is over; the last lookup may have gone 1 or 2 symbols past it. Take their bits back, start the next run at the exact bit.
# It goes on at `on`, or behind its lookup.
# In: eax the symbols just stored, rbx where (from stop: -1 to -3, the symbols that count; for a stop in the frame, the address), acc = surplus * 64 + k. No branch but the guard's.
.macro RUNEND buf, acc, tab, stop, inp, name, fr, code, out, on
\name\()_end:
.ifc \stop, mem
    sub     ebx, dword ptr [rsp + \fr + 8]
.endif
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
    and     \acc, 63
    sub     \acc, rax                   # k without them (k holds the last lookup's bits, so not below 0)
.ifc \inp, mem
    mov     rax, qword ptr [rsp + \fr]
    mov     \buf, qword ptr [rax - 8]   # the 8 bytes before inp hold every bit that buf had, and those
.else
    mov     \buf, qword ptr [\inp - 8]
.endif
    bswap   \buf
    add     \buf, \buf                  # (they end 64 bits before inp, and the next bit is 63 - k before it)
    shlx    \buf, \buf, \acc
    mov     rbp, qword ptr [rsp + \fr + 16]
    mov     ebx, dword ptr [rbp]        # the table's offset
    add     rbx, qword ptr [rsp + \fr + 24]
    mov     \tab, rbx
    mov     ebx, dword ptr [rbp + 4]    # symbols
    add     rbp, 8
    mov     qword ptr [rsp + \fr + 16], rbp
.ifc \stop, mem
    add     qword ptr [rsp + \fr + 8], rbx
.else
    add     \stop, rbx
.endif
.ifc \inp, mem
    lea     rax, [rax + rbx*4]          # 200 bytes a group: a group reads 125 at most
.else
    lea     rax, [\inp + rbx*4]
.endif
    shl     ebx, 6
    sub     \acc, rbx
    cmp     rax, qword ptr [rsp + \fr + 32]
.ifb \on
    jbe     \name\()_on
.else
    jbe     \on
.endif
    mov     eax, \code + 4
    jmp     \out
.endm

# The lane stands still: a code over ten bits (one symbol, by the second level), or something that is not for this loop.
# In: eax the entry's data, rbx where the next symbol goes (from stop; for a stop in the frame, the address).
.macro ODD buf, acc, tab, stop, inp, name, fr, code, out, on
\name\()_odd:
    mov     rbp, \buf
    shl     rbp, 10
    shrx    rbp, rbp, rax               # the d bits after the ten
    shr     eax, 8
    movzx   eax, ax                     # (without the next entry's byte)
    add     eax, ebp
    movzx   eax, word ptr [\tab + rax*2 + 4352 - 54]
.ifnc \stop, mem
    add     rbx, \stop
.endif
    movzx   ebp, al
    test    ebp, ebp
    jz      \name\()_look
    shlx    \buf, \buf, rax
    shr     eax, 8
    mov     byte ptr [rbx], al
    add     \acc, rbp
    cmp     ebp, 64 + 17                # 56 bits or more before; up to 16 used leave the 40 that a batch needs
    jae     \name\()_long
\name\()_full:
    test    \acc, \acc
.ifb \on
    js      \name\()_on
.else
    js      \on
.endif
    jmp     \name\()_end                # (one symbol, so none to take back, whatever eax and rbx hold)
\name\()_long:
    REFILL  \buf, \acc, \inp, \fr
    jmp     \name\()_full
\name\()_look:
    shr     eax, 8
    jnz     \name\()_256
    mov     eax, \code
    jmp     \out
\name\()_256:                           # symbol 256, eax its bits: a stand-in stored, and where it stands noted
    shlx    \buf, \buf, rax
    lea     \acc, [\acc + rax + 64]
    mov     byte ptr [rbx], 255
    mov     rbp, qword ptr [rsp + \fr + 40]
    mov     dword ptr [rbp], ebx
    add     rbp, 4
    mov     qword ptr [rsp + \fr + 40], rbp
    xor     eax, eax
    jmp     \name\()_long
.endm

# A lane from the `Regs` at rbx + at, and back to them
.macro TAKE buf, acc, tab, stop, inp, fr, at
.irp k, 0, 8, 16, 24, 32, 40
    mov     rax, qword ptr [rbx + \at + 24 + \k]
    mov     qword ptr [rsp + \fr + \k], rax
.endr
    mov     \buf, qword ptr [rbx + \at]
    mov     \acc, qword ptr [rbx + \at + 8]
    mov     \tab, qword ptr [rbx + \at + 16]
.ifnc \inp, mem
    mov     \inp, qword ptr [rbx + \at + 24]
.endif
.ifnc \stop, mem
    mov     \stop, qword ptr [rbx + \at + 32]
.endif
.endm

.macro GIVE buf, acc, tab, stop, inp, fr, at
    mov     qword ptr [rbx + \at], \buf
    mov     qword ptr [rbx + \at + 8], \acc
    mov     qword ptr [rbx + \at + 16], \tab
.ifnc \inp, mem
    mov     qword ptr [rsp + \fr], \inp
.endif
.ifnc \stop, mem
    mov     qword ptr [rsp + \fr + 8], \stop
.endif
.irp k, 0, 8, 16, 40
    mov     rcx, qword ptr [rsp + \fr + \k]
    mov     qword ptr [rbx + \at + 24 + \k], rcx
.endr
.endm

# A function's frame, with what an unwinder wants to know of it
.macro PUSH reg
    push    \reg
.if OBJ == 3
    .seh_pushreg \reg
.else
    .cfi_adjust_cfa_offset 8
    .cfi_rel_offset \reg, 0
.endif
.endm

.macro ENTER name, size
    .text
    .p2align 6
    .globl  \name
.if OBJ == 1
    .hidden \name
    .type   \name, @function
.elseif OBJ == 2
    .private_extern \name
.else
    .def    \name
    .scl    2
    .type   32
    .endef
    .seh_proc \name
.endif
\name:
.if OBJ != 3
    .cfi_startproc
.endif
    PUSH    rbx
    PUSH    rbp
    PUSH    r12
    PUSH    r13
    PUSH    r14
    PUSH    r15
    sub     rsp, \size
.if OBJ == 3
    .seh_stackalloc \size
    .seh_endprologue
.else
    .cfi_adjust_cfa_offset \size
.endif
    mov     qword ptr [rsp], rdi
    mov     qword ptr [rsp + 8], -1
    mov     rbx, rdi
    mov     ecx, 6
.endm

.macro LEAVES name, size
    add     rsp, \size
.if OBJ != 3
    .cfi_adjust_cfa_offset -\size
.endif
.irp reg, r15, r14, r13, r12, rbp, rbx
    pop     \reg
.if OBJ != 3
    .cfi_adjust_cfa_offset -8
    .cfi_restore \reg
.endif
.endr
    ret
.if OBJ == 1
    .cfi_endproc
    .size   \name, . - \name
.elseif OBJ == 2
    .cfi_endproc
.else
    .seh_endproc
.endif
.endm

.macro ONE p, name
    ENTER   \name, 64
    TAKE    r8, r9, r10, r11, rsi, 16, 0
    .p2align 6
\p\()o_top:
.irp k, 0, 1, 2
    STEP    r8, r9, r10, r11, rsi, \p\()o\k, 16, \p\()o_top
.endr
    STEP    r8, r9, r10, r11, rsi, \p\()o3, 16, \p\()o_top, 1, 1
.irp k, 0, 1, 2
    RUNEND  r8, r9, r10, r11, rsi, \p\()o\k, 16, 0, \p\()o_out
.endr
    RUNEND  r8, r9, r10, r11, rsi, \p\()o3, 16, 0, \p\()o_out, \p\()o_top
    ODD     r8, r9, r10, r11, rsi, \p\()o3, 16, 0, \p\()o_out, \p\()o_top
\p\()o_out:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, r11, rsi, 16, 0
    LEAVES  \name, 64
.endm

.macro TWO p, name
    ENTER   \name, 112
    TAKE    r8, r9, r10, r11, rsi, 16, 0
    TAKE    r12, r13, r14, r15, rdi, 64, 72
    .p2align 6
\p\()t_top:
.irp k, 0, 1, 2
    STEP    r8, r9, r10, r11, rsi, \p\()ta\k, 16, \p\()t_top
    STEP    r12, r13, r14, r15, rdi, \p\()tb\k, 64, \p\()t_top
.endr
    STEP    r8, r9, r10, r11, rsi, \p\()ta3, 16, \p\()t_top, 1
    STEP    r12, r13, r14, r15, rdi, \p\()tb3, 64, \p\()t_top, 1, 1
.irp k, 0, 1, 2
    RUNEND  r8, r9, r10, r11, rsi, \p\()ta\k, 16, 0, \p\()t_out
    RUNEND  r12, r13, r14, r15, rdi, \p\()tb\k, 64, 1, \p\()t_out
.endr
    RUNEND  r8, r9, r10, r11, rsi, \p\()ta3, 16, 0, \p\()t_out
    RUNEND  r12, r13, r14, r15, rdi, \p\()tb3, 64, 1, \p\()t_out, \p\()t_top
    ODD     r8, r9, r10, r11, rsi, \p\()ta3, 16, 0, \p\()t_out
    ODD     r12, r13, r14, r15, rdi, \p\()tb3, 64, 1, \p\()t_out, \p\()t_top
\p\()t_out:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, r11, rsi, 16, 0
    GIVE    r12, r13, r14, r15, rdi, 64, 72
    LEAVES  \name, 112
.endm

.macro THREE p, name
    ENTER   \name, 160
    TAKE    r8, r9, r10, rdx, mem, 16, 0
    TAKE    r11, r12, r13, rsi, mem, 64, 72
    TAKE    r14, r15, rdi, mem, mem, 112, 144
    .p2align 6
\p\()h_top:
.irp k, 0, 1, 2
    STEP    r8, r9, r10, rdx, mem, \p\()ha\k, 16, \p\()h_top
    STEP    r11, r12, r13, rsi, mem, \p\()hb\k, 64, \p\()h_top
    STEP    r14, r15, rdi, mem, mem, \p\()hc\k, 112, \p\()h_top
.endr
    STEP    r8, r9, r10, rdx, mem, \p\()ha3, 16, \p\()h_top, 1
    STEP    r11, r12, r13, rsi, mem, \p\()hb3, 64, \p\()h_top, 1
    STEP    r14, r15, rdi, mem, mem, \p\()hc3, 112, \p\()h_top, 1, 1
.irp k, 0, 1, 2
    RUNEND  r8, r9, r10, rdx, mem, \p\()ha\k, 16, 0, \p\()h_out
    RUNEND  r11, r12, r13, rsi, mem, \p\()hb\k, 64, 1, \p\()h_out
    RUNEND  r14, r15, rdi, mem, mem, \p\()hc\k, 112, 2, \p\()h_out
.endr
    RUNEND  r8, r9, r10, rdx, mem, \p\()ha3, 16, 0, \p\()h_out
    RUNEND  r11, r12, r13, rsi, mem, \p\()hb3, 64, 1, \p\()h_out
    RUNEND  r14, r15, rdi, mem, mem, \p\()hc3, 112, 2, \p\()h_out, \p\()h_top
    ODD     r8, r9, r10, rdx, mem, \p\()ha3, 16, 0, \p\()h_out
    ODD     r11, r12, r13, rsi, mem, \p\()hb3, 64, 1, \p\()h_out
    ODD     r14, r15, rdi, mem, mem, \p\()hc3, 112, 2, \p\()h_out, \p\()h_top
\p\()h_out:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, rdx, mem, 16, 0
    GIVE    r11, r12, r13, rsi, mem, 64, 72
    GIVE    r14, r15, rdi, mem, mem, 112, 144
    LEAVES  \name, 160
.endm

.macro LANES local, name
    ONE     \local, \name\()_one
    TWO     \local, \name\()_two
    THREE   \local, \name\()_three
.endm
