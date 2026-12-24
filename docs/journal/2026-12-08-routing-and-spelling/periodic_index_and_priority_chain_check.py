"""20:39Z: (1) for a periodic block u^k, LF(kj+s) = k LF_0(j) + s on physical rows; (2) the ternary priority-chain column
L_k = prod_i 2^{k-i-1} z_i (z_h = 1, else 0, k = 2h) has N = k(k+1)/2 rows, a single LF cycle and 2k - 2 bands."""

import sys, random

sys.path.insert(0, "/home/claude/mibz2/docs/journal/2026-12-08-routing-and-spelling")
from rauzy_pieces import lf_of
from rauzy_lane_packet_check import geometry


def bwt(t):
    n = len(t)
    rot = sorted(range(n), key=lambda i: t[i:] + t[:i])
    return [t[(i - 1) % n] for i in rot]


def primitive(u):
    return all(u != u[i:] + u[:i] for i in range(1, len(u)))


rng = random.Random(2)
ok = tot = 0
for _ in range(2000):
    u = "".join(rng.choice("abc") for _ in range(rng.randint(2, 8)))
    if not primitive(u):
        continue
    k = rng.randint(2, 5)
    lf = lf_of(tuple(bwt(u * k)))
    lf0 = lf_of(tuple(bwt(u)))
    q = len(u)
    tot += 1
    ok += all(lf[k * j + s] == k * lf0[j] + s for j in range(q) for s in range(k))
print(f"{tot} periodic cases: LF(kj+s) = k LF0(j) + s in {ok}")
for k in (8, 16, 32, 64):
    h = k // 2
    col = []
    for i in range(k):
        col += [2] * (k - i - 1) + [1 if i == h else 0]
    b = geometry(tuple(col))
    print(
        f"k={k}: N={len(col)} (k(k+1)/2={k * (k + 1) // 2}), single cycle={b is not None}, bands={len(b) if b else None} (2k-2={2 * k - 2})"
    )
