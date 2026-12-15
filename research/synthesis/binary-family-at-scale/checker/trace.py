"""Per-round trace of one observable-attached run: live rows m, bands d, pair/block, mu_t, rows removed.
  python3 -I checker/trace.py K MODE POLICY SEED"""
import contextlib, io, os, random, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "../../../../docs/journal/2026-12-08-routing-and-spelling")))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    from binary_family_check import Lk
k, mode, pol, seed = int(sys.argv[1]), sys.argv[2], sys.argv[3], int(sys.argv[4])
perm, lab = oc.bwt_input(Lk(k)); rows, f, obs = oc.init(perm, lab, mode); rng = random.Random(seed); t = 0
print("round\tlive rows\tbands d\tkind\tmu_t\tremoved")
while len(rows) > 1:  # mirrors oc.run's loop exactly (same rng consumption), adding the trace
    l, d = oc.bands(rows, f, obs); finv = {y: x for x, y in f.items()}
    block = {y for y in rows if l[finv[y]] == l[y]}
    if block: U = block; kind = "block"; mu = ""
    else:
        atoms, corner, _, _ = oc.structure(rows, f, l); m = len(rows); kind = "pair"
        mu = f"{sum(hi-lo for lo,hi,c in atoms.values() if c>=1)/m:.3f}"; best = None
        for _ in range(16):
            P = {a for a in range(d) if rng.random() < 0.5}; sel = oc.choose(rows, f, l, d, atoms, corner, P, pol)
            mass = sum(atoms[q][1]-atoms[q][0] for q in sel)
            if best is None or mass > best[0]: best = (mass, sel)
        assert best[0] > 0
        U = {rows[i] for q in best[1] for i in range(atoms[q][0], atoms[q][1])}
    print(f"{t}\t{len(rows)}\t{d}\t{kind}\t{mu}\t{len(U)}")
    rows, f, obs = oc.induce(rows, f, obs, U); t += 1
