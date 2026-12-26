"""spi--check: adversarial VALID blocks aimed at the constructor's per-frame arena bound (dfs2 checks top + 4096 <= CAP
once per frame, but a frame can append more than 4096 children). Text = random short words over a small alphabet,
so that L has many ',' runs (root cells) that are each cut by several out-edges. Writes DIR/synth/ cases 30..35.
usage: python3 tools/synth_overflow.py DIR
"""
import os, random, sys
import numpy as np
sys.path.insert(0, os.path.dirname(__file__))
from synth_check import block_from_text, ref_decode  # noqa: E402  (functions only)

rng = random.Random(23)
d = os.path.join(sys.argv[1], "synth")
man = open(os.path.join(d, "manifest.tsv")).read().splitlines()
keep = [l for l in man if not (l.split("\t")[0].isdigit() and 30 <= int(l.split("\t")[0]) <= 35)]
specs = {30: (60000, b"ab", 1, 2), 31: (120000, b"abc", 1, 2), 32: (120000, b"abcd", 1, 3), 33: (200000, b"ab", 1, 3),
         34: (200000, b"abcdef", 1, 2), 35: (300000, b"abc", 1, 2)}
for i, (n, alpha, lo, hi) in specs.items():
    parts = []
    tot = 0
    while tot < n:
        w = bytes(rng.choice(alpha) for _ in range(rng.randint(lo, hi))) + b","
        parts.append(w); tot += len(w)
    t = b"".join(parts)[:n]
    L, p = block_from_text(t)
    T = ref_decode(L, p)
    open(os.path.join(d, f"b{i:04d}.L"), "wb").write(L)
    open(os.path.join(d, f"b{i:04d}.T"), "wb").write(T)
    Lb = np.frombuffer(L, np.uint8)
    ch = np.flatnonzero(np.diff(Lb.astype(np.int16)) != 0)
    r = 1 + len(ch)
    st = np.concatenate(([0], ch + 1))
    sep_runs = int((Lb[st] == ord(",")).sum())
    keep.append(f"{i}\t{i}\t{n}\t{p}\t0\t{r}\t0")
    print(f"case {i}: n {n} alphabet {alpha.decode()} words {lo}-{hi}: r {r}, ',' runs (root cells) {sep_runs}", flush=True)
open(os.path.join(d, "manifest.tsv"), "w").write("\n".join(keep) + "\n")
