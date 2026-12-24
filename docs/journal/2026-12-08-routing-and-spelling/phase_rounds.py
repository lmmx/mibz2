"""Winner-phase rounds: at every corner (segment end), on each side, take the maximal run of atoms going into the
segment that share a target (a top-tile phase) or share a source (an image-tile phase); accept phases greedily by
mass when their P/Q roles are consistent (sources in P, targets in Q). Selected stretches touch a segment end, so the
round is band-neutral by ChatGPT's stretch formula."""

import sys, random, collections, io, contextlib
import os

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
from observable_recompression_check import init, bands, induce, structure


def phases(rows, f, lab, atoms, corner):
    order = sorted(atoms.items(), key=lambda kv: kv[1][0])  # atoms by position
    at_lo = {v[0]: k for k, v in atoms.items()}
    at_hi = {v[1]: k for k, v in atoms.items()}
    cand = []
    for c in corner:
        for side in ("left", "right"):
            k = (
                at_hi.get(c) if side == "left" else at_lo.get(c)
            )  # atom ending at c (going left) / starting at c (going right)
            if k is None:
                continue
            for share in (0, 1):  # 0: common source, 1: common target
                run = [k]
                key = k[share]
                pos = atoms[k][0] if side == "left" else atoms[k][1]
                while True:
                    nk = at_hi.get(pos) if side == "left" else at_lo.get(pos)
                    if nk is None or pos in corner or nk[share] != key:
                        break
                    run.append(nk)
                    pos = atoms[nk][0] if side == "left" else atoms[nk][1]
                if any(a == b for a, b in run):
                    continue
                srcs = {a for a, _ in run}
                tgts = {b for _, b in run}
                if srcs & tgts:
                    continue
                cand.append((sum(atoms[x][1] - atoms[x][0] for x in run), run, srcs, tgts))
    cand.sort(key=lambda t: -t[0])
    role = {}
    sel = set()
    for mass, run, srcs, tgts in cand:
        if any(role.get(a) == "Q" for a in srcs) or any(role.get(b) == "P" for b in tgts):
            continue
        for a in srcs:
            role[a] = "P"
        for b in tgts:
            role[b] = "Q"
        sel |= set(run)
    # any other atom consistent with the roles can be added only if it touches a segment end; keep it simple: phases only
    return list(sel)


def run(perm, lab0, mode, rng=None):
    rows, f, obs = init(perm, lab0, mode)
    D = []
    R = 0
    prods = 0
    fb = 0
    while len(rows) > 1:
        lab, d = bands(rows, f, obs)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(
                {(lab[x], len(o2[x]) if mode == "itin" else o2[x]) for x in rows2 if f[x] in U}
            )
        else:
            atoms, corner, _, _ = structure(rows, f, lab)
            sel = phases(rows, f, lab, atoms, corner)
            if not sel:
                fb += 1
                sel = [k for k in atoms if k[0] != k[1]][:1]
            U = {rows[i] for k in sel for i in range(atoms[k][0], atoms[k][1])}
            rows2, f2, o2 = induce(rows, f, obs, U)
            prods += len(sel)
        rows, f, obs = rows2, f2, o2
        R += 1
    return dict(R=R, D=D, prods=prods, fb=fb)
