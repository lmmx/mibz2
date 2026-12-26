"""ag-reconcile/algebraic-reductions: ENCODER-PRODUCIBLE (RLE1-valid) adversarial blocks for the BCSC kernels.

Unlike adv_bcsc.py (a raw run of k identical bytes: decodable but never produced by bzip2's RLE1 stage), this block is
exactly what the RLE1 stage emits for input = base + 'x' * (255 * m):
  base = random words of 1-4 bytes over {a, b, 0xFB} + ',' with no run of 4 identical bytes (so RLE1 leaves it as is);
  tail = ('xxxx' + chr(251)) * m (each 255-byte run chunk of 'x' -> 4 bytes + count 251).
Byte 0xFB occurs in many base contexts (bucket 0xFB has many outgoing pieces) and, once bucket 'x' is eliminated (it is
the widest bucket, so 'dec' order eliminates it first), the tail becomes a psi chain of length m inside bucket 0xFB.
The BWT is exact (W2 spi--check synth_check.block_from_text: rotation sort, index tie rule), single cycle, T == text.
usage: python3 adv_rle1.py OUTDIR N1:m1,N2:m2,...   -> OUTDIR/adv/{manifest.tsv,bNNNN.L,bNNNN.T}
"""
import os
import random
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check/tools")
import synth_check as SC  # noqa: E402  (functions only)


def rle1_ok(t):
    run = 1
    for i in range(1, len(t)):
        run = run + 1 if t[i] == t[i - 1] else 1
        if run == 4:
            # an RLE1 quartet must be followed by its count byte; only the tail's 'xxxx' + 251 is allowed
            if not (t[i] == ord("x") and i + 1 < len(t) and t[i + 1] == 251):
                return False
            run = 0
    return True


out = os.path.join(sys.argv[1], "adv")
os.makedirs(out, exist_ok=True)
man = ["ord\tidx\tn\tprimary\tcrc\truns\trecords"]
for i, spec in enumerate(sys.argv[2].split(","), start=1):
    N, m = (int(x) for x in spec.split(":"))
    rng = random.Random(11)
    parts, tot = [], 0
    while tot < N:
        w = bytes(rng.choice(b"ab\xfb") for _ in range(rng.randint(1, 4)))
        if len(w) == 4 and len(set(w)) == 1:
            continue
        parts.append(w + b",")
        tot += len(w) + 1
    base = b"".join(parts)
    t = base + b"xxxx\xfb" * m
    assert rle1_ok(t), "not RLE1-valid"
    L, p = SC.block_from_text(t)
    assert SC.ref_decode(L, p) == t
    open(os.path.join(out, f"b{i:04d}.L"), "wb").write(L)
    open(os.path.join(out, f"b{i:04d}.T"), "wb").write(t)
    Lb = np.frombuffer(L, np.uint8)
    r = 1 + int((np.diff(Lb.astype(np.int16)) != 0).sum())
    man.append(f"{i}\t{i}\t{len(L)}\t{p}\t0\t{r}\t0")
    print(f"case {i}: N {len(base)} m {m} n {len(L)} p {p} r {r} r/n {r / len(L):.4f} rle1_valid True", flush=True)
open(os.path.join(out, "manifest.tsv"), "w").write("\n".join(man) + "\n")
