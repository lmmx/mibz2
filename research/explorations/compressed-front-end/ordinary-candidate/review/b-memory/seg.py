"""seg.py OUT WORKERS PAIRS PERROUND P: the walk's segments go with the table when a table is changed.
One worker reads all blocks with long segments, in rounds; the others read padded headers. After PAIRS blocks of n1 rows come PAIRS of n2 = n1 + 32 with the same places."""
import sys, json, made, model
from gen import *
from made import padded, STEPS_MS, PER
import heavy
def build(w, k, m, P, h=4.4, phases=2):
    n = [870_000 + 0]; tables = []
    for _ in range(phases - 1): t = n[-1] + n[-1] // 32; tables.append(t + 1); n.append(next(x for x in range(n[-1], n[-1] + 64) if x + x // 32 >= t + 1))
    print("rows", n, "tables at rest", tables)
    pr = heavy.pairs(n, k); hv = []
    for x in n:
        for q in pr: hv.append(heavy.at(x, q))
    ph = lambda: 1
    pad = lambda ms, l=1: padded(bz2.compress(b"x", 1), ms)
    first = [pad(12)] + [col(9)] * (4 * w - 1) + [padded(aby(tables[0]), P + 3)] + [aby(n[0] // 2 + 20)]
    f = first; r = 0
    while hv:
        now, hv = hv[:m], hv[m:]
        f += now + [pad(P - h * 0)] ; 
        if hv: f += [pad(P + h * m)]
        r += 1
    # the first room for the output: what the file needs
    out = tables[0] + n[0] // 2 + 20 + k * sum(n) + 50 * (4 * w) + 5000; est = lambda d: min(PER * (d[3] - 48) // 9, 4 * len(d) - 44); left = out - sum(map(est, f))
    for i in range(1, len(f)):
        if left > 0 and len(f[i]) < 9000 and len(f[i]) > 1500:
            a = min(left, PER - est(f[i])); b = est(f[i]); f[i] = padded(f[i], a / 4 * 8 / STEPS_MS); left -= est(f[i]) - b
    print("short of", left)
    return b"".join(f), r
if __name__ == "__main__":
    d, r = build(int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), float(sys.argv[5])); open(sys.argv[1], "wb").write(d); print(len(d), "rounds", r)
