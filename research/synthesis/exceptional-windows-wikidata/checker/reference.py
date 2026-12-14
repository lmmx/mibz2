"""Python reference for the T20 checker (README §4): neutral and switched itinerary recompression with
deterministic hash bipartitions, built from observable_recompression_check.py's own bands, structure, choose and
induce at 04e37daf33. Writes the corpus columns and the reference results for checker/windows.cpp to match.

usage: python3 reference.py JOURNAL_DIR OUT_COLUMNS OUT_EXPECTED"""
import contextlib, io, sys

M64 = (1 << 64) - 1
def mix(z):
    z = (z + 0x9E3779B97F4A7C15) & M64
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & M64
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & M64
    return z ^ (z >> 31)
def part_bit(seed, block, rnd, tr, band):
    h = mix(seed); h = mix(h ^ block); h = mix(h ^ rnd); h = mix(h ^ tr)
    return mix(h ^ band) & 1

TRIES = 16
def run(orc, perm, labels, mustar, seed, block, cap=10000):
    rows, f, obs = orc.init(perm, labels, 'itin'); D = []; R = 0; prods = 0; mu = []; fb = 0; sw = 0; kinds = []
    while len(rows) > 1 and R < cap:
        lab, d = orc.bands(rows, f, obs); D.append(d); finv = {y: x for x, y in f.items()}
        block_rows = {y for y in rows if lab[finv[y]] == lab[y]}
        if block_rows:
            U = block_rows; rows2, f2, o2 = orc.induce(rows, f, obs, U)
            prods += len({(lab[x], len(o2[x])) for x in rows2 if f[x] in U}); kinds.append('B')
        else:
            atoms, corner, _, _ = orc.structure(rows, f, lab); m = len(rows)
            u = sum(hi - lo for lo, hi, c in atoms.values() if c >= 1) / m; mu.append(u)
            switched = mustar > 0 and u < mustar; sw += switched
            pol = 'full' if switched else 'c1'
            best = None
            for t in range(TRIES):
                P = {a for a in range(d) if part_bit(seed, block, R, t, a)}
                sel = orc.choose(rows, f, lab, d, atoms, corner, P, pol)
                mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                if best is None or mass > best[0]: best = (mass, sel)
            if best[0] == 0:
                fb += 1
                for t in range(TRIES, 2 * TRIES):
                    P = {a for a in range(d) if part_bit(seed, block, R, t, a)}
                    sel = orc.choose(rows, f, lab, d, atoms, corner, P, 'full')
                    mass = sum(atoms[k][1] - atoms[k][0] for k in sel)
                    if mass > best[0]: best = (mass, sel)
            U = {rows[i] for k in best[1] for i in range(atoms[k][0], atoms[k][1])}
            rows2, f2, o2 = orc.induce(rows, f, obs, U); prods += len(best[1]); kinds.append('S' if switched else 'P')
        rows, f, obs = rows2, f2, o2; R += 1
    return dict(R=R, D=D, prods=prods, mu=mu, fb=fb, sw=sw, kinds="".join(kinds))

def fmt(name, seed, mustar, o):
    return (f"{name}\t{seed}\t{mustar}\t{o['R']}\t{o['prods']}\t{o['fb']}\t{o['sw']}\t{o['kinds']}\t"
            + " ".join(map(str, o['D'])) + "\t" + " ".join(f"{x:.12f}" for x in o['mu']))

MUSTARS = (0.0, 0.05, 0.1, 0.25)
if __name__ == "__main__":
    jdir, out_cols, out_exp = sys.argv[1:4]
    sys.path.insert(0, jdir)
    with contextlib.redirect_stdout(io.StringIO()):
        import observable_recompression_check as orc
        import recompression_check as rc
        from binary_family_check import Lk
    cases = dict(rc.corpus()); cases["L_25 (binary) Lk"] = Lk(25); cases["rotation k=21"] = orc.rotation(21)
    with open(out_cols, "w") as fc, open(out_exp, "w") as fe:
        for b, (name, col) in enumerate(cases.items()):
            syms = sorted(set(col)); code = {s: i for i, s in enumerate(syms)}
            fc.write(name + "\t" + " ".join(str(code[s]) for s in col) + "\n")
            perm, lab = orc.bwt_input(tuple(col))
            for seed in (1, 2, 3):
                for ms in MUSTARS:
                    fe.write(fmt(name, seed, ms, run(orc, perm, lab, ms, seed, b)) + "\n")
            print(name, len(col), flush=True)
