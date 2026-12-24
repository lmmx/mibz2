"""19:22Z: ChatGPT's uniform-removal policy. Each round: with probability 4/5 a pair round (independent fair P/Q roles
per band; maximal runs of P->Q atoms inside each segment are the candidate stretches; each retained with marginal
probability eps by a uniformly chosen subset of randomly rounded size); with probability 1/5 a power round (the same
subset sampling over bands; selected self-overlapping bands lose their self-atoms). Every live row is removed with
probability eps/5. Reports R, W = sum d_t against d0 (1 + ln(n/d0)), max d_t / d0 and productions."""

import sys, os, math, random, io, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
from observable_recompression_check import init, bands, induce, structure


def subset(items, eps, rng):
    k = eps * len(items)
    m = int(k) + (1 if rng.random() < k - int(k) else 0)
    return rng.sample(items, m)


def stretches(atoms, corner, P):
    cand = sorted((lo, hi, q) for q, (lo, hi, c) in atoms.items() if q[0] in P and q[1] not in P)
    runs = []
    for lo, hi, q in cand:
        if runs and runs[-1][1] == lo and lo not in corner:
            runs[-1][1] = hi
            runs[-1][2].append(q)
        else:
            runs.append([lo, hi, [q]])
    return [r[2] for r in runs]


def run(perm, lab0, mode, eps, rng):
    rows, f, obs = init(perm, lab0, mode)
    D = []
    R = 0
    prods = 0
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        if rng.random() < 0.8:
            atoms, corner, _, _ = structure(rows, f, lab)
            P = {a for a in range(d) if rng.random() < 0.5}
            sel = [q for st in subset(stretches(atoms, corner, P), eps, rng) for q in st]
            U = {rows[i] for q in sel for i in range(atoms[q][0], atoms[q][1])}
            prods += len(sel)
            rows2, f2, o2 = induce(rows, f, obs, U)
        else:
            chosen = set(subset(list(range(d)), eps, rng))
            U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in chosen}
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(
                {(lab[x], len(o2[x]) if mode == "itin" else o2[x]) for x in rows2 if f[x] in U}
            )
        rows, f, obs = rows2, f2, o2
        R += 1
    return R, D, prods


if __name__ == "__main__":
    with contextlib.redirect_stdout(io.StringIO()):
        import recompression_check as rc
        from staircase_obstruction_check import obstruction
        from minimal_stratum_chain_check import family, perm_of
    cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16)}
    cases["obstruction k=14"] = oc.perm_input(obstruction(14))
    cases["obstruction k=26"] = oc.perm_input(obstruction(26))
    cases["two-storey M=64"] = oc.perm_input(oc.two_storey(64))
    C = rc.corpus()
    for nm in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
        cases[nm] = oc.bwt_input(C[nm])
    print(
        f"{'case':20s} {'n':>5s} {'d0':>5s} | eps: R  W/(d0(1+ln(n/d0)))  max d/d0  prods (mean of 5 seeds)"
    )
    for nm, (p, lab) in cases.items():
        d0 = oc.bands(*oc.init(p, lab, "itin"))[1]
        n = len(p)
        parts = []
        for eps in (1.0, 0.5):
            Rs = []
            Ws = []
            Ms = []
            Ps = []
            for seed in range(5):
                R, D, P = run(p, lab, "itin", eps, random.Random(seed))
                Rs.append(R)
                Ws.append(sum(D) / (d0 * (1 + math.log(n / d0))))
                Ms.append(max(D) / d0)
                Ps.append(P)
            parts.append(
                f"{eps}: {sum(Rs) / 5:5.1f} {sum(Ws) / 5:6.2f} {max(Ms):5.2f} {sum(Ps) / 5:7.1f}"
            )
        print(f"{nm:20s} {n:5d} {d0:5d} | " + " | ".join(parts), flush=True)
