#!/usr/bin/env python3
"""Writes src/fused.s: the fused turns. A turn is a word over a (lookup), 1 (literal): `aaaa11111aaaa11111aaaa111111`.
Every fourth lookup of a turn carries the refill and the test for an odd entry. The bodies are lanes.s's macros STEP, RUNEND, ODD and dense.rs's
`literal`, `full` and the routine at 91, with other registers:

  the lane     r8 buf  r9 acc  r10 tab  r11 stop  r14 inp  r15 six    scratch rax rbx rbp
  the append   r13 pp  rcx lp  rsi slots (all of State)  rdi buffer   scratch rdx rax   ymm0 P  ymm1 v  ymm2 ymm3  ymm6 both ymm7 ones
  free         r12 (scratch of the deep routine)
  frame        [rsp] ctx, [rsp+8] all ones, [rsp+16..64] the lane's fr, [rsp+64] end of the pairs, [rsp+72] goal
"""
import json, os, sys
PADS = json.load(open("pads.json")) if os.path.exists("pads.json") and not os.environ.get("NOPAD") else {}
RUNEND = "PRUNEND" if os.environ.get("PF") else "RUNEND"

def even(a, l):
    """a lookups and l literals, strictly alternated as evenly as they go"""
    w, x = "", 0
    for k in range(a):
        w += "a"
        n = (k + 1) * l // a - k * l // a
        w += "1" * n
    return w

