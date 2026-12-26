"""spi--check: K-iii (spi-cell-kernel best schedule) re-priced from this checker's reproduction (out/e1/cell-kiii-steady.json,
x1 TRAIN blocks 17 99 76 47, rep 3 steady state, unchecked g32 build). Units: ns per cell / per run, x1 ms.
cells x1 = 28.583 M (= forward events, 382.1 / 13.37 in the inventor file); runs x1 15.549 M.
central: Ir/4 x 0.2048 + Bcm x 3.65 + (D1 - L2) x 1.33 + (L2 - L3) x 4.45 + L3 x 27.9 (misses = read + write, LL 256 KiB for L2, 2 MiB for L3)
lo:      0.85 x issue + 0.6 x mispredicts + (L2 - L3) x 1.10 + L3 x 8.0
hi:      issue + mispredicts + all misses at dependent latency (2.87 / 14.0 / 87.8)
usage: python3 tools/kiii_price.py
"""
import json

C = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check"
d = json.load(open(f"{C}/out/e1/cell-kiii-steady.json"))
NCELL = 63176274.0 / 153.61       # cells in the sample (Ir per cell 153.61 reproduces the inventor's figure exactly)
NRUN = 23541458.0 / 104.14


def price(k, n):
    a, b = d["262144"][k], d["2097152"][k]
    iss = a["Ir"] / n / 4 * 0.2048
    mp = a["Bcm"] / n * 3.65
    d1 = (a["D1mr"] + a["D1mw"]) / n
    l2 = (a["DLmr"] + a["DLmw"]) / n
    l3 = (b["DLmr"] + b["DLmw"]) / n
    cen = iss + mp + (d1 - l2) * 1.33 + (l2 - l3) * 4.45 + l3 * 27.9
    lo = 0.85 * iss + 0.6 * mp + (l2 - l3) * 1.10 + l3 * 8.0
    hi = iss + mp + (d1 - l2) * 2.87 + (l2 - l3) * 14.0 + l3 * 87.8
    return cen, lo, hi, (d1, l2, l3, a["Bcm"] / n, a["Ir"] / n)


c = price("cells", NCELL)
p = price("pre", NRUN)
X1_C, X1_R = 28.583, 15.549
con = (c[0] * X1_C + p[0] * X1_R, c[1] * X1_C + 52.1, c[2] * X1_C + 303.8)   # pre lo/hi: the inventor's own bounds
L = [f"cells: D1 {c[3][0]:.3f} L2 {c[3][1]:.3f} L3 {c[3][2]:.4f} Bcm {c[3][3]:.3f} Ir {c[3][4]:.2f} -> {c[0]:.2f} [{c[1]:.2f}, {c[2]:.2f}] ns/cell",
     f"pre:   D1 {p[3][0]:.3f} L2 {p[3][1]:.3f} L3 {p[3][2]:.4f} Bcm {p[3][3]:.3f} Ir {p[3][4]:.2f} -> {p[0]:.2f} ns/run (inventor E1 15.03)",
     f"K-iii constructor x1: {con[0]:.1f} [{con[1]:.1f}, {con[2]:.1f}] (inventor 615.8 [353.6, 800.6])",
     f"K-iii net at the checked consumer: 1.0x {110.42 - 23.57 - con[0]:.1f}; checked (1.3x) {110.42 - 1.3 * (23.57 + con[0]):.1f} "
     f"[lo {106.22 - 1.3 * (35.55 + con[2]):.1f}, hi {131.32 - 18.29 - con[1]:.1f}]",
     f"issue alone: cells {c[3][4] / 4 * 0.2048 * X1_C:.1f} + pre {p[3][4] / 4 * 0.2048 * X1_R:.1f} ms x1 vs the 77.05 budget"]
print("\n".join(L))
open(f"{C}/out/kiii-price.txt", "w").write("\n".join(L) + "\n")
