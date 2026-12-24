"""19:36Z: original-coordinate boundary count F(X) and ChatGPT's two structural bounds, d <= d0 + F/2 and
#(originally adjacent live pairs in different current atoms) <= 2(d0 - 1), on every state of uniform-policy runs
(itinerary bands); and the all-P completion of the hybrid on the tiers."""

import sys, os, random, io, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    from staircase_obstruction_check import obstruction
from observable_recompression_check import init, bands, induce, structure, choose
import uniform_removal_check as ur
from phase_rounds import phases


def check_states(perm, lab0, rng, eps=1.0):
    rows, f, obs = init(perm, lab0, "itin")
    n = len(perm)
    d0 = bands(rows, f, obs)[1]
    st = [0, 0, 0]
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        finv = {y: x for x, y in f.items()}
        X = set(rows)
        F = sum(1 for j in range(1, n) if (j - 1 in X) != (j in X))
        cross = sum(
            1
            for j in range(1, n)
            if j - 1 in X and j in X and (lab[finv[j - 1]], lab[j - 1]) != (lab[finv[j]], lab[j])
        )
        st[0] += 1
        st[1] += d <= d0 + F / 2
        st[2] += cross <= 2 * (d0 - 1)
        # one uniform round
        if rng.random() < 0.8:
            atoms, corner, _, _ = structure(rows, f, lab)
            P = {a for a in range(d) if rng.random() < 0.5}
            sel = [q for s in ur.subset(ur.stretches(atoms, corner, P), eps, rng) for q in s]
            U = {rows[i] for q in sel for i in range(atoms[q][0], atoms[q][1])}
        else:
            ch = set(ur.subset(list(range(d)), eps, rng))
            U = {y for y in rows if lab[finv[y]] == lab[y] and lab[y] in ch}
        rows, f, obs = induce(rows, f, obs, U)
    return st


def allP_hybrid(perm, lab0):
    rows, f, obs = init(perm, lab0, "itin")
    R = 0
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
        else:
            atoms, corner, _, _ = structure(rows, f, lab)
            sel = phases(rows, f, lab, atoms, corner)
            role = {}
            for a, b in sel:
                role[a] = "P"
                role[b] = "Q"
            P = {a for a in range(d) if role.get(a) != "Q"}
            s = (
                choose(rows, f, lab, d, atoms, corner, P, "stretch")
                or [q for q in atoms if q[0] != q[1]][:1]
            )
            U = {rows[i] for q in s for i in range(atoms[q][0], atoms[q][1])}
        rows, f, obs = induce(rows, f, obs, U)
        R += 1
    return R


if __name__ == "__main__":
    cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16)}
    cases["obstruction k=14"] = oc.perm_input(obstruction(14))
    C = rc.corpus()
    for nm in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
        cases[nm] = oc.bwt_input(C[nm])
    tot = [0, 0, 0]
    for nm, (p, lab) in cases.items():
        for seed in range(3):
            st = check_states(p, lab, random.Random(seed))
            tot = [a + b for a, b in zip(tot, st)]
    print(
        f"{tot[0]} states: d <= d0 + F/2 in {tot[1]}; cross-atom adjacent live pairs <= 2(d0-1) in {tot[2]}"
    )
    for k in (8, 16, 32):
        print(
            f"tiers k={k}: hybrid with all unlocked bands in P takes {allP_hybrid(*oc.tier_double(k))} rounds"
        )
