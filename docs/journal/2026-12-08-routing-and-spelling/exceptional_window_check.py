"""18:01Z: exceptional windows of band-neutral recompression (rounds with small corner-adjacent mass fraction mu_t),
and the switching rule: a pair round admits delta = +1 atoms only when mu_t < mu*."""

import os, random, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import recompression_check as rc
from rauzy_lane_packet_check import geometry


def run(col, rng, mustar, tries=16, trace=None):
    lf = rc.lf_of(col)
    rows = list(range(len(col)))
    f = {x: lf[x] for x in rows}
    D = []
    R = cells = power = sw = 0
    while len(rows) > 1:
        lab, d = rc.bands_of(rows, f)
        D.append(d)
        finv = {y: x for x, y in f.items()}
        m = len(rows)
        block = {y for y in rows if lab[finv[y]] == lab[y]}
        if block:
            U = block
            power += len({lab[y] for y in block})
            if trace is not None:
                trace.append(f"B:d{d},m{m},rm{len(U) / m:.2f}")
        else:
            At = rc.atoms(rows, f, lab)
            mu = sum(len(v[0]) for v in At.values() if v[1] <= 0) / m
            allow = mu < mustar
            sw += allow
            best = None
            for _ in range(tries):
                P = {a for a in range(d) if rng.random() < 0.5}
                sel = [k for k in At if k[0] in P and k[1] not in P and (allow or At[k][1] <= 0)]
                mass = sum(len(At[k][0]) for k in sel)
                if best is None or mass > best[0]:
                    best = (mass, sel)
            U = set().union(*[At[k][0] for k in best[1]])
            cells += len(best[1])
            if trace is not None:
                trace.append(f"P:d{d},m{m},rm{len(U) / m:.2f},mu{mu:.2f}")
        rows, f = rc.induce(rows, f, U)
        R += 1
    return R, sum(D), max(D), cells, power, sw


if __name__ == "__main__":
    C = rc.corpus()
    for name in ("periodic+noise 1500", "Thue-Morse 1024"):
        tr = []
        run(C[name], random.Random(9), 0.0, trace=tr)
        print(name + ":", "  ".join(tr))
    print(
        f"{'case':20s} {'r':>5s} | "
        + " | ".join(f"mu*={m}: rounds sum d/r max d/r rules switched" for m in (0.0, 0.1, 0.25))
    )
    for name, col in C.items():
        r = len(geometry(col))
        parts = []
        for m in (0.0, 0.1, 0.25):
            R, Sd, Md, c, p, sw = run(col, random.Random(9), m)
            parts.append(f"{R:14d} {Sd / r:7.2f} {Md / r:7.2f} {c + p:5d} {sw:8d}")
        print(f"{name:20s} {r:5d} | " + " | ".join(parts))
