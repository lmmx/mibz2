"""Line-level self cost (Ir, Bc, Bcm) from the shipped direct route's callgrind outputs
(captures/callgrind.md; /home/user/scratch/pic/calib/cg-b{1,51,379}.out, pin 10ffe9de12b6).
A screening aid for per-unit work ratios only, never a measurement of time.

    python3 fmt_cg_lines.py [FILE:LINE-LINE ...]

Prints, per block, the self Ir/Bc/Bcm summed over the given source line ranges (any function the
lines were inlined into), for the format-invariant work items of w-feed-w-format.md.
"""
import collections
import re
import sys

CG = "/home/user/scratch/pic/calib/cg-b{}.out"
EV = ("Ir", "Bc", "Bcm", "Bi", "Bim")


def parse(path):
    names = {"fl": {}, "fn": {}, "ob": {}}
    cost = collections.defaultdict(lambda: [0] * 5)   # (file, line) -> self costs
    cur_file = cur_fn_file = None
    last_line = 0
    skip_next = False   # the cost line after calls= is inclusive call cost

    def nm(kind, tok):
        m = re.match(r"\((\d+)\)(?: (.*))?", tok)
        if not m:
            return tok
        i, s = m.group(1), m.group(2)
        if s is not None:
            names[kind][i] = s
        return names[kind].get(i, "?")

    for raw in open(path, encoding="utf-8", errors="replace"):
        line = raw.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        if line.startswith(("fl=", "fi=", "fe=")):
            f = nm("fl", line[3:])
            if line.startswith("fl="):
                cur_fn_file = f
            cur_file = f
            continue
        if line.startswith("fn="):
            nm("fn", line[3:])
            cur_file = cur_fn_file
            continue
        if line.startswith(("cfl=", "cfi=")):
            nm("fl", line[4:])
            continue
        if line.startswith("cfn="):
            nm("fn", line[4:])
            continue
        if line.startswith("cob=") or line.startswith("ob="):
            nm("ob", line.split("=", 1)[1])
            continue
        if line.startswith("calls="):
            skip_next = True
            continue
        if line[0].isdigit() or line[0] in "+-*":
            parts = line.split()
            pos = parts[0]
            if pos == "*":
                ln = last_line
            elif pos[0] in "+-":
                ln = last_line + int(pos)
            else:
                ln = int(pos)
            last_line = ln
            if skip_next:
                skip_next = False
                continue
            vals = [int(v) for v in parts[1:]] + [0] * 5
            c = cost[(cur_file, ln)]
            for k in range(5):
                c[k] += vals[k]
            continue
    return cost


def ranges(args):
    out = []
    for a in args:
        f, r = a.rsplit(":", 1)
        lo, hi = (int(x) for x in r.split("-")) if "-" in r else (int(r), int(r))
        out.append((f, lo, hi))
    return out


def total(cost, rs):
    t = [0] * 5
    for (f, ln), c in cost.items():
        if f is None:
            continue
        for (rf, lo, hi) in rs:
            if f.endswith(rf) and lo <= ln <= hi:
                for k in range(5):
                    t[k] += c[k]
                break
    return t


if __name__ == "__main__":
    rs = ranges(sys.argv[1:])
    for b in (1, 51, 379):
        c = parse(CG.format(b))
        t = total(c, rs)
        print(f"b{b}: Ir {t[0]:,} Bc {t[1]:,} Bcm {t[2]:,}")
