"""16:21Z: genus and singularity count of the LF interval exchange of a BWT (Veech's sigma, d = 2g + kappa - 1).
Top order: the runs as they lie in L. Bottom order: the runs stably sorted by letter.
Observed: kappa <= sigma - 1 on every random primitive text, and kappa = 1 for every binary text."""

from itertools import groupby
from collections import defaultdict
import random
from decoded_offset_toehold_check import cyclic_sa


def kappa_and_genus(letters):
    d = len(letters)
    bottom = sorted(range(d), key=lambda i: (letters[i], i))
    pi = [0] * (d + 1)
    for pos, i in enumerate(bottom):
        pi[i + 1] = pos + 1
    inv = [0] * (d + 2)
    for j in range(1, d + 1):
        inv[pi[j]] = j

    def sigma(j):
        if j == 0:
            return inv[1] - 1
        if j == inv[d]:
            return d
        return inv[pi[j] + 1] - 1

    seen = [False] * (d + 1)
    k = 0
    for j in range(d + 1):
        if not seen[j]:
            k += 1
            x = j
            while not seen[x]:
                seen[x] = True
                x = sigma(x)
    return k, (d - k + 1) // 2


assert kappa_and_genus(["b", "a"]) == (1, 1)  # a rotation is a torus
rng = random.Random(12)
worst = -99
by = defaultdict(list)
n_ok = 0
for _ in range(3000):
    k = rng.choice((2, 3, 4, 6, 10, 30))
    n = rng.randrange(3, 300)
    T = [rng.randrange(k) for _ in range(n)]
    if len(set(tuple(T[i:] + T[:i]) for i in range(n))) != n:
        continue
    SA = cyclic_sa(T)
    L = [T[(p - 1) % n] for p in SA]
    runs = [c for c, _ in groupby(L)]
    if len(runs) < 2:
        continue
    kap, g = kappa_and_genus(runs)
    sig = len(set(T))
    worst = max(worst, kap - sig)
    n_ok += 1
    by[sig].append(kap)
assert worst <= -1 and set(by[2]) == {1}
print(
    "primitive texts",
    n_ok,
    "max(kappa - sigma) =",
    worst,
    "; binary kappa values",
    sorted(set(by[2])),
)
