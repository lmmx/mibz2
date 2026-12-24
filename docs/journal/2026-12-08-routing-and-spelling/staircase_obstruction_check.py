"""18:46Z: ChatGPT's reduced single-cycle obstruction f(jM+t) = M p(j) + t + 1 mod n (k = 2h, h odd, M = 4k,
p(j) = j+1 for even j, j+3 for odd j, mod k): rounds of zero-growth stretch recompression (itinerary bands, best of 16
random bipartitions) needed to remove the first half of the rows, with the band count; and the four-letter
single-round example (top X,A,Z,V,B,Y with widths 1,M,5,5,M+2,1; bottom Z,X,B,A,Y,V) as a single cycle.
Usage: python3 staircase_obstruction_check.py [k ...]   (default 14 26 50)"""

import contextlib, io, os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
from observable_recompression_check import init, bands, induce, structure, choose


def obstruction(k):
    M = 4 * k
    n = k * M
    p = lambda j: (j + 1) % k if j % 2 == 0 else (j + 3) % k
    return [(M * p(x // M) + x % M + 1) % n for x in range(n)]


def single_cycle(perm):
    x = 0
    c = 1
    while perm[x] != 0:
        x = perm[x]
        c += 1
    return c == len(perm)


def first_half(perm, lab, policy="stretch", tries=16):
    rows, f, obs = init(perm, lab, "itin")
    n = len(perm)
    R = 0
    D = []
    rng = random.Random(9)
    while len(rows) > n // 2:
        lab_, d = bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab_[finv[y]] == lab_[y]}
        if block:
            U = block
        else:
            atoms, corner, _, _ = structure(rows, f, lab_)
            best = None
            for _ in range(tries):
                P = {a for a in range(d) if rng.random() < 0.5}
                sel = choose(rows, f, lab_, d, atoms, corner, P, policy)
                m = sum(atoms[q][1] - atoms[q][0] for q in sel)
                if best is None or m > best[0]:
                    best = (m, sel)
            U = {rows[i] for q in best[1] for i in range(atoms[q][0], atoms[q][1])}
            if not U:
                break
        rows, f, obs = induce(rows, f, obs, U)
        R += 1
    return R, D


if __name__ == "__main__":
    for k in [int(a) for a in sys.argv[1:]] or [14, 26, 50]:
        perm = obstruction(k)
        pp, lab = oc.perm_input(perm)
        R, D = first_half(pp, lab)
        print(
            f"k={k} n={len(perm)} single cycle={single_cycle(perm)} bands={max(lab) + 1}: first-half stretch rounds {R}, d {min(D)}..{max(D)}, sum d {sum(D)}"
        )
    for M in (9, 15):
        names = ["X", "A", "Z", "V", "B", "Y"]
        w = dict(zip(names, (1, M, 5, 5, M + 2, 1)))
        bot = ["Z", "X", "B", "A", "Y", "V"]
        top = {}
        s = 0
        for c in names:
            top[c] = s
            s += w[c]
        b0 = {}
        s = 0
        for c in bot:
            b0[c] = s
            s += w[c]
        perm = [None] * s
        for c in names:
            for j in range(w[c]):
                perm[top[c] + j] = b0[c] + j
        print(f"four-letter example M={M}: n={s}, single cycle={single_cycle(perm)}")
