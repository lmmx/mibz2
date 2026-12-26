"""Brute-force exactness and refusal-equivalence check for B3's J-walk (checker, independent).

Random small cyclic strings (valid BWTs) and random L arrays with random primary (malformed: psi may have several
cycles). Retained set = maximal L runs of width <= LIMIT plus the primary (Open's rule with a small LIMIT so small
inputs have structure). next = first return of psi on R. B3 greedy: decreasing byte order, u literal of byte a,
v = next(u) literal of byte c > a, v not an anchor, v not patched. J(x) = next^2(x) if x patched else next(x).

Checks, per input:
  * independence: P and next(P) disjoint;
  * acceptance equivalence: Open accepts (mass == n, taken == m, followers one cycle) iff the J-chase accepts
    (mass == n, taken_J == m - |P|, followers one cycle); also against the inventor's form taken_J + pairs == m;
  * on acceptance, J output == plain output == the true text rotation (valid inputs).
Usage: python3 bf.py [trials]
"""
import random
import sys


def bwt(s):
    n = len(s)
    rots = sorted(range(n), key=lambda i: s[i:] + s[:i])
    L = [s[(i - 1) % n] for i in rots]
    return L, rots.index(0)


def build(L, p, limit):
    n = len(L)
    F = sorted(L)
    order = sorted(range(n), key=lambda i: (L[i], i))      # psi[j] = L-row of F-row j (stable)
    psi = order
    keep = [False] * n
    i = 0
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        if j - i <= limit:
            for k in range(i, j):
                keep[k] = True
        i = j
    keep[p] = True
    R = [i for i in range(n) if keep[i]]
    rank = {x: k for k, x in enumerate(R)}
    m = len(R)
    nxt = [0] * m
    word = [None] * m
    for k, x in enumerate(R):
        w = [F[x]]
        y = psi[x]
        steps = 1
        while not keep[y] and steps <= n:
            w.append(F[y])
            y = psi[y]
            steps += 1
        nxt[k] = rank[y]
        word[k] = w
    return F, R, rank, nxt, word


def chase(m, root, J, nanch):
    at = [(root + i * m // nanch) % m for i in range(nanch)]
    aset = {a: i for i, a in enumerate(at)}
    if len(aset) != nanch:
        return None
    taken = 0
    follower = [None] * nanch
    seq = {}
    for i, a in enumerate(at):
        x = a
        path = []
        while True:
            path.append(x)
            taken += 1
            if taken > m:
                return None
            x = J[x]
            if x in aset:
                follower[i] = aset[x]
                break
        seq[i] = path
    # single cycle from segment 0
    seen = [False] * nanch
    s = 0
    order = []
    for _ in range(nanch):
        if seen[s]:
            return None
        seen[s] = True
        order.append(s)
        s = follower[s]
    if s != 0 or not all(seen):
        return None
    return taken, [x for s in order for x in seq[s]]


def trial(rng, stats):
    limit = rng.choice([1, 1, 2, 3])
    k = rng.choice([2, 3, 4, 5, 8])
    n = rng.randint(6, 160)
    valid = rng.random() < 0.6
    if valid:
        mode = rng.random()
        if mode < 0.15:                                   # periodic / low-entropy adversarial strings
            base = [rng.randrange(k) for _ in range(rng.randint(1, 4))]
            s = (base * (n // len(base) + 1))[:n]
            if rng.random() < 0.5:
                s[rng.randrange(n)] = rng.randrange(k)
        elif mode < 0.3:
            s = sorted(rng.randrange(k) for _ in range(n))
        else:
            s = [rng.randrange(k) for _ in range(n)]
        L, p = bwt(s)
    else:
        L = [rng.randrange(k) for _ in range(n)]
        p = rng.randrange(n)
        s = None
    F, R, rank, nxt, word = build(L, p, limit)
    m = len(R)
    nanch = min(4, m)
    root = rank[p]
    at = {(root + i * m // nanch) % m for i in range(nanch)}
    lit = [len(w) == 1 for w in word]
    fb = [w[0] for w in word]
    patched = [False] * m
    for a in sorted(set(fb), reverse=True):
        for u in range(m):
            if fb[u] != a or not lit[u]:
                continue
            v = nxt[u]
            if lit[v] and fb[v] > a and v not in at and not patched[v]:
                patched[u] = True
    P = sum(patched)
    for u in range(m):
        if patched[u]:
            assert not patched[nxt[u]], "independence"
    J = [nxt[nxt[x]] if patched[x] else nxt[x] for x in range(m)]
    mass = sum(len(w) for w in word)
    plain = chase(m, root, nxt, nanch)
    jc = chase(m, root, J, nanch)
    acc_plain = mass == n and plain is not None and plain[0] == m
    acc_j = mass == n and jc is not None and jc[0] == m - P
    acc_j2 = mass == n and jc is not None and jc[0] + sum(patched[x] for x in jc[1]) == m
    assert acc_plain == acc_j == acc_j2, (L, p, limit, acc_plain, acc_j, acc_j2)
    stats["accept" if acc_plain else "refuse"] += 1
    stats["patched"] += P
    stats["m"] += m
    if acc_plain:
        out_p = [b for x in plain[1] for b in word[x]]
        out_j = []
        for x in jc[1]:
            out_j += word[x] + (word[nxt[x]] if patched[x] else [])
        assert out_p == out_j, "J output differs"
        if valid:
            assert out_p == s, "plain output differs from text"
            stats["valid_checked"] += 1
    elif valid:
        stats["valid_refused"] += 1       # e.g. periodic strings: psi has several cycles, Open refuses too


if __name__ == "__main__":
    N = int(sys.argv[1]) if len(sys.argv) > 1 else 20000
    rng = random.Random(20261226)
    stats = dict(accept=0, refuse=0, patched=0, m=0, valid_checked=0, valid_refused=0)
    for _ in range(N):
        trial(rng, stats)
    print(f"trials {N}: accepted {stats['accept']} refused {stats['refuse']} (valid-but-refused "
          f"{stats['valid_refused']}); valid texts reproduced {stats['valid_checked']}; patched/m "
          f"{stats['patched']}/{stats['m']} = {stats['patched']/stats['m']:.3f}; acceptance equivalence and "
          f"output equality: all assertions held")
