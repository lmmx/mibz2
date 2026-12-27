"""Bytes, micro-ops and lines of the micro-op cache of a fused turn's main path: code.py PROGRAM TURN"""
import subprocess, sys, re, math, collections
prog, turn = sys.argv[1:3]
syms = {}
for l in subprocess.run(["nm", "-n", prog], capture_output=True, text=True).stdout.splitlines():
    a, *r = l.split(" ")
    if len(r) == 2: syms[r[1]] = int(a, 16)
names = sorted(syms.items(), key=lambda x: x[1])
start = syms["cfe_fuse_" + turn]
end = min(a for n, a in names if a > start and not n.startswith((".", "cfe_mid")))
dis = subprocess.run(["objdump", "-d", "-Mintel", "--no-show-raw-insn", f"--start-address={start}", f"--stop-address={end}", prog], capture_output=True, text=True).stdout
ins = [(int(m[1], 16), m[2], m[3].strip()) for m in re.finditer(r"^\s*([0-9a-f]+):\s+(\S+)[ \t]*(.*)$", dis, re.M)]
# the loop: from the first vpand to the jb back to it
top = next(a for a, o, x in ins if o == "vpand")
k0 = next(k for k, i in enumerate(ins) if i[0] == top)
k1 = next(k for k in range(k0, len(ins)) if ins[k][1] == "jb" and int(ins[k][2].split()[0], 16) == top)
hot = ins[k0:k1 + 1]; last = ins[k1 + 1][0]
def pairs(ii):
    out, k = [], 0
    while k < len(ii):
        a, o, x = ii[k]
        nxt = ii[k + 1] if k + 1 < len(ii) else None
        if nxt and nxt[1] in ("jb", "jae", "je", "jne", "jc", "jz", "jnz", "jbe", "ja") and o in ("cmp", "add", "test", "and", "sub"):
            e = ii[k + 2][0] if k + 2 < len(ii) else last
            out.append((a, e, o + "+" + nxt[1])); k += 2
        else:
            out.append((a, nxt[0] if nxt else last, o)); k += 1
    return out
h = pairs(hot)
w = collections.Counter(a >> 5 for a, _, o in h if o != "nop")
lines = {x: math.ceil(n / 6) for x, n in w.items()}
sets = collections.Counter()
for x, n in lines.items(): sets[x & 31] += n
bad = [(hex(a), o) for a, e, o in h if "+" in o or o.startswith("j") if (a >> 5 != (e - 1) >> 5 or e % 32 == 0)]
print(turn, "main path", last - top, "bytes,", len(h), "micro-ops,", len(w), "windows,", sum(lines.values()), "lines of 256; most in a set", max(sets.values()), "of 8; whole function", end - start, "bytes; windows over 18:", sum(n > 18 for n in w.values()))
print("  jumps that touch a window's end on the main path:", len(bad), "of", sum("+" in o or o.startswith("j") for _, _, o in h), bad[:4])

if len(sys.argv) > 3:
    # which item each offending jump is of: the k-th add+jb by order
    order, k = [], 0
    for a, e, o in h:
        if o in ("add+jb", "test+je", "cmp+jb"): order.append((a, e, o))
    for a, e, o in order:
        if a >> 5 != (e - 1) >> 5 or e % 32 == 0:
            print("first", order.index((a, e, o)), o, 32 - a % 32, a % 32); break
