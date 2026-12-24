"""18:12Z: recompression with the observable attached, the exact price of a pair round, the stretch criterion, and
ChatGPT's two-storey, four-letter tier and compounding examples.

A band is a maximal interval of live rows with consecutive images AND equal observable: 'height' (return time, enough
for encoded positions) or 'itin' (the word of original labels read along the return; universal: every additive
observable constant on original bands and every finite-state action of the letter word is a function of it).
Original labels: runs of L for BWT columns, maximal translation bands for permutation inputs.
Policies for a pair round (best of 16 random bipartitions P,Q by removed mass; P->Q atoms are the candidates):
  c1      candidates with at least one corner endpoint (the 17:24Z band-neutral rule);
  stretch maximal runs of abutting candidates inside a segment (between consecutive corners): take runs touching a
          segment end and whole segments, and interior runs up to the number of whole segments (ChatGPT §1:
          d' - d = #interior stretches - #whole segments);
  full    all candidates.
Block rounds remove self-atoms J_A ∩ I_A first, charging one power production per (band, exponent)."""

import collections, contextlib, io, os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from rauzy_pieces import lf_of

with contextlib.redirect_stdout(io.StringIO()):
    import recompression_check as rc
    from binary_family_check import Lk


def init(perm, labels, mode):
    rows = list(range(len(perm)))
    f = {x: perm[x] for x in rows}
    obs = {x: (1 if mode == "height" else (labels[x],)) for x in rows}
    return rows, f, obs


def bands(rows, f, obs):
    pos = {x: i for i, x in enumerate(rows)}
    lab = {}
    b = 0
    for i, x in enumerate(rows):
        if i > 0 and (pos[f[x]] != pos[f[rows[i - 1]]] + 1 or obs[x] != obs[rows[i - 1]]):
            b += 1
        lab[x] = b
    return lab, b + 1


def induce(rows, f, obs, removed):
    keep = [x for x in rows if x not in removed]
    g = {}
    o = {}
    for x in keep:
        y = f[x]
        acc = obs[x]
        while y in removed:
            acc = acc + obs[y]
            y = f[y]
        g[x] = y
        o[x] = acc
    return keep, g, o


def structure(rows, f, lab):
    m = len(rows)
    pos = {x: i for i, x in enumerate(rows)}
    finv = {y: x for x, y in f.items()}
    top = {i for i in range(1, m) if lab[rows[i]] != lab[rows[i - 1]]}
    bot = {i for i in range(1, m) if lab[finv[rows[i]]] != lab[finv[rows[i - 1]]]}
    corner = (top & bot) | {0, m}
    At = collections.defaultdict(list)
    for y in rows:
        At[(lab[finv[y]], lab[y])].append(pos[y])
    atoms = {}
    for k, P in At.items():
        lo, hi = min(P), max(P) + 1
        assert hi - lo == len(P)
        atoms[k] = (lo, hi, (lo in corner) + (hi in corner))
    return atoms, corner, finv, pos


def price_T(rows, f, lab, U, sel_atom_of):
    # contacts in old band charts between marked intervals with different ids
    T = 0
    prev = None
    prevlab = None
    for x in rows:
        if x in U:
            mid = ("F", sel_atom_of[x])
        elif f[x] in U:
            mid = ("S", sel_atom_of[f[x]])
        else:
            mid = None
        if prevlab == lab[x] and mid is not None and prev is not None and mid != prev:
            T += 1
        prev = mid
        prevlab = lab[x]
    return T


def choose(rows, f, lab, d, atoms, corner, P, policy):
    cand = sorted((lo, hi, k) for k, (lo, hi, c) in atoms.items() if k[0] in P and k[1] not in P)
    if policy == "full":
        return [k for _, _, k in cand]
    if policy == "c1":
        return [k for lo, hi, k in cand if atoms[k][2] >= 1]
    # stretch: segments between consecutive corners; maximal runs of abutting candidate atoms inside a segment
    cs = sorted(corner)
    runs = []
    for lo, hi, k in cand:
        if runs and runs[-1][1] == lo and not (lo in corner):
            runs[-1][1] = hi
            runs[-1][2].append(k)
        else:
            runs.append([lo, hi, [k]])
    import bisect

    whole = []
    touch = []
    interior = []
    for lo, hi, ks in runs:
        i = bisect.bisect_right(cs, lo) - 1
        segl, segr = cs[i], cs[i + 1]
        if lo == segl and hi == segr:
            whole.append(ks)
        elif lo == segl or hi == segr:
            touch.append(ks)
        else:
            interior.append(ks)
    mass = lambda ks: sum(atoms[k][1] - atoms[k][0] for k in ks)
    interior.sort(key=mass, reverse=True)
    out = [k for ks in whole + touch for k in ks]
    for ks in interior[: len(whole)]:
        out += ks
    return out


