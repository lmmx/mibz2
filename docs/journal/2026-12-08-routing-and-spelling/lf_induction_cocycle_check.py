"""15:51Z: first-return induction of the LF interval exchange onto [0, m) carries the RLE1 weight cocycle:
displacement, return time and Birkhoff sum are constant on at most r_hat + 2 itinerary pieces."""

from itertools import groupby
from decoded_offset_toehold_check import fixture, cyclic_sa

for kind in ("runs", "hex"):
    T = fixture(kind)
    n = len(T)
    SA = cyclic_sa(T)
    rank = [0] * n
    for x, p in enumerate(SA):
        rank[p] = x
    LF = [rank[(p - 1) % n] for p in SA]
    L = [T[(p - 1) % n] for p in SA]
    # emitted weight of byte T[p] under a linear RLE1 decode, and the cocycle on rows: e[x] = weight of L[x]
    w = [1] * n
    s = None
    for p, c in enumerate(T):
        if s is not None and s[1] == 4:
            w[p] = c
            s = None
        else:
            s = (c, s[1] + 1 if s is not None and s[0] == c else 1)
    e = [w[(SA[x] - 1) % n] for x in range(n)]
    runs = lambda q: sum(1 for _ in groupby(q))
    r = runs(L)
    rhat = runs(list(zip(L, e)))
    out = []
    for m in (n // 2, n // 8, n // 32, n // 128, n // 512):
        sig = []
        for x in range(m):
            y = LF[x]
            t = 1
            b = e[x]
            while y >= m:
                b += e[y]
                y = LF[y]
                t += 1
            sig.append((y - x, t, b))  # translation, return time, Birkhoff sum
        # itinerary pieces: maximal intervals with constant (translation, time, sum)
        pieces = runs(sig)
        trans_pieces = runs([s_[0] for s_ in sig])
        out.append((m, pieces, trans_pieces))
    print(
        f"{kind}: n={n} r={r} r_hat={rhat}  induced on [0,m): (m, pieces of (translation, return time, Birkhoff sum), pieces of translation)"
    )
    for o in out:
        print("   ", o, "<= r_hat+2" if o[1] <= rhat + 2 else "EXCEEDS")
