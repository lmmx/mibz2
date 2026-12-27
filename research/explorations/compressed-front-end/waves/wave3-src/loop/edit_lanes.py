"""lanes.s for the fused turns: six in a register of its own, no padding, and a loop of one lane with a goal"""
import re
s = open("/home/user/mibz2/research/explorations/compressed-front-end/lanes/src/lanes.s").read()
def sub(a, b, n=1):
    global s
    assert s.count(a) == n, (a, s.count(a))
    s = s.replace(a, b)
# `sarx` by a named register, so that the fused turns may keep 6 elsewhere
sub("sarx    rbx, \\acc, rcx", "sarx    rbx, \\acc, SIX")
sub("    mov     ecx, 6\n.endm", ".endm")
sub("    ENTER   \\name, 64\n    TAKE", "    ENTER   \\name, 64\n    mov     ecx, 6\n    TAKE")
# only one lane is wanted here
s = s[:s.index(".macro TWO p, name")] + """.macro GOAL p, name
    ENTER   \\name, 72
    mov     ecx, 6
    mov     rax, qword ptr [rbx + 96]
    mov     qword ptr [rsp + 64], rax
    TAKE    r8, r9, r10, r11, rsi, 16, 0
    .p2align 6
\\p\\()g_top:
.irp k, 0, 1, 2
    STEP    r8, r9, r10, r11, rsi, \\p\\()g\\k, 16, \\p\\()g_top
.endr
    STEP    r8, r9, r10, r11, rsi, \\p\\()g3, 16, \\p\\()g_top, 1, 1
.irp k, 0, 1, 2
    RUNEND  r8, r9, r10, r11, rsi, \\p\\()g\\k, 16, 0, \\p\\()g_out, , 64
.endr
    RUNEND  r8, r9, r10, r11, rsi, \\p\\()g3, 16, 0, \\p\\()g_out, \\p\\()g_top, 64
    ODD     r8, r9, r10, r11, rsi, \\p\\()g3, 16, 0, \\p\\()g_out, \\p\\()g_top
\\p\\()g_out:
    mov     rbx, qword ptr [rsp]
    GIVE    r8, r9, r10, r11, rsi, 16, 0
    LEAVES  \\name, 72
.endm
"""
# a run end that may stop at a goal: the run that begins starts at or past it
sub(".macro RUNEND buf, acc, tab, stop, inp, name, fr, code, out, on\n", ".macro RUNEND buf, acc, tab, stop, inp, name, fr, code, out, on, goal\n")
sub("""    cmp     rax, qword ptr [rsp + \\fr + 32]
.ifb \\on
    jbe     \\name\\()_on
.else
    jbe     \\on
.endif
""", """    cmp     rax, qword ptr [rsp + \\fr + 32]
.ifnb \\goal
    ja      \\name\\()_guard
    mov     rbp, qword ptr [rsp + \\fr + 16]
    mov     eax, dword ptr [rbp - 4]    # the run's symbols
    neg     rax
    add     rax, \\stop
    cmp     rax, qword ptr [rsp + \\goal]
.ifb \\on
    jb      \\name\\()_on
.else
    jb      \\on
.endif
    mov     eax, 8
    jmp     \\out
\\name\\()_guard:
.else
.ifb \\on
    jbe     \\name\\()_on
.else
    jbe     \\on
.endif
.endif
""")
s = s.replace("    sub     rbx, \\stop                  # (64 * the run's symbols; the run's start: its end less them)\n", "")
a = s.index(".macro STEP "); b = s.index(".endm", s.index("\\name\\()_on:", a)) + 6
step = s[a:b].replace(".macro STEP ", ".macro FSTEP ").replace("SIX", "r15")
step = "\n".join(l for l in step.split("\n") if not l.strip().startswith("PAD"))
step = step.replace("last=0, again=0", "last=0, again=0, p1=0, p2=0")
for a, b in [("    movzx   ebp, byte ptr", "p1"), ("    mov     eax, dword ptr", "p2")]:
    assert step.count(a) == 1
    step = step.replace(a, "    .fill   \\" + b + ", 1, 0x3e\n" + a)
s = s.replace("SIX", "rcx")
open("src/lanes.s", "w").write(s)
open("fused_head.s", "w").write("# One lookup, 6 in r15 and no padding (from lanes.s, by edit_lanes.py)\n" + step + "\n" + open("deep.s").read())