def run(perm, labels, mode, policy, rng, tries=16, check=None, cap=10**6):
    rows, f, obs = init(perm, labels, mode)
    D = []
    R = 0
    prods = 0
    mu = []
    fb = 0
    while len(rows) > 1 and R < cap:
        lab, d = bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            # one power production per distinct exponent per band
            U = block
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(
                {(lab[x], len(o2[x]) if mode == "itin" else o2[x]) for x in rows2 if f[x] in U}
            )
        else:
            atoms, corner, _, _ = structure(rows, f, lab)
            m = len(rows)
            mu.append(sum(hi - lo for lo, hi, c in atoms.values() if c >= 1) / m)
            best = None
            for _ in range(tries):
                P = {a for a in range(d) if rng.random() < 0.5}
                sel = choose(rows, f, lab, d, atoms, corner, P, policy)
                mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                if best is None or mass > best[0]:
                    best = (mass, sel, P)
            if best[0] == 0:
                fb += 1
                for _ in range(tries):
                    P = {a for a in range(d) if rng.random() < 0.5}
                    sel = choose(rows, f, lab, d, atoms, corner, P, "full")
                    mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                    if mass > best[0]:
                        best = (mass, sel, P)
            sel = best[1]
            U = set()
            atom_of = {}
            for k in sel:
                for i in range(atoms[k][0], atoms[k][1]):
                    U.add(rows[i])
                    atom_of[rows[i]] = k
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(sel)
            if check is not None and len(rows2) > 1:
                d2 = bands(rows2, f2, o2)[1]
                T = price_T(rows, f, lab, U, atom_of)
                pred = d + sum(1 - atoms[k][2] for k in sel) - T
                check["rounds"] += 1
                check["exact"] += d2 == pred
                check["le"] += d2 <= pred
        rows, f, obs = rows2, f2, o2
        R += 1
    return dict(R=R, D=D, prods=prods, mu=mu, fb=fb)


def bwt_input(col):
    lf = lf_of(col)
    runs = []
    lab = []
    for i, c in enumerate(col):
        if i == 0 or c != col[i - 1]:
            runs.append(i)
        lab.append(len(runs) - 1)
    return lf, lab


def perm_input(perm):
    lab = []
    b = 0
    for x in range(len(perm)):
        if x > 0 and perm[x] != perm[x - 1] + 1:
            b += 1
        lab.append(b)
    return list(perm), lab


def two_storey(M):
    order = list(range(0, M, 2)) + list(range(M - 1, 0, -2))
    S = {order[i]: order[(i + 1) % M] for i in range(M)}
    perm = [0] * (2 * M)
    for i in range(M):
        perm[i] = M + i
        perm[M + i] = S[i]
    return perm


def tier_double(k):
    h = [2 * k - 1] + [2 * (k - i) for i in range(1, k)]
    base = "".join("b" * hi + "a" for hi in h)
    N = len(base)
    lf = lf_of(tuple(base))
    perm = [0] * (2 * N)
    col = []
    for e in (0, 1):
        for x in range(N):
            perm[e * N + x] = (1 - e) * N + lf[x]
            col.append((1 - e, base[x]))
    assert lf_of(tuple(col)) == perm and N == k * k + 2 * k - 1
    x = 0
    c = 1
    while perm[x] != 0:
        x = perm[x]
        c += 1
    assert c == 2 * N
    lab = []
    b = 0
    for i in range(2 * N):
        if i > 0 and col[i] != col[i - 1]:
            b += 1
        lab.append(b)
    return perm, lab


def floor_r2(perm, lab):
    n = len(perm)
    w = []
    x = 0
    for _ in range(n):
        w.append(lab[x])
        x = perm[x]
    return len({(w[i], w[(i + 1) % n]) for i in range(n)}) - 1


