"""chain3.py OUT WORKERS L MSPERSTEPS N0 STEPS..   A chain of list blocks for any number of workers; two of them take turns at it, the others read padded headers.
A step is r (a buffer from a real block without a list) or 1..9 (from a tiny block of the column's route at that level)."""
from gen import *
import sys
from functools import lru_cache
lst = lru_cache(None)(lst); aby = lru_cache(None)(aby); col = lru_cache(None)(col)
STEPS_MS = 625_000
import os
INIT = 8.0; OFF = float(os.environ.get("OFF", 2.2)); GAP = float(os.environ.get("GAP", 1.0))
padc = lru_cache(None)(lambda ms, l: pad(int(ms * STEPS_MS) // 2 * 2, l))
def sizes(steps, n0):
    out, have, over = [], n0 + 16, 0
    for s in steps:
        c = have + 1 - 16 + 7
        if s == "r":
            b = (c + 16) + (c + 16) // 32 - 4
            if b <= over: b = over + 4; c = (b * 32 + 32) // 33 - 16 + 8
            real = b - 16
            assert real <= 899_980, "too long"
        else:
            b = int(s) * 100_000 + 16; c = max(c, (b * 32 + 32) // 33 - 16 + 8); real = None
            assert b > over and c <= b - 16 - 20, (s, b, over, c)
        out.append((c, real if real else int(s))); have = b; over = (c + 16) + (c + 16) // 32
    return out
def tc(n): return 3.6 * n / 655_370            # a list block's or a real one's time, about
def chain(w, L, n0, steps, extra=0.0, joined=True):
    z = sizes(steps, n0); k = len(z)
    reals = sorted((x[1] for x in z if x[1] > 9), reverse=True); cols = [x[1] for x in z if x[1] <= 9]
    # who does the longest list block makes the longest table: the held worker where K is odd
    q = reals.pop(0) if k % 2 else reals.pop(1)
    tb = sum(map(tc, reals)) + 0.15 * len(cols)
    need = sum(4 * (c // 5) + c % 5 for c, _ in z) + 4 * (n0 // 5) + sum(reals) + q + 60 * k
    ns = (w - 1) * (k + 1) - 1
    # the levels of the padded blocks: so that the first room for the output is what the file needs
    per = 1 << 20
    lev = [1] * ns; left = need + 30_000 - ns * per // 9 - per; i = 0
    while left > 0 and i < ns: add = min(8, -(-left * 9 // per)); lev[i] += add; left -= add * per // 9; i += 1
    lev = iter(lev)
    def S(ms): return padc(round(ms, 1), next(lev))
    f = []
    # round 0: the held worker's padded block has a real one behind it (a table); the others' end sooner
    f = [joined_real(tb + INIT + L - tc(q), q)] 
    f += [S(tb + INIT + OFF + 0.2 * j) for j in range(w - 2)]
    f += [aby(x) for x in reals] + [col(x) for x in cols] + [lst(n0)]
    prev = n0
    for c, _ in z:
        if prev == n0: g = [S(INIT + 2 * L + 1.0)] + [S(L + GAP) for j in range(w - 2)]
        else: g = [S(L + GAP) for j in range(w - 2)] + [S(2 * L + 1.0 + extra - tc(prev))]
        f += g + [lst(c)]; prev = c
    return b"".join(f), z
@lru_cache(None)
def joined_real(ms, n):
    """a real block with a padded header: the padded one's steps put into it"""
    d = aby(n); v = bin(int.from_bytes(b"\1" + d, "big"))[3:]
    at = 32 + 48 + 32 + 1 + 24; m = v[at:at + 16]; at += 16 + 16 * m.count("1")
    sel = int(v[at + 3:at + 18], 2); p = at + 18
    for _ in range(sel):
        while v[p] == "1": p += 1
        p += 1
    a = int(v[p:p + 5], 2); p += 5
    v = v[:p] + ("1011" if a < 18 else "1110") * (int(ms * STEPS_MS) // 2) + v[p:]
    e = v.rindex(f"{0x177245385090:048b}") + 80; v = v[:e]; v += "0" * (-len(v) % 8)
    return int(v, 2).to_bytes(len(v) // 8, "big")
if __name__ == "__main__":
    a = sys.argv; d, z = chain(int(a[2]), float(a[3]), int(a[4]), a[5:]); open(a[1], "wb").write(d); print(len(d), z)
