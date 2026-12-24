"""Checker: exhaustive / adversarial exactness of the independent FT kernel (ftk.py) against Open's replay and a
brute-force first-return oracle (psi walk), on (L, p, LIMIT) with EVERY primary row p.

Families:
  E: all strings over an s-letter alphabet of length 1..N (s=2: N2, s=3: N3), every p, LIMIT in LIMS
  R: random columns n <= 400, alphabet 1..6, LIMIT 1..16, run widths geometric, random p
  P: periodic texts T = u^k (u random primitive-or-not, k 2..40): L = BWT(T) by stable rotation sort, every row of
     the origPtr tie group as p, LIMIT 16 and 3 (R-free cycles when k > LIMIT)
  M: the R2-check malformed case L = a^17 b, p = 17, LIMIT 16 (a rigid cycle), and L = a^40, all p
usage: python3 exhaust.py N2 N3 NRAND SEED
"""
import itertools
import random
import sys
import time

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R3/checks/forward-band-sim")
import ftk  # noqa: E402

LIMS = (1, 2, 3)


def brute(L, p, limit, pieces):
    """first-return oracle: for each R row x walk psi to the next R row; return {D(x): (word, I(succ))}"""
    n = len(L)
    order = sorted(range(n), key=lambda i: (L[i], i))      # psi[j] = order[j]; F[j] = L[order[j]]
    F = [L[j] for j in order]
    R = [False] * n
    for (s, c, w, k) in pieces:
        if k:
            for x in range(s, s + w):
                R[x] = True
    D = {}
    for x in range(n):
        if R[x]:
            D[x] = len(D)
    Iord = sorted((x for x in range(n) if R[x]), key=lambda x: (L[x], x))
    I = {x: k for k, x in enumerate(Iord)}
    out = {}
    for x in range(n):
        if not R[x]:
            continue
        wd = [F[x]]
        y = order[x]
        steps = 0
        while not R[y]:
            wd.append(F[y]); y = order[y]; steps += 1
            if steps > n:
                raise RuntimeError("no return")
        out[D[x]] = (bytes(wd), I[y])
    return out


def check(L, p, limit, alph, stats):
    n = len(L)
    st, ln, ch = ftk.runs_of(L)
    pieces = ftk.split_pieces(st, ln, ch, p, limit)
    T = ftk.build(n, pieces, alph)
    bands, ev, splits, lrc, stat = ftk.kernel(T)
    fb = sorted(bands)
    ob, cnt = ftk.open_replay(n, pieces, alph)
    ok = fb == ob
    br = brute(L, p, limit, pieces)
    for (Ds, t, I0, wd) in fb:
        for j in range(t):
            w2, i2 = br[Ds + j]
            if w2 != wd or i2 != I0 + j:
                ok = False
    covered = sum(t for (_, t, _, _) in fb)
    ok &= covered == T.m
    stats["cases"] += 1
    stats["over"] += T.over > 0
    stats["rigid_cycle_cases"] += T.stats["rigid_cycles"] > 0
    stats["self_close_cases"] += cnt["self_close"] > 0
    stats["events"] += sum(ev.values())
    if not ok:
        stats["bad"] += 1
        if len(stats["examples"]) < 5:
            stats["examples"].append(dict(L=list(L), p=p, limit=limit, ft=fb, open=ob))
    return ok


def bwt_rot(Tt):
    n = len(Tt)
    rots = sorted(range(n), key=lambda i: (Tt[i:] + Tt[:i], i))
    L = [Tt[(i - 1) % n] for i in rots]
    p = rots.index(0)
    return L, p, rots


def main(N2, N3, NR, seed):
    t0 = time.time()
    res = {}
    for fam in ("E2", "E3", "R", "P", "M"):
        res[fam] = dict(cases=0, bad=0, over=0, rigid_cycle_cases=0, self_close_cases=0, events=0, examples=[])
    for s, N, fam in ((2, N2, "E2"), (3, N3, "E3")):
        for n in range(1, N + 1):
            for L in itertools.product(range(s), repeat=n):
                for limit in LIMS:
                    for p in range(n):
                        check(list(L), p, limit, s, res[fam])
    rng = random.Random(seed)
    for _ in range(NR):
        n = rng.randint(2, 400); s = rng.randint(1, 6); limit = rng.randint(1, 16)
        L = []
        while len(L) < n:
            c = rng.randrange(s); w = 1
            mean = rng.uniform(1, 2 * limit + 3)
            while rng.random() > 1.0 / mean and w < 4 * limit:
                w += 1
            L += [c] * w
        L = L[:n]
        check(L, rng.randrange(n), limit, s, res["R"])
    for _ in range(300):
        q = rng.randint(1, 7); s = rng.randint(2, 4); k = rng.randint(2, 40)
        u = [rng.randrange(s) for _ in range(q)]
        L, p0, rots = bwt_rot(u * k)
        # every row of the tie group of rotation 0 (rows decoding to T): rows r with rotation equal to T
        Tt = u * k
        grp = [r for r, i in enumerate(rots) if Tt[i:] + Tt[:i] == Tt]
        for limit in (16, 3):
            for p in grp:
                check(L, p, limit, s, res["P"])
    check([0] * 17 + [1], 17, 16, 2, res["M"])
    for p in range(40):
        check([0] * 40, p, 16, 1, res["M"])
    for fam, r in res.items():
        print(fam, {k: v for k, v in r.items() if k != "examples"}, flush=True)
        for e in r["examples"]:
            print("  MISMATCH", e)
    print(f"secs {time.time() - t0:.1f}")


if __name__ == "__main__":
    main(int(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]))
