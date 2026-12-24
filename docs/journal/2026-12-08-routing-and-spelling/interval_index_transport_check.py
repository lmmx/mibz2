"""19:51Z: the survivor-interval index C(i) satisfies C(f(i)) = C(i) + c_A on every itinerary band A, at every state of
uniform-policy runs; F = 2 C(N-1) + [0 deleted] + [n-1 deleted]; and the binary witness L = 1 0 1 0^{n-3} (delete row 2,
then n-2, n-4, ..., 4) ends with three itinerary bands and F = n - 2."""

import sys, os, random, io, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    from staircase_obstruction_check import obstruction
from observable_recompression_check import init, bands, induce, structure
import uniform_removal_check as ur


def Cidx(rows):
    C = [0] * len(rows)
    for i in range(1, len(rows)):
        C[i] = C[i - 1] + (rows[i] > rows[i - 1] + 1)
    return C


cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16)}
cases["obstruction k=14"] = oc.perm_input(obstruction(14))
C_ = rc.corpus()
for nm in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
    cases[nm] = oc.bwt_input(C_[nm])
states = ok = fok = 0
for nm, (p, lab0) in cases.items():
    for seed in range(3):
        rng = random.Random(seed)
        rows, f, obs = init(p, lab0, "itin")
        n = len(p)
        while len(rows) > 1:
            lab, d = bands(rows, f, obs)
            pos = {x: i for i, x in enumerate(rows)}
            C = Cidx(rows)
            shift = {}
            good = True
            for x in rows:
                dlt = C[pos[f[x]]] - C[pos[x]]
                if shift.setdefault(lab[x], dlt) != dlt:
                    good = False
            states += 1
            ok += good
            X = set(rows)
            F = sum(1 for j in range(1, n) if (j - 1 in X) != (j in X))
            fok += F == 2 * C[-1] + (0 not in X) + ((n - 1) not in X)
            finv = {y: x for x, y in f.items()}
            if rng.random() < 0.8:
                atoms, corner, _, _ = structure(rows, f, lab)
                P = {a for a in range(d) if rng.random() < 0.5}
                U = {
                    rows[i]
                    for s in ur.subset(ur.stretches(atoms, corner, P), 1.0, rng)
                    for q in s
                    for i in range(atoms[q][0], atoms[q][1])
                }
            else:
                ch = set(ur.subset(list(range(d)), 1.0, rng))
                U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in ch}
            rows, f, obs = induce(rows, f, obs, U)
print(
    f"{states} states: C(f(i)) - C(i) constant on every itinerary band in {ok}; F = 2C(N-1) + [0 deleted] + [n-1 deleted] in {fok}"
)
for n in (8, 12, 20, 40):
    col = tuple([1, 0, 1] + [0] * (n - 3))
    p, lab0 = oc.bwt_input(col)
    rows, f, obs = init(p, lab0, "itin")
    single = oc.bands(rows, f, obs)[1]
    for y in [2] + list(range(n - 2, 3, -2)):
        rows, f, obs = induce(rows, f, obs, {y})
    X = set(rows)
    F = sum(1 for j in range(1, n) if (j - 1 in X) != (j in X))
    print(
        f"L=1 0 1 0^{n - 3}: initial bands {single}, survivors {rows}, itinerary bands {bands(rows, f, obs)[1]}, F={F} (n-2={n - 2})"
    )
