# Own trace (10 Dec): what run records + primary give for a selected long Phi-copy, and what it costs.
import itertools


def rot_sa(T):
    n = len(T)
    return sorted(range(n), key=lambda p: T[p:] + T[:p])


def analyse(T, show=False):
    n = len(T)
    SA = rot_sa(T)
    ISA = [0] * n
    for y, p in enumerate(SA):
        ISA[p] = y
    Lc = [T[(p - 1) % n] for p in SA]
    primary = ISA[0]
    runs = []
    for y, c in enumerate(Lc):
        if y == 0 or c != Lc[y - 1]:
            runs.append([c, 0, y])
        runs[-1][1] += 1
    # psi from run records only: F-bucket offsets + rank within letter (move structure)
    C = {}
    tot = 0
    for c in sorted(set(T)):
        C[c] = tot
        tot += T.count(c)
    seen = {c: 0 for c in C}
    LF = [0] * n
    for c, w, s in runs:
        for i in range(w):
            LF[s + i] = C[c] + seen[c] + i
        seen[c] += w
    psi = [0] * n
    for y in range(n):
        psi[LF[y]] = y
    assert all(SA[LF[y]] == (SA[y] - 1) % n for y in range(n))
    heads = [s for c, w, s in runs if s > 0]
    phr = []
    for b in heads:
        # chain from head b forward via psi while the pair (b-1,b) stays adjacent
        x, l = b, 0
        while True:
            l += 1
            nx = psi[x]
            if nx == 0 or psi[x - 1] + 1 != nx:
                break  # pair breaks: the next position starts a new phrase
            x = nx
        phr.append((b, SA[b], SA[b - 1], l, SA[b - 1] - SA[b]))
    return n, SA, ISA, Lc, runs, primary, phr, psi


best = None
for n in range(10, 14):
    for T in ("".join(t) for t in itertools.product("abc", repeat=n)):
        if any(T == T[k:] + T[:k] for k in range(1, n) if n % k == 0):
            continue
        n_, SA, ISA, Lc, runs, pr, phr, psi = analyse(T)
        if len(runs) <= 5:
            lmax = max(p[3] for p in phr)
            if best is None or lmax > best[0]:
                best = (lmax, T)
    if best and best[0] >= 7:
        break
print("chosen", best)
T = best[1]
n, SA, ISA, Lc, runs, pr, phr, psi = analyse(T)
print("T =", T, " n =", n)
print(
    "run records (letter, width) in BWT order:", [(c, w) for c, w, s in runs], " primary row =", pr
)
print("rows: y SA L")
for y in range(n):
    print(f"  {y:2d} {SA[y]:2d} {Lc[y]}  {T[SA[y] :] + T[: SA[y]]}")
print("Phi-phrases from run heads b: (b, q=SA[b], Phi(q)=SA[b-1], length, shift)")
for p in sorted(phr, key=lambda t: t[1]):
    print("  ", p)
