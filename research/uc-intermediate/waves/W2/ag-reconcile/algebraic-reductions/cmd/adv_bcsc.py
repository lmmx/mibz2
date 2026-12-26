"""ag-reconcile/algebraic-reductions: adversarial decodable blocks for the BCSC kernels (not for W2's B1).
Text = N bytes of random 1-4 letter words over 'abx' separated by ',' (byte x occurs in many contexts, so bucket x has
many outgoing pieces), followed by one run of k bytes 'x' (a psi chain of length k inside F-bucket x, entered from
outside). The BWT is exact (rotation sort with index tie rule, W2 spi--check synth_check.block_from_text), single
cycle, and T == text is asserted. Writes DIR/adv/{manifest.tsv,bNNNN.L,bNNNN.T}.
usage: python3 adv_bcsc.py DIR N k1,k2,...
"""
import os, random, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check/tools")
import synth_check as SC  # noqa: E402  (functions only)

out = os.path.join(sys.argv[1], "adv"); os.makedirs(out, exist_ok=True)
N = int(sys.argv[2]); ks = [int(x) for x in sys.argv[3].split(",")]
rng = random.Random(7)
parts, tot = [], 0
while tot < N:
    w = bytes(rng.choice(b"abx") for _ in range(rng.randint(1, 4))) + b","
    parts.append(w); tot += len(w)
base = b"".join(parts)[:N]
man = ["ord\tidx\tn\tprimary\tcrc\truns\trecords"]
for i, k in enumerate(ks, start=1):
    t = base + b"x" * k
    L, p = SC.block_from_text(t)
    assert SC.ref_decode(L, p) == t
    open(os.path.join(out, f"b{i:04d}.L"), "wb").write(L)
    open(os.path.join(out, f"b{i:04d}.T"), "wb").write(t)
    Lb = np.frombuffer(L, np.uint8)
    r = 1 + int((np.diff(Lb.astype(np.int16)) != 0).sum())
    man.append(f"{i}\t{i}\t{len(L)}\t{p}\t0\t{r}\t0")
    print(f"case {i}: N {N} k {k} n {len(L)} p {p} r {r} r/n {r/len(L):.4f}", flush=True)
open(os.path.join(out, "manifest.tsv"), "w").write("\n".join(man) + "\n")
