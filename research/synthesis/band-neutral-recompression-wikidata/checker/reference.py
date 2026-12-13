"""Independent Python reference for neutral.cpp: the round loop of the committed
observable_recompression_check.py (its init, bands, induce and structure, imported unmodified),
with the bipartition chosen by conditional expectations exactly as neutral.cpp does. Writes each
small case as a perm file and compares neutral.cpp's JSON (R, D, prods, fallback, mu) with this
reference on every case.

python3 reference.py JOURNAL_DIR NEUTRAL_BINARY WORK_DIR
"""
import contextlib, io, json, os, struct, subprocess, sys

J, BIN, WORK = sys.argv[1], sys.argv[2], sys.argv[3]
sys.path.insert(0, J)
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as orc
    import recompression_check as rc
    from binary_family_check import Lk


def ce(atoms, d, restrict):
    keys = [k for k, (lo, hi, c) in atoms.items() if not restrict or c >= 1]
    out = {v: [] for v in range(d)}; inn = {v: [] for v in range(d)}
    for k in keys: out[k[0]].append(k); inn[k[1]].append(k)
    side = [0] * d
    for v in range(d):
        gP = sum((2 if side[k[1]] == 2 else 1 if side[k[1]] == 0 else 0) * (atoms[k][1] - atoms[k][0]) for k in out[v])
        gQ = sum((2 if side[k[0]] == 1 else 1 if side[k[0]] == 0 else 0) * (atoms[k][1] - atoms[k][0]) for k in inn[v])
        side[v] = 1 if gP >= gQ else 2
    return [k for k in keys if side[k[0]] == 1 and side[k[1]] == 2]


def run(perm, labels, mode, policy):
    rows, f, obs = orc.init(perm, labels, mode); D = []; R = 0; prods = 0; mu = []; fb = 0
    while len(rows) > 1:
        lab, d = orc.bands(rows, f, obs); D.append(d); finv = {y: x for x, y in f.items()}
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block; rows2, f2, o2 = orc.induce(rows, f, obs, U)
            prods += len({(lab[x], len(o2[x]) if mode == 'itin' else o2[x]) for x in rows2 if f[x] in U})
        else:
            atoms, corner, _, _ = orc.structure(rows, f, lab); m = len(rows)
            mu.append(sum(hi - lo for lo, hi, c in atoms.values() if c >= 1) / m)
            sel = ce(atoms, d, policy == 'c1')
            if sum(atoms[k][1] - atoms[k][0] for k in sel) == 0:
                fb += 1; sel = ce(atoms, d, False)
            U = {rows[i] for k in sel for i in range(atoms[k][0], atoms[k][1])}
            rows2, f2, o2 = orc.induce(rows, f, obs, U); prods += len(sel)
        rows, f, obs = rows2, f2, o2; R += 1
    return dict(R=R, D=D, prods=prods, mu=mu, fb=fb)


cases = {}
for M in (6, 8, 16, 32): cases[f"two-storey M={M}"] = orc.perm_input(orc.two_storey(M))
for k in (4, 8): cases[f"tiers k={k}"] = orc.tier_double(k)
for k in (10, 25): cases[f"L_{k}"] = orc.bwt_input(Lk(k))
cases["rotation k=21"] = orc.bwt_input(orc.rotation(21))
for name, col in rc.corpus().items():
    if not name.startswith("L_"): cases[name] = orc.bwt_input(col)
os.makedirs(WORK, exist_ok=True)
fails = 0; total = 0
for mode in ("itin", "height"):
    for policy in ("c1", "full"):
        for name, (perm, lab) in cases.items():
            path = os.path.join(WORK, name.replace(" ", "_").replace("=", "") + ".perm")
            with open(path, "wb") as fh:
                fh.write(struct.pack("<I", len(perm))); fh.write(struct.pack(f"<{len(perm)}I", *perm)); fh.write(struct.pack(f"<{len(lab)}I", *lab))
            got = json.loads(subprocess.run([BIN, mode, policy, "100000", "perm:" + path], check=True, capture_output=True, text=True).stdout)
            ref = run(perm, lab, mode, policy)
            ok = (got["R"] == ref["R"] and got["D"] == ref["D"] and got["prods"] == ref["prods"] and got["fallback"] == ref["fb"]
                  and len(got["mu"]) == len(ref["mu"]) and all(abs(a - b) < 1e-5 for a, b in zip(got["mu"], ref["mu"]))
                  and got["r2m1"] == orc.floor_r2(perm, lab))
            total += 1; fails += not ok
            r = max(lab) + 1
            print(f"{mode:6s} {policy:4s} {name:22s} n={len(perm):5d} r={r:5d} R={ref['R']:4d} max d/r={max(ref['D'])/r:5.2f} "
                  f"sum d/r={sum(ref['D'])/r:7.2f} prods={ref['prods']:5d} r2-1={got['r2m1']:5d} fb={ref['fb']:3d} {'ok' if ok else 'MISMATCH'}", flush=True)
print(f"reference agreement: {total - fails} of {total} (mode, policy, case) runs identical")
sys.exit(1 if fails else 0)
