"""stats.py [--arms XYxy] RUN... : (default RNrn: candidate, stock, scan candidate, scan stock) frozen readout of through_driver `time` output (PLAN.md).
Drops each arm's first occurrence (warm), pairs the k-th N with the k-th R (and n with r),
prints median paired ratio with the 10th and 21st order statistics of 30 pairs (two-sided
~95.7% distribution-free interval for the median) and the frozen verdict."""
import sys, statistics as st

args = sys.argv[1:]
X, Y, x, y = "R", "N", "r", "n"
if args[0] == "--arms":
    X, Y, x, y = args[1]
    args = args[2:]
for path in args:
    rows = [l.split() for l in open(path) if l[0].isdigit()]
    arms = {}
    for r in rows:
        arms.setdefault(r[1], []).append(r)
    for a in arms:
        arms[a] = arms[a][1:]
    print(path)
    for a, b, name in ((X, Y, "decode"), (x, y, "scan")):
        ca, cb = arms[a], arms[b]
        assert len(ca) == len(cb) == 30, (len(ca), len(cb))
        q = sorted(int(u[2]) / int(v[2]) for u, v in zip(ca, cb))
        d = sorted((int(u[2]) - int(v[2])) / 1e6 for u, v in zip(ca, cb))
        lo, hi = q[9], q[20]
        print(f"{name} {a}/{b} median {st.median(q):.5f} [{lo:.5f}, {hi:.5f}]"
              f" {a}-{b} ms median {st.median(d):.3f} [{d[9]:.3f}, {d[20]:.3f}]")
        for k in (a, b):
            print(f"  {k} wall ms median {st.median(int(u[2]) for u in arms[k]) / 1e6:.3f}")
        if name == "decode":
            verdict = ("lead retained" if hi < 1 else "loss" if lo > 1 else "unresolved")
            print("  frozen verdict:", verdict)
    for k in (X, x):
        rr = arms[k]
        for i, col in ((3, "build"), (4, "scan"), (5, "recover")):
            print(f"  {k} {col} ms median {st.median(int(u[i]) for u in rr) / 1e6:.3f}")
        print(f"  {k} words {rr[0][6]} receipts {rr[0][7]} runs {rr[0][8]}"
              + (f" long-path words {rr[0][9]}" if len(rr[0]) > 10 else ""))
