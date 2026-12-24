#!/usr/bin/env python3
"""spell_s2_check_asm.py: instruction-level witness for the S2 check (classtape-shipped-loop), read-only.

Disassembles the shipped 0.5.35 default build (prebuilt base arm, pin 10ffe9de12b6, nothing compiled here) and prints:
  * the short-code loop of `spell_inline_long_avx2` (spell_inline_long_body::<true> inlined): instructions, fused-domain
    uops (cmp/test/add/sub/and + jcc counted as one), the `shl r11d,4` slot scaling, and the dependence of the LONG test
    on two loads (tape -> widths -> cmp/jne);
  * the LONG path up to the copy dispatch, marking the long_word decode and slice checks a pre-validated (src, adv)
    descriptor removes;
  * the GPRs live in the inner loop of `run_out_u16_const_bits::<17, 12>` (the chase), to show whether a per-hop pi
    load has a free base register.

    python3 spell_s2_check_asm.py [BINARY]
"""
import hashlib
import re
import subprocess
import sys

BIN = sys.argv[1] if len(sys.argv) > 1 else \
    "/home/user/scratch/pic/arms/base/target-default/release/examples/pic_call"
FUSE = re.compile(r"^(cmp|test|add|sub|and|inc|dec)\b")
JCC = re.compile(r"^j(?!mp)[a-z]+\b")


def sym(name):
    out = subprocess.run(["nm", "-C", BIN], check=True, capture_output=True, text=True).stdout
    for line in out.splitlines():
        a, _, rest = line.split(" ", 2)
        if rest == name:
            return int(a, 16)
    raise SystemExit(f"symbol not found: {name}")


def dis(lo, hi):
    out = subprocess.run(["objdump", "-d", "--no-show-raw-insn", "-M", "intel", "-C", f"--start-address={lo:#x}",
                          f"--stop-address={hi:#x}", BIN], check=True, capture_output=True, text=True).stdout
    ins = []
    for line in out.splitlines():
        m = re.match(r"^\s+([0-9a-f]+):\s+(.*)$", line)
        if m:
            ins.append((int(m.group(1), 16), re.sub(r"\s+", " ", m.group(2)).strip()))
    return ins


def fused(seq):
    n, k = 0, 0
    while k < len(seq):
        if FUSE.match(seq[k][1]) and k + 1 < len(seq) and JCC.match(seq[k + 1][1]):
            k += 2
        else:
            k += 1
        n += 1
    return n


def main():
    sha = hashlib.sha256(open(BIN, "rb").read()).hexdigest()
    print(f"binary {BIN}\nsha256 {sha}")
    a = sym("mibz2::open::out_tail_tour::spell_inline_long_avx2")
    ins = dis(a, a + 0x210)
    i0 = next(k for k, (_, t) in enumerate(ins) if t == "shl r11d,0x4")
    i1 = next(k for k in range(i0, len(ins)) if ins[k][1].startswith("jne") and int(ins[k][1].split()[1], 16) ==
              ins[i0][0])
    loop = ins[i0:i1 + 1]
    print(f"\nshort loop {loop[0][0]:#x}..{loop[-1][0]:#x}: {len(loop)} instructions, {fused(loop)} fused uops")
    for ad, t in loop:
        note = ""
        if t == "shl r11d,0x4":
            note = "   <- slot index x16 (S2: scale-8 address on 2i)"
        elif t.startswith("movzx r11d,WORD PTR [rdx]"):
            note = "   <- tape load (code)"
        elif t.startswith("movzx eax,BYTE PTR [rbp+r11"):
            note = "   <- widths[w]: dependent indexed L1 load in front of the LONG test (S2: test/js on the code)"
        elif t.startswith("jne"):
            note = "   <- LONG test = back-edge, waits on tape -> widths"
        print(f"  {ad:#x}  {t}{note}")
    j0 = i1 + 1
    j1 = next(k for k in range(j0, len(ins)) if ins[k][1] == "cmp eax,0x41")
    longp = ins[j0:j1 + 2]
    removed_pat = [r"^mov eax,r11d$", r"^shl eax,0x4$", r"^mov eax,DWORD PTR \[rbx\+rax\*1\+0x4\]$",
                   r"^cmp QWORD PTR \[rsp\+0x68\],rax$", r"^setb bl$", r"^cmp eax,r10d$", r"^jb ", r"^test bl,bl$",
                   r"^jne ", r"^sub rax,r10$", r"^add r10,QWORD PTR \[rsp\+0x60\]$"]
    print(f"\nLONG path {longp[0][0]:#x}..{longp[-1][0]:#x} (to the copy-class dispatch): {len(longp)} instructions, "
          f"{fused(longp)} fused uops")
    rem = []
    for ad, t in longp:
        hit = any(re.match(p, t) for p in removed_pat)
        if hit:
            rem.append((ad, t))
        print(f"  {ad:#x}  {t}{'   <- removed by pre-validated src/adv' if hit else ''}")
    tail = [x for x in ins[j1:] if x[1].startswith("mov rbx,QWORD PTR [rsp+0x50]") or x[1] == "cmp eax,0xf"]
    print(f"removed: {len(rem)} instructions, {fused(rem)} fused uops (+ conditional: "
          f"{', '.join(f'{ad:#x} {t}' for ad, t in tail[:2])})")
    # chase inner loop GPRs
    c = sym("<mibz2::open::out_tail_tour::Arena>::run_out_u16_const_bits::<17, 12>")
    cins = dis(c, c + 0x700)
    back = [k for k, (_, t) in enumerate(cins) if JCC.match(t) and len(t.split()) > 1 and
            re.match(r"^[0-9a-f]+$", t.split()[1]) and int(t.split()[1], 16) < cins[k][0]]
    best = max(back, key=lambda k: cins[k][0] - int(cins[k][1].split()[1], 16))
    lo = int(cins[best][1].split()[1], 16)
    body = [x for x in cins if lo <= x[0] <= cins[best][0]]
    regs = set()
    names = r"\b(r[a-d]x|e[a-d]x|[re]?(si|di|bp|sp)|r(8|9|1[0-5])[dwb]?|[a-d]l)\b"
    for _, t in body:
        for mm in re.finditer(names, t):
            r = mm.group(1)
            r = {"eax": "rax", "ebx": "rbx", "ecx": "rcx", "edx": "rdx", "al": "rax", "bl": "rbx", "cl": "rcx",
                 "dl": "rdx", "esi": "rsi", "edi": "rdi", "ebp": "rbp", "esp": "rsp", "bp": "rbp", "si": "rsi",
                 "di": "rdi", "sp": "rsp"}.get(r, r)
            r = re.sub(r"^(r(8|9|1[0-5]))[dwb]$", r"\1", r)
            regs.add(r)
    loads = sum(1 for _, t in body if re.search(r"(mov|movzx) \w+,DWORD PTR \[r13\+", t))
    print(f"\nchase run_out_u16_const_bits::<17,12> inner loop {lo:#x}..{cins[best][0]:#x}: {len(body)} instructions, "
          f"{loads} links loads, GPRs used {len(regs)}/16: {' '.join(sorted(regs))}")


if __name__ == "__main__":
    main()
