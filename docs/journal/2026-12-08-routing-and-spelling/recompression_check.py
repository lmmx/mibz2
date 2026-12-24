"""17:24Z: recompression realised as first returns of the exchange (ChatGPT §3), the band calculus, and band-neutral
recompression. Exchanges are explicit permutations; bands are maximal intervals of the current (collapsed) row order on
which the current map is a translation; atom (A,B) = J_A ∩ I_B.
 (1) Block rounds (remove rows whose predecessor band is their own band): d'/d <= 2.
 (2) Pair rounds (best of 16 random bipartitions P,Q; remove atoms (A,B), A in P, B in Q): removed fraction >= 1/4,
     U ∩ pi(U) = ∅.
 (3) delta(atom) = 1 - c(atom), c = number of its endpoints that are corners (top and bottom cut at once; the domain ends
     count), #atoms = 2d - 1 - z and sum delta = 2d - 3 - 3z (z interior corners); after any pair round
     d' <= d + sum_{removed} delta.
 (4) Full recompression against band-neutral recompression (pair rounds keep only delta <= 0 atoms) and against the
     free-first largest-cell Rauzy schedule batched by disjoint participants."""

import collections, os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_lane_packet_check import geometry
from rauzy_pieces import lf_of, pieces
from binary_family_check import Lk, disjoint_rounds


def bwt(t):
    n = len(t)
    rot = sorted(range(n), key=lambda i: t[i:] + t[:i])
    return tuple(t[(i - 1) % n] for i in rot)


def fib(m):
    a, b = "0", "01"
    while len(b) < m:
        a, b = b, b + a
    return b[:m]


def tm(m):
    return "".join(str(bin(i).count("1") % 2) for i in range(m))


def bands_of(rows, f):
    pos = {x: i for i, x in enumerate(rows)}
    lab = {}
    b = 0
    for i, x in enumerate(rows):
        if i > 0 and pos[f[x]] != pos[f[rows[i - 1]]] + 1:
            b += 1
        lab[x] = b
    return lab, b + 1


def induce(rows, f, removed):
    keep = [x for x in rows if x not in removed]
    g = {}
    for x in keep:
        y = f[x]
        while y in removed:
            y = f[y]
        g[x] = y
    return keep, g


def atoms(rows, f, lab):
    pos = {x: i for i, x in enumerate(rows)}
    finv = {y: x for x, y in f.items()}
    I = collections.defaultdict(list)
    J = collections.defaultdict(list)
    At = collections.defaultdict(list)
    for x in rows:
        I[lab[x]].append(pos[x])
        J[lab[x]].append(pos[f[x]])
    for y in rows:
        At[(lab[finv[y]], lab[y])].append(pos[y])
    out = {}
    for (A, B), P in At.items():
        lo, hi = min(P), max(P)
        Ilo, Ihi = min(I[B]), max(I[B])
        Jlo, Jhi = min(J[A]), max(J[A])
        wI = (lo, hi) == (Ilo, Ihi)
        wJ = (lo, hi) == (Jlo, Jhi)
        if wI and wJ:
            dl = -1
        elif wJ:
            dl = 0 if (lo == Ilo) != (hi == Ihi) else 1
        elif wI:
            dl = 0 if (lo == Jlo) != (hi == Jhi) else 1
        else:
            dl = 1
        out[(A, B)] = (set(rows[i] for i in P), dl, lo, hi + 1)
    return out


