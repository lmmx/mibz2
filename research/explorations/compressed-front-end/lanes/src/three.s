# Three lanes in one loop. The steps, the run end and the way out are those of lanes.s, where they are explained; there are not registers
# enough, so every lane's `inp` and the last lane's `stop` are in the frame.
#
# Lane 0: r8 buf, r9 acc, r10 tab, rdx stop. Lane 1: r11, r12, r13, rsi. Lane 2: r14, r15, rdi, and `mem`, the frame's. rcx = 6;
# rax, rbx, rbp are scratch. Frame: [rsp] the `Regs`, then for each lane 48 bytes: next, trees, end, marks, inp, stop.
# Out: the lane (0 to 2), and 4 if its guard stopped it. After a step rbx is the place from `stop`, but in the last lane the address.

.macro REFILL3 buf, acc, accd, frame
    mov     rbp, qword ptr [rsp + \frame + 32]
    mov     rbp, qword ptr [rbp]
    bswap   rbp
    mov     rbx, \acc
    not     rbx
    shrx    rbp, rbp, rbx
    or      \buf, rbp
    rorx    ebx, \accd, 3
    and     ebx, 7
    add     qword ptr [rsp + \frame + 32], rbx
    and     \acc, -57
.endm

.macro STEP3 buf, acc, accd, tab, stop, name, frame, refill, top
    shrx    rax, \buf, \tab
    mov     eax, dword ptr [\tab + rax*4 - 54]
.if \refill
    REFILL3 \buf, \acc, \accd, \frame
.endif
    movzx   ebp, al
    shlx    \buf, \buf, rax
    sarx    rbx, \acc, rcx
    bswap   eax
.ifc \stop, mem
    add     rbx, qword ptr [rsp + \frame + 40]
    mov     dword ptr [rbx], eax
.else
    mov     dword ptr [\stop + rbx], eax
.endif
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

.macro RUNEND3 buf, acc, accd, tab, tabd, stop, name, frame, guard
\name\()_end:
.ifc \stop, mem
    sub     ebx, dword ptr [rsp + \frame + 40]
.endif
    neg     ebx
    shl     ebx, 3
    shrx    eax, eax, ebx
    movzx   ebx, al
    movzx   eax, ah
    movzx   ebx, byte ptr [\tab + rbx + 4096 - 54]
    movzx   eax, byte ptr [\tab + rax + 4096 - 54]
    xor     ebp, ebp
    cmp     \acc, 128
    cmovb   eax, ebp
    cmp     \acc, 64
    cmovb   ebx, ebp
    add     eax, ebx
    and     \accd, 63
    sub     \accd, eax
    mov     rax, qword ptr [rsp + \frame + 32]
    mov     \buf, qword ptr [rax - 8]
    bswap   \buf
    add     \buf, \buf
    shlx    \buf, \buf, \acc
    mov     rbp, qword ptr [rsp + \frame]
    mov     \tabd, dword ptr [rbp]
    mov     ebx, dword ptr [rbp + 4]
    add     rbp, 8
    mov     qword ptr [rsp + \frame], rbp
    add     \tab, qword ptr [rsp + \frame + 8]
.ifc \stop, mem
    add     qword ptr [rsp + \frame + 40], rbx
.else
    add     \stop, rbx
.endif
    lea     rax, [rax + rbx*4]
    shl     ebx, 6
    sub     \acc, rbx
    cmp     rax, qword ptr [rsp + \frame + 16]
    jbe     \name\()_on
    mov     eax, \guard
    jmp     .Lh_out
.endm

.macro ODD3 buf, acc, accd, tab, stop, name, look, frame
\name\()_odd:
    mov     rbp, \buf
    shl     rbp, 10
    shrx    rbp, rbp, rax
    shr     eax, 8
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
    cmp     ebp, 64 + 17
    jae     \name\()_long
\name\()_full:
    test    \acc, \acc
    js      \name\()_on
    xor     eax, eax
    jmp     \name\()_end
\name\()_long:
    REFILL3 \buf, \acc, \accd, \frame
    jmp     \name\()_full
\name\()_look:
    shr     eax, 8
    jnz     \name\()_256
    mov     eax, \look
    jmp     .Lh_out
