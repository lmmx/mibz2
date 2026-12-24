"""19:36Z certificate on the unmodified hybrid: per round, score s(U) = M/m + J(U)/(8 d0) against the threshold
(eps/40)(4 + F/d0) with eps = 1; also the cumulative (windowed from the start) version."""

import sys, os, random, io, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
from observable_recompression_check import init, bands, induce, structure, choose
from phase_rounds import phases


def run(perm, lab0, rng, eps=1.0, tries=16):
    rows, f, obs = init(perm, lab0, "itin")
    n = len(perm)
    d0 = bands(rows, f, obs)[1]
    passes = 0
    R = 0
    cs = 0.0
    ct = 0.0
    cum_ok = True
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        finv = {y: x for x, y in f.items()}
        X = set(rows)
        m = len(rows)
        atom = {y: (lab[finv[y]], lab[y]) for y in rows}
        F = sum(1 for j in range(1, n) if (j - 1 in X) != (j in X))
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
        else:
            atoms, corner, _, _ = structure(rows, f, lab)
            role = {}
            for a, b in phases(rows, f, lab, atoms, corner):
                role[a] = "P"
                role[b] = "Q"
            best = None
            for _ in range(tries):
                P = {
                    a
                    for a in range(d)
                    if role.get(a) == "P" or (a not in role and rng.random() < 0.5)
                }
                s = choose(rows, f, lab, d, atoms, corner, P, "stretch")
                mass = sum(atoms[q][1] - atoms[q][0] for q in s)
                if best is None or mass > best[0]:
                    best = (mass, s)
            s = best[1] or [q for q in atoms if q[0] != q[1]][:1]
            U = {rows[i] for q in s for i in range(atoms[q][0], atoms[q][1])}
        J = 0
        for y in U:
            for z in (y - 1, y + 1):
                if 0 <= z < n:
                    if z not in X:
                        J += 1
                    elif atom[z] != atom[y]:
                        J -= 1
        score = len(U) / m + J / (8 * d0)
        thr = (eps / 40) * (4 + F / d0)
        passes += score >= thr
        cs += score
        ct += thr
        cum_ok = cum_ok and cs >= ct
        R += 1
        rows, f, obs = induce(rows, f, obs, U)
    return R, passes, cum_ok


cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16, 32)}
C = rc.corpus()
for nm in (
    "random binary 800",
    "Thue-Morse 1024",
    "journal text 2500",
    "periodic+noise 1500",
    "Fibonacci 610",
):
    cases[nm] = oc.bwt_input(C[nm])
for nm, (p, lab) in cases.items():
    R, ps, ok = run(p, lab, random.Random(9))
    print(
        f"{nm:20s}: hybrid rounds {R}, rounds clearing the eps=1 threshold {ps}, cumulative certificate holds at every prefix: {ok}",
        flush=True,
    )
