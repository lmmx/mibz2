"""19:01Z: hybrid policy (ChatGPT 19:01 §1): greedy phase roles, bipartition completed by the best of 16 random
completions, then the full stretch rule; against phase rounds and random-bipartition stretch rounds on itinerary bands.
Also ChatGPT's rotation recurrence (W,S) -> (3W+2S, W+S): rounds and max band count under phase rounds."""

import sys, os, random, io, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
from observable_recompression_check import init, bands, induce, structure, choose
from phase_rounds import phases


def roles_of(sel):
    role = {}
    for a, b in sel:
        role[a] = "P"
        role[b] = "Q"
    return role


def run(perm, lab0, mode, rng, tries=16):
    rows, f, obs = init(perm, lab0, mode)
    D = []
    R = 0
    prods = 0
    blocks = 0
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
            blocks += 1
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(
                {(lab[x], len(o2[x]) if mode == "itin" else o2[x]) for x in rows2 if f[x] in U}
            )
        else:
            atoms, corner, _, _ = structure(rows, f, lab)
            role = roles_of(phases(rows, f, lab, atoms, corner))
            best = None
            for _ in range(tries):
                P = {
                    a
                    for a in range(d)
                    if role.get(a) == "P" or (a not in role and rng.random() < 0.5)
                }
                sel = choose(rows, f, lab, d, atoms, corner, P, "stretch")
                m = sum(atoms[q][1] - atoms[q][0] for q in sel)
                if best is None or m > best[0]:
                    best = (m, sel)
            sel = best[1] or [q for q in atoms if q[0] != q[1]][:1]
            U = {rows[i] for q in sel for i in range(atoms[q][0], atoms[q][1])}
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(sel)
        rows, f, obs = rows2, f2, o2
        R += 1
    return dict(R=R, D=D, prods=prods, blocks=blocks)


if __name__ == "__main__":
    from phase_rounds import run as prun

    with contextlib.redirect_stdout(io.StringIO()):
        import recompression_check as rc
    cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16, 32)}
    C = rc.corpus()
    for nm in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
        cases[nm] = oc.bwt_input(C[nm])
    print(
        f"{'case':20s} {'r':>5s} | phases R prods sumd/r | stretch R prods sumd/r | hybrid R prods sumd/r"
    )
    for nm, (p, lab) in cases.items():
        r = max(lab) + 1
        a = prun(p, lab, "itin")
        b = oc.run(p, lab, "itin", "stretch", random.Random(9))
        h = run(p, lab, "itin", random.Random(9))
        print(
            f"{nm:20s} {r:5d} | {a['R']:3d} {a['prods']:5d} {sum(a['D']) / r:6.2f} | {b['R']:3d} {b['prods']:5d} {sum(b['D']) / r:6.2f} | {h['R']:3d} {h['prods']:5d} {sum(h['D']) / r:6.2f}",
            flush=True,
        )
    # ChatGPT's rotation recurrence
    W, S = 1, 1
    for t in range(1, 6):
        W, S = 3 * W + 2 * S, W + S
        n = W + S
        perm = [(x + S) % n for x in range(n)]
        pp, lab = oc.perm_input(perm)
        a = prun(pp, lab, "itin")
        print(
            f"rotation by s={S} on n={n} (w={W}=2s+{W - 2 * S}): phase R={a['R']}, d sequence max {max(a['D'])}, d0={a['D'][0]}"
        )
