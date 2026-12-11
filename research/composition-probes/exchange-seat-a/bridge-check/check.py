"""Independent check of Seat C's 03:09 b-bridge lift, written from the turn's definitions only.
L(U) = c^(ka+1) b^1 U[1] b^2 U[2] ... b^(M-1) U[M-1] b^M for binary U over a<c with U[0] = c.
Checks, with the journal oracle `prepare` and Seat B's exact `decide`:
 1. single cycle of L(U) <=> single cycle of U (all U with U[0]=c, M <= 11);
 2. de Bruijn lifts at orders 3 and 4: all lifts share (F, K) and the first M forced records;
 3. exact minimax at q = ka on the de Bruijn family, and on the full order-4 class is not attempted.
Usage: python3 -B check.py"""
from itertools import product
from pathlib import Path
from runpy import run_path
root = Path(__file__).resolve().parents[2]
prepare = run_path(str(root / 'ternary-bucket-reachability/check.py'))['prepare']
decide = run_path(str(root / 'exchange-seat-b/bucket-access/check.py'))['decide']


def lift(U):
    ka = U.count('a')
    return 'c' * (ka + 1) + ''.join('b' * j + U[j] for j in range(1, len(U))) + 'b' * len(U)


def single(word):
    psi = sorted(range(len(word)), key=word.__getitem__)
    x, k = psi[0], 1
    while x != 0:
        x, k = psi[x], k + 1
    return k == len(word)


def runs(s):
    return tuple(sum(1 for i, ch in enumerate(s) if ch == z and (i == 0 or s[i - 1] != z)) for z in 'abc')


def bwt(w):
    return ''.join(r[-1] for r in sorted(w[i:] + w[:i] for i in range(len(w))))


def debruijn_bwts(d):
    """Last columns of all cyclic binary de Bruijn words of order d, letters a<c (brute force d<=4)."""
    N = 2 ** d
    out = set()
    for bits in product('ac', repeat=N):
        w = ''.join(bits)
        if w != min(w[i:] + w[:i] for i in range(N)):
            continue
        if len({(w + w)[i:i + d] for i in range(N)}) == N:
            out.add(bwt(w))
    return sorted(out)


if __name__ == '__main__':
    mism = total = 0
    for M in range(3, 12):
        for tail in product('ac', repeat=M - 1):
            U = 'c' + ''.join(tail)
            if 'a' not in U:
                continue
            total += 1
            mism += single(lift(U)) != single(U)
    print('lemma 1: words', total, 'mismatches', mism)

    for d in (3, 4):
        fam = debruijn_bwts(d)
        assert all(U[0] == 'c' for U in fam)
        cols = [(lift(U), prepare(lift(U))) for U in fam]
        assert all(p is not None for _, p in cols)
        first = {p[0] for _, p in cols}; K = {runs(L) for L, _ in cols}
        assert len(first) == 1 and len(K) == 1
        first, K = first.pop(), K.pop()
        ka, M = K[0], K[1]
        q = ka
        pool = [(L, p[1]) for L, p in cols]
        base = sum(K) - max(K)
        cost = base
        while not decide(first, pool, q, cost):
            cost += 1
        print(f'order {d}: {len(fam)} lifts, n={len(first)}, K={K}, budget {base}, exact minimax {cost}, '
              f'excess {cost - base}, floor m-d = {2 ** (d - 1) - d}')

    # Seat C's six-column excess-3 certificate, rebuilt from its U words.
    six = ['caaccccca', 'caccaccca', 'caccccaca', 'ccaccacca', 'ccaccccaa', 'ccccaacca']
    cols = [(lift(U), prepare(lift(U))) for U in six]
    first = cols[0][1][0]; K = runs(cols[0][0])
    assert all(p is not None and p[0] == first and runs(L) == K for L, p in cols)
    pool = [(L, p[1]) for L, p in cols]
    base = sum(K) - max(K); cost = base
    while not decide(first, pool, K[0], cost):
        cost += 1
    drops = []
    for i in range(6):
        sub = pool[:i] + pool[i + 1:]
        drops.append(decide(first, sub, K[0], cost - 1))
    print(f'six-column certificate: n={len(first)}, K={K}, budget {base}, exact {cost}, excess {cost - base}, '
          f'each one-column removal solvable in {cost - 1}: {all(drops)}')