def groups(a, l, g=4):
    """groups of g lookups next to groups of literals"""
    w, n = "", a // g
    for k in range(n):
        w += "a" * g + "1" * ((k + 1) * l // n - k * l // n)
    return w

TURNS = {
    "g16x12": groups(12, 16),
    "e16x12": even(12, 16),
    "g16x8": groups(8, 16),
    "e16x8": even(8, 16),
    "g16x16": groups(16, 16),
    "e16x16": even(16, 16),
    "h16x12": groups(12, 16, 2),
    # all the lookups, then all the literals
    "b16x12": "a" * 12 + "1" * 16,
    # with 64 slots in two registers (ymm0 and ymm4)
    "w16x12": even(12, 16),
    "w16x16": even(16, 16),
    # literals alone and lookups alone are the solo loops
}
# where a turn's word lies in `wide` (an unpacking inside 16 bytes)
WIDE = [0, 4, 8, 12, 32, 36, 40, 44, 16, 20, 24, 28, 48, 52, 56, 60]
# `wide` stands right before `slots`
W0 = -64

LIST32 = """    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb  ymm0, ymm0, ymm2
    vpandn  ymm0, ymm3, ymm0
    vpmovmskb edx, ymm3
    tzcnt   edx, edx
"""
LIST64 = """    vpcmpeqb ymm3, ymm0, ymm2
    vpcmpeqb ymm5, ymm4, ymm2
    vpcmpgtb ymm6, ymm2, ymm4
    vpcmpgtb ymm2, ymm2, ymm0
    vpsubb  ymm0, ymm0, ymm2
    vpsubb  ymm4, ymm4, ymm6
    vpandn  ymm0, ymm3, ymm0
    vpandn  ymm4, ymm5, ymm4
    vpmovmskb r12d, ymm5
    vpmovmskb edx, ymm3
    shl     r12, 32
    or      rdx, r12
    tzcnt   rdx, rdx
"""

def turn(name, word):
    o, cold = [], []
    p = f".Lf_{name}"
    out = o.append
    lits, looks = 0, 0
    na = word.count("a"); nl = word.count("1")
    assert na % 4 == 0 and nl == 16
    lane = "r8, r9, r10, r11, r14"
    pads = PADS.get(name, {})
    def pad(item):
        """prefixes without a meaning, on two instructions of the item"""
        k = pads.get(item, 0)
        return (k + 1) // 2, k // 2
    wide = name[0] == "w"
    out(f"""
    ENTER   cfe_fuse_{name}, FRAME
    TAKE    {lane}, 16, 0
    APPEND_IN
    {"vmovdqa ymm4, ymmword ptr [rsi + ST_P + 32]" if wide else ""}
    .p2align 6
{p}_top:
    vpand   ymm2, {'ymm9' if wide else 'ymm6'}, ymmword ptr [r13]
    vpmaddubsw ymm2, ymm2, ymm7
    vpunpcklwd ymm3, ymm2, ymm2
    vmovdqa ymmword ptr [rsi + {W0}], ymm3
    vpunpckhwd ymm2, ymm2, ymm2
    vmovdqa ymmword ptr [rsi + {W0 + 32}], ymm2""")
    for c in word:
        if c == "a":
            k = looks % 4
            last = 1 if k == 3 else 0
            n = f"{p}_a{looks}"
            out(f"    FSTEP   {lane}, {n}, 16, {p}_top, {last}, 0, %d, %d" % pad(f"a{looks}"))
            cold.append(f"    {RUNEND}  {lane}, {n}, 16, 0, {n}_out")
            if last:
                cold.append(f"    ODD     {lane}, {n}, 16, 0, {n}_out")
            cold.append(f"{n}_out:\n    mov     edx, {lits}\n    jmp     {p}_left")
            looks += 1
        else:
            i, w = lits, W0 + WIDE[lits]
            n = f"{p}_l{i}"
            p1, p2 = pad(f"l{i}")
            out(f"""    vpbroadcastb ymm2, byte ptr [r13 + {2*i + 1}]
{LIST64 if wide else LIST32}    .fill {p1}, 1, 0x3e
    mov     eax, dword ptr [rsi + 4*rdx]
    .fill {p2}, 1, 0x3e
    vmovdqu ymmword ptr [rdi + 2*rax], ymm1
    add     al, byte ptr [rsi + {w}]
    jc      {n}_full
{n}_on:
    vpbroadcastd ymm2, dword ptr [rsi + {w}]
{n}_deep:
    vpaddw  ymm1, ymm1, ymm2
    mov     dword ptr [rsi + 4*rdx], eax
    mov     dword ptr [rcx + {4*i}], eax""")
            cold.append(f"""{n}_full:
    add     eax, 256
    test    eax, 768
    jnz     {n}_on
    lea     rbx, [r13 + {2*i}]
    call    cfe_deep{'64' if wide else ''}
    jmp     {n}_deep""")
            lits += 1
    out(f"""    add     r13, 32
    add     rcx, 64
    cmp     r13, qword ptr [rsp + 64]
    jb      {p}_top
    mov     eax, 8
    xor     edx, edx
{p}_left:                               # rax the code, rdx the literals of this turn that are done
    lea     r13, [r13 + 2*rdx]
    lea     rcx, [rcx + 4*rdx]
    vmovdqa ymmword ptr [rsi + ST_P], ymm0
    {"vmovdqa ymmword ptr [rsi + ST_P + 32], ymm4" if wide else ""}
    vmovdqa ymmword ptr [rsi + ST_V], ymm1
    mov     rbx, qword ptr [rsp]
    mov     qword ptr [rbx + 72], r13
    mov     qword ptr [rbx + 80], rcx
    GIVE    {lane}, 16, 0
    LEAVES  cfe_fuse_{name}, FRAME
{p}_cold:""")
    return "\n".join(o + cold) + f"\n    .size cfe_cold_{name}, 1\n    .set cfe_mid_{name}, {p}_cold\n".replace(f"    .size cfe_cold_{name}, 1\n", "")

names = sys.argv[1:] or list(TURNS)
s = open("fused_head.s").read()
if RUNEND == "PRUNEND":
    # the root of the run after the one that begins, some of its lines
    t = open("src/lanes.s").read(); a = t.index(".macro RUNEND "); b = t.index(".endm", a) + 6
    t = t[a:b].replace(".macro RUNEND", ".macro PRUNEND")
    old = "    shl     ebx, 6\n    sub     \\acc, rbx\n    cmp     rax, qword ptr [rsp + \\fr + 32]\n"
    assert t.count(old) == 1
    t = t.replace(old, "    shl     ebx, 6\n    sub     \\acc, rbx\n    mov     ebx, dword ptr [rbp]\n    add     rbx, qword ptr [rsp + \\fr + 24]\n" + "".join(f"    prefetcht0 byte ptr [rbx + {64*k}]\n" for k in eval(os.environ["PF"])) + "    cmp     rax, qword ptr [rsp + \\fr + 32]\n")
    s += t
for n in names:
    s += turn(n, TURNS[n])
open("src/fused.s", "w").write(s)
with open("src/turns.rs", "w") as f:
    f.write("// written by gen.py\nunsafe extern \"sysv64\" {\n" + "".join(f"    fn cfe_fuse_{n}(c: *mut Ctx) -> u64;\n" for n in names) + "}\n")
    f.write("pub static TURNS: &[(&str, unsafe extern \"sysv64\" fn(*mut Ctx) -> u64)] = &[\n" + "".join(f"    (\"{n}\", cfe_fuse_{n}),\n" for n in names) + "];\n")