def run(col, rng, neutral, stats, tries=16):
    lf = lf_of(col)
    rows = list(range(len(col)))
    f = {x: lf[x] for x in rows}
    D = []
    R = fallback = up = cells = power = 0
    nfrac = []
    while len(rows) > 1:
        lab, d = bands_of(rows, f)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        m = len(rows)
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
            power += len({lab[y] for y in block})
            rows2, f2 = induce(rows, f, U)
            stats["block max d'/d"] = max(stats["block max d'/d"], bands_of(rows2, f2)[1] / d)
        else:
            At = atoms(rows, f, lab)
            top = {i for i in range(1, m) if lab[rows[i]] != lab[rows[i - 1]]}
            bot = {i for i in range(1, m) if lab[finv[rows[i]]] != lab[finv[rows[i - 1]]]}
            corner = (top & bot) | {0, m}
            z = len(top & bot)
            for S_, dl, lo, hi in At.values():
                stats["delta = 1 - c"] += dl == 1 - ((lo in corner) + (hi in corner))
                stats["atoms"] += 1
            stats["levels"] += 1
            stats["levels with #atoms = 2d-1-z and sum delta = 2d-3-3z"] += (
                len(At) == 2 * d - 1 - z and sum(v[1] for v in At.values()) == 2 * d - 3 - 3 * z
            )
            nfrac.append(sum(len(v[0]) for v in At.values() if v[1] <= 0) / m)
            best = None
            for _ in range(tries):
                P = {a for a in range(d) if rng.random() < 0.5}
                sel = [
                    k for k in At if k[0] in P and k[1] not in P and (not neutral or At[k][1] <= 0)
                ]
                mass = sum(len(At[k][0]) for k in sel)
                if best is None or mass > best[0]:
                    best = (mass, sel)
            if best[0] == 0:
                fallback += 1
                for _ in range(tries):
                    P = {a for a in range(d) if rng.random() < 0.5}
                    sel = [k for k in At if k[0] in P and k[1] not in P]
                    mass = sum(len(At[k][0]) for k in sel)
                    if mass > best[0]:
                        best = (mass, sel)
            sel = best[1]
            U = set().union(*[At[k][0] for k in sel])
            cells += len(sel)
            assert not (U & {f[u] for u in U})
            stats["pair min removed fraction"] = min(stats["pair min removed fraction"], len(U) / m)
            rows2, f2 = induce(rows, f, U)
            d2 = bands_of(rows2, f2)[1] if len(rows2) > 1 else 1
            stats["pair rounds"] += 1
            stats["pair rounds violating d' <= d + sum delta"] += d2 > d + sum(
                At[k][1] for k in sel
            )
            for k in sel:
                stats[f"removed atoms with delta {At[k][1]:+d}"] += 1
        if len(rows2) > 1:
            up += bands_of(rows2, f2)[1] > d
        rows, f = rows2, f2
        R += 1
    return dict(R=R, D=D, fallback=fallback, up=up, cells=cells, power=power, nfrac=nfrac)


def corpus():
    rng = random.Random(4)
    here = os.path.dirname(os.path.abspath(__file__))
    src = open(os.path.join(here, "README.md"), encoding="utf8").read()[:2500]
    cases = {f"L_{k}": Lk(k) for k in (10, 25)}
    texts = {
        "random binary 800": "".join(rng.choice("ab") for _ in range(800)),
        "random 4-ary 800": "".join(rng.choice("acgt") for _ in range(800)),
        "Fibonacci 610": fib(610),
        "Thue-Morse 1024": tm(1023) + "x",
        "journal text 2500": src,
        "periodic+noise 1500": "".join(
            ("abcab" if rng.random() > 0.03 else "abdab") for _ in range(300)
        ),
    }
    for name, t in texts.items():
        cases[name] = bwt(t)
    return cases


if __name__ == "__main__":
    fresh = lambda: collections.Counter({"pair min removed fraction": 1.0, "block max d'/d": 0.0})
    stats, fstats = fresh(), fresh()
    print(
        f"{'case':20s} {'n':>5s} {'r':>5s} {'r2-1':>5s} | {'Rauzy S':>7s} {'rnds':>4s} | {'full: rnds':>10s} {'sum d/r':>7s} {'max d/r':>7s} | "
        f"{'neutral: rnds':>13s} {'fb':>2s} {'sum d/r':>7s} {'max d/r':>7s} {'up':>2s} {'cells':>5s} {'power':>5s} {'min nm':>6s}"
    )
    for name, col in corpus().items():
        b = geometry(col)
        assert b
        r = len(b)
        R0, S, _ = disjoint_rounds(dict(b))
        full = run(col, random.Random(9), False, fstats)
        neu = run(col, random.Random(9), True, stats)
        print(
            f"{name:20s} {len(col):5d} {r:5d} {pieces(col, 2) - 1:5d} | {S:7d} {R0:4d} | {full['R']:10d} {sum(full['D']) / r:7.2f} "
            f"{max(full['D']) / r:7.2f} | {neu['R']:13d} {neu['fallback']:2d} {sum(neu['D']) / r:7.2f} {max(neu['D']) / r:7.2f} "
            f"{neu['up']:2d} {neu['cells']:5d} {neu['power']:5d} {min(neu['nfrac']):6.3f}"
        )
    for label, st in (("full recompression", fstats), ("band-neutral recompression", stats)):
        print(label + ":", {k: (round(v, 3) if isinstance(v, float) else v) for k, v in st.items()})
