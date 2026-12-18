"""Post-hoc exploratory arm (not in the frozen protocol): the 18:01Z switching rule on observable-attached bands.
A pair round uses the c1 policy unless mu_t < mu*, when it admits every P->Q atom ('full') for that round.
Also C(mu*) = number of pair rounds with mu_t < mu* in the unswitched c1 run (condition D(mu*, C)).
Loop mirrors observable_recompression_check.run (imported unmodified) apart from the policy choice.
  python3 -I checker/switch.py > data/switch.tsv"""
import contextlib, io, math, os, random, statistics, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(HERE, "../../../../docs/journal/2026-12-08-routing-and-spelling")))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    from binary_family_check import Lk

def run(perm, lab, mode, mustar, rng, tries=16):
    rows, f, obs = oc.init(perm, lab, mode); D = []; R = prods = sw = low = 0
    while len(rows) > 1:
        l, d = oc.bands(rows, f, obs); D.append(d); finv = {y: x for x, y in f.items()}
        block = {y for y in rows if l[finv[y]] == l[y]}
        if block:
            U = block; rows2, f2, o2 = oc.induce(rows, f, obs, U)
            prods += len({(l[x], len(o2[x]) if mode == 'itin' else o2[x]) for x in rows2 if f[x] in U})
        else:
            atoms, corner, _, _ = oc.structure(rows, f, l); m = len(rows)
            mu = sum(hi-lo for lo, hi, c in atoms.values() if c >= 1)/m
            pol = 'c1'
            if mu < mustar: pol = 'full'; sw += 1
            if mu < 0.1: low += 1
            best = None
            for _ in range(tries):
                P = {a for a in range(d) if rng.random() < 0.5}; sel = oc.choose(rows, f, l, d, atoms, corner, P, pol)
                mass = sum(atoms[q][1]-atoms[q][0] for q in sel)
                if best is None or mass > best[0]: best = (mass, sel)
            if best[0] == 0:
                for _ in range(tries):
                    P = {a for a in range(d) if rng.random() < 0.5}; sel = oc.choose(rows, f, l, d, atoms, corner, P, 'full')
                    mass = sum(atoms[q][1]-atoms[q][0] for q in sel)
                    if mass > best[0]: best = (mass, sel)
            U = {rows[i] for q in best[1] for i in range(atoms[q][0], atoms[q][1])}
            rows2, f2, o2 = oc.induce(rows, f, obs, U); prods += len(best[1])
        rows, f, obs = rows2, f2, o2; R += 1
    return dict(R=R, maxd=max(D)/D[0], sumd=sum(D)/D[0], prods=prods, sw=sw, low=low)

if __name__ == "__main__":
    print("mode\tmu*\tk\tseed\tR\tswitched\tpair rounds mu<0.1\tmaxd/d0\tsumd/d0\tprods")
    for mode in ("itin", "height"):
        for mustar in (0.0, 0.1, 0.25):
            for k in (16, 32, 64, 128, 200):
                perm, lab = oc.bwt_input(Lk(k))
                for seed in range(8):
                    o = run(perm, lab, mode, mustar, random.Random(seed))
                    print(f"{mode}\t{mustar}\t{k}\t{seed}\t{o['R']}\t{o['sw']}\t{o['low']}\t{o['maxd']:.3f}\t{o['sumd']:.2f}\t{o['prods']}", flush=True)
