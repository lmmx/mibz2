"""seg2.py OUT WORKERS CONTENTS PERROUND P [PHASES]: the walk's segments go with the table when a table is changed.
One worker reads all blocks with two long segments; the others read padded headers, each with a table at rest. In every phase the same CONTENTS pairs of the walk's buffers grow,
in blocks of a few more rows than the table at hand has."""
import sys, bz2
from gen import *
from made import padded, STEPS_MS, PER
import heavy
L1, L2 = 458_500, 229_500
def sizes(phases):
    """rows of the blocks of each phase, and of the tables at rest"""
    ok = lambda x: len(set(heavy.starts(x, 511))) == 511 and heavy.count(x, *((L1, L2) if x > 860_000 else (452_300, 226_200)))[1] < 243
    t = 899_000; n, tb = [], []
    for _ in range(phases - 1):
        x = next(x for x in range(t * 32 // 33, t) if x + x // 32 >= t and ok(x)); n.append(x); tb.append(t); t = x - 1       # a block of x rows takes the table of t rows
    n.append(next(x for x in range(n[-1] - 1, 0, -1) if x + x // 32 < tb[-1] and ok(x)))
    return n[::-1], tb[::-1]
def build(w, k, m, P, phases=None, h=4.9, off=float(__import__("os").environ.get("OFF", 20))):
    n, tb = sizes(phases or w); print("rows", n, "tables", tb)
    hv = [heavy.heavy(x, 3 + 5 * i, 6 + 5 * i, *((L1, L2) if x > 860_000 else (452_300, 226_200))) for x in n for i in range(k)]
    pad = lambda ms: padded(bz2.compress(b"x", 1), ms)
    f = [pad(10 + 2 * w)] + [col(9)] * (4 * w - 1); first = True
    # the tables first, before a block with long segments; the one worker is free later than the others
    for j in range(w - 1): f.append(padded(aby(tb[-1 - j]), 5 + 2.5 * j) if j < len(tb) else pad(8))
    f += [aby(n[-1] // 2 + 20), pad(2.5 * w + off)]
    while hv:
        now, hv = hv[:m], hv[m:]
        f += [pad(P) for j in range(w - 1)] + now
        if hv: f.append(pad(P - h * len(now)))
    out = sum(tb[:w - 1]) + n[-1] // 2 + 20 + k * sum(n) + 6000; est = lambda d: min(PER * (d[3] - 48) // 9, 4 * len(d) - 44); left = out - sum(map(est, f))
    for i in range(1, len(f)):
        if left > 0 and 3000 < len(f[i]) < 9000: a = min(left, PER - est(f[i])); b = est(f[i]); f[i] = padded(f[i], a / 4 * 8 / STEPS_MS); left -= est(f[i]) - b
    print("output", out, "short of", left, "blocks", len(f)); return b"".join(f)
if __name__ == "__main__":
    a = sys.argv; d = build(int(a[2]), int(a[3]), int(a[4]), float(a[5]), int(a[6]) if len(a) > 6 else None); open(a[1], "wb").write(d); print(len(d))