def rotation(k):
    return tuple(list(range(1, k + 1)) + [0] * (k + 2))


if __name__ == "__main__":
    # compounding certificate (translation bands, as in recompression_check) and bcab
    col = tuple([2] * 9 + [1] * 36 + [0] * 35)
    lf = rc.lf_of(col)
    rows = list(range(len(col)))
    f = {x: lf[x] for x in rows}
    seq = [(len(rows), rc.bands_of(rows, f)[1])]
    for op in ["B", 1, 2, "B", 1, 1, "B", 54, 29, 62, "B"]:
        lab, d = rc.bands_of(rows, f)
        finv = {y: x for x, y in f.items()}
        if op == "B":
            U = {y for y in rows if lab[finv[y]] == lab[y]}
        else:
            At = rc.atoms(rows, f, lab)
            P = {i for i in range(d) if op >> i & 1}
            U = set().union(
                *[v[0] for k, v in At.items() if k[0] in P and k[1] not in P and v[1] <= 0]
            )
        rows, f = rc.induce(rows, f, U)
        seq.append((len(rows), rc.bands_of(rows, f)[1]))
    print("compounding certificate c^9 b^36 a^35:", seq)
    lf = rc.lf_of((1, 2, 0, 1))
    r2_, f2_ = rc.induce([0, 1, 2, 3], {x: lf[x] for x in range(4)}, {3})
    print(
        "bcab: LF",
        lf,
        "-> survivors",
        r2_,
        "images",
        [r2_.index(f2_[x]) for x in r2_],
        "old steps [1, 2, 1]; translation bands",
        rc.bands_of(r2_, f2_)[1],
    )
    # two-storey facts and the whole-storey batch
    for M in (6, 8, 12):
        p, lab = perm_input(two_storey(M))
        rows, f, obs = init(p, lab, "itin")
        l, d = bands(rows, f, obs)
        atoms, corner, _, _ = structure(rows, f, l)
        mu = sum(hi - lo for lo, hi, c in atoms.values() if c >= 1) / len(rows)
        sel = choose(rows, f, l, d, atoms, corner, {l[0]}, "stretch")
        U = {rows[i] for k in sel for i in range(atoms[k][0], atoms[k][1])}
        r2, f2, o2 = induce(rows, f, obs, U)
        print(
            f"two-storey M={M}: d={d}, z={len(corner) - 2}, corner-adjacent mass {mu:.3f} = 2/M; batch P={{lower}} removes {len(U)} rows, d -> {bands(r2, f2, o2)[1]}"
        )
    # tables
    cases = {}
    for M in (16, 32, 64):
        cases[f"two-storey M={M}"] = perm_input(two_storey(M))
    for k in (4, 8, 12, 16):
        cases[f"tiers k={k}"] = tier_double(k)
    cases["L_25 (binary)"] = bwt_input(Lk(25))
    cases["rotation k=21"] = bwt_input(rotation(21))
    C = rc.corpus()
    for name in (
        "random binary 800",
        "Fibonacci 610",
        "Thue-Morse 1024",
        "journal text 2500",
        "periodic+noise 1500",
    ):
        cases[name] = bwt_input(C[name])
    check = collections.Counter()
    print(
        f"{'case':20s} {'n':>5s} {'r':>5s} {'floor':>5s} | "
        + " | ".join(
            f"{m}/{p}: R sumd/r maxd/r prods fb"
            for m in ("height", "itin")
            for p in ("c1", "stretch", "full")
        )
    )
    for name, (perm, lab) in cases.items():
        r = max(lab) + 1
        parts = []
        for mode in ("height", "itin"):
            for pol in ("c1", "stretch", "full"):
                out = run(
                    perm, lab, mode, pol, random.Random(9), check=check if mode == "itin" else None
                )
                parts.append(
                    f"{out['R']:4d} {sum(out['D']) / r:6.2f} {max(out['D']) / r:5.2f} {out['prods']:5d} {out['fb']:2d}"
                )
        print(
            f"{name:20s} {len(perm):5d} {r:5d} {floor_r2(perm, lab):5d} | " + " | ".join(parts),
            flush=True,
        )
    print(
        f"itinerary pair rounds: exact price d' = d + sum(1 - c) - T in {check['exact']} of {check['rounds']}; d' <= it in {check['le']}"
    )
