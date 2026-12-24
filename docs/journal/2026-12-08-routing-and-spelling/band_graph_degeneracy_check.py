"""19:43Z: the undirected band graph (distinct A,B joined when an atom A->B or B->A exists) is 3-degenerate at every
state of uniform-policy runs; greedy peeling gives a proper 4-colouring; and the identity F = 2 K_X - [0 live] - [n-1 live]."""

import sys, os, random, io, contextlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
with contextlib.redirect_stdout(io.StringIO()):
    import observable_recompression_check as oc
    import recompression_check as rc
    from staircase_obstruction_check import obstruction
from observable_recompression_check import init, bands, induce, structure
import uniform_removal_check as ur


def degeneracy(adj):
    adj = {v: set(s) for v, s in adj.items()}
    order = []
    mx = 0
    while adj:
        v = min(adj, key=lambda u: len(adj[u]))
        mx = max(mx, len(adj[v]))
        order.append(v)
        for u in adj[v]:
            adj[u].discard(v)
        del adj[v]
    return mx, order


cases = {f"tiers k={k}": oc.tier_double(k) for k in (8, 16)}
cases["obstruction k=14"] = oc.perm_input(obstruction(14))
C = rc.corpus()
for nm in ("random binary 800", "Thue-Morse 1024", "journal text 2500", "periodic+noise 1500"):
    cases[nm] = oc.bwt_input(C[nm])
states = ok = col_ok = fid = 0
worst = 0
for nm, (p, lab0) in cases.items():
    for seed in range(3):
        rng = random.Random(seed)
        rows, f, obs = init(p, lab0, "itin")
        n = len(p)
        while len(rows) > 1:
            lab, d = bands(rows, f, obs)
            finv = {y: x for x, y in f.items()}
            adj = {b: set() for b in range(d)}
            for y in rows:
                a, b = lab[finv[y]], lab[y]
                if a != b:
                    adj[a].add(b)
                    adj[b].add(a)
            mx, order = degeneracy(adj)
            states += 1
            ok += mx <= 3
            worst = max(worst, mx)
            colour = {}
            for v in reversed(order):
                used = {colour[u] for u in adj[v] if u in colour}
                colour[v] = min(c for c in range(4) if c not in used)
            col_ok += all(colour[a] != colour[b] for a in adj for b in adj[a])
            X = set(rows)
            F = sum(1 for j in range(1, n) if (j - 1 in X) != (j in X))
            K = sum(1 for j in range(n) if j in X and (j == 0 or j - 1 not in X))
            fid += F == 2 * K - (0 in X) - ((n - 1) in X)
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
    f"{states} states: band graph 3-degenerate in {ok} (max min-degree met while peeling {worst}); peeling 4-colouring proper in {col_ok}; F = 2K - [0] - [n-1] in {fid}"
)