\name\()_256:
    shlx    \buf, \buf, rax
    lea     \acc, [\acc + rax + 64]
    mov     byte ptr [rbx], 255
    mov     rbp, qword ptr [rsp + \frame + 24]
    mov     dword ptr [rbp], ebx
    add     rbp, 4
    mov     qword ptr [rsp + \frame + 24], rbp
    jmp     \name\()_long
.endm

.macro TAKE3 buf, acc, tab, stop, frame, at
.irp k, 0, 8, 16, 24
    mov     rax, qword ptr [rbx + \at + 40 + \k]
    mov     qword ptr [rsp + \frame + \k], rax
.endr
    mov     rax, qword ptr [rbx + \at + 32]
    mov     qword ptr [rsp + \frame + 32], rax
    mov     rax, qword ptr [rbx + \at + 24]
.ifc \stop, mem
    mov     qword ptr [rsp + \frame + 40], rax
.else
    mov     \stop, rax
.endif
    mov     \buf, qword ptr [rbx + \at]
    mov     \acc, qword ptr [rbx + \at + 8]
    mov     \tab, qword ptr [rbx + \at + 16]
.endm

.macro GIVE3 buf, acc, tab, stop, frame, at
    mov     qword ptr [rbx + \at], \buf
    mov     qword ptr [rbx + \at + 8], \acc
    mov     qword ptr [rbx + \at + 16], \tab
.ifc \stop, mem
    mov     rcx, qword ptr [rsp + \frame + 40]
    mov     qword ptr [rbx + \at + 24], rcx
.else
    mov     qword ptr [rbx + \at + 24], \stop
.endif
    mov     rcx, qword ptr [rsp + \frame + 32]
    mov     qword ptr [rbx + \at + 32], rcx
    mov     rcx, qword ptr [rsp + \frame]
    mov     qword ptr [rbx + \at + 40], rcx
    mov     rcx, qword ptr [rsp + \frame + 24]
    mov     qword ptr [rbx + \at + 64], rcx
.endm

.text
.p2align 6
.globl cfe_lane_three
.type cfe_lane_three, @function
cfe_lane_three:
    push    rbx
    push    rbp
    push    r12
    push    r13
    push    r14
    push    r15
    sub     rsp, 168
    mov     qword ptr [rsp], rdi
    mov     rbx, rdi
    TAKE3   r8, r9, r10, rdx, 8, 0
    TAKE3   r11, r12, r13, rsi, 56, 72
    TAKE3   r14, r15, rdi, mem, 104, 144
    mov     ecx, 6
.p2align 6
.Lh_top:
.irp k, 0, 1, 2
    STEP3   r8, r9, r9d, r10, rdx, .Lha\k, 8, 0
    STEP3   r11, r12, r12d, r13, rsi, .Lhb\k, 56, 0
    STEP3   r14, r15, r15d, rdi, mem, .Lhc\k, 104, 0
.endr
    STEP3   r8, r9, r9d, r10, rdx, .Lha3, 8, 1
    STEP3   r11, r12, r12d, r13, rsi, .Lhb3, 56, 1
    STEP3   r14, r15, r15d, rdi, mem, .Lhc3, 104, 1, .Lh_top
.irp k, 0, 1, 2, 3
    RUNEND3 r8, r9, r9d, r10, r10d, rdx, .Lha\k, 8, 4
    RUNEND3 r11, r12, r12d, r13, r13d, rsi, .Lhb\k, 56, 5
    RUNEND3 r14, r15, r15d, rdi, edi, mem, .Lhc\k, 104, 6
.endr
    ODD3    r8, r9, r9d, r10, rdx, .Lha3, 0, 8
    ODD3    r11, r12, r12d, r13, rsi, .Lhb3, 1, 56
    ODD3    r14, r15, r15d, rdi, mem, .Lhc3, 2, 104
.Lh_out:
    mov     rbx, qword ptr [rsp]
    GIVE3   r8, r9, r10, rdx, 8, 0
    GIVE3   r11, r12, r13, rsi, 56, 72
    GIVE3   r14, r15, rdi, mem, 104, 144
    add     rsp, 168
    pop     r15
    pop     r14
    pop     r13
    pop     r12
    pop     rbp
    pop     rbx
    ret
.size cfe_lane_three, . - cfe_lane_three
