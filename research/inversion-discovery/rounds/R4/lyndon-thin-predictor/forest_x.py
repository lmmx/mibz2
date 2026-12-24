"""R4 lyndon-thin-predictor, step 7b (ANALYSIS ONLY): forest-variant UB as a function of X, the cost per
co-travelling gated thin run beyond its 0.282 ns merge (X = landing-run lookup + forest-DP read).
Reads the per-w sums printed by forest.py (forest_fit8_held8.txt; costs there are at X = 5.7) and re-prices:
cost_w(X) = 0.282 N_w + X K_w with K_w = (cost_w(5.7) - 0.282 N_w) / 5.7.  Widths chosen on the fit blocks.
usage: python3 forest_x.py forest_fit8_held8.txt
"""
import sys
import re

M_X1 = 26_567_581
GATE = 0.175
MERGE = 0.282


def parse(path):
    sets = []
    for line in open(path):
        mm = re.match(r'blocks \[(.*)\]: m (\d+), bands (\d+), thin runs (\d+)', line)
        if mm:
            cur = dict(ids=mm.group(1), m=int(mm.group(2)), bands=int(mm.group(3)), thin=int(mm.group(4)), w={})
            sets.append(cur)
            continue
        f = line.split('\t')
        if sets and f[0].isdigit():
            n, no, v, c = int(f[1]), int(f[2]), float(f[3]), float(f[4])
            sets[-1]['w'][int(f[0])] = (n, v, (c - MERGE * n) / 5.7, no)
    return sets


OPT = 0


def ub(s, X, W):
    # OPT = 1: oracle groups' own merge + lookup + DP read are free (their walk is inside contrib) - most favourable
    v = sum(s['w'][w][1] - MERGE * s['w'][w][0] - X * s['w'][w][2] + OPT * (MERGE + X) * s['w'][w][3] for w in W)
    return v - MERGE * s['bands'] - GATE * s['thin']


def main(path):
    F, H = parse(path)
    print('X ns\tchosen widths (fit)\tUB fit\tUB held\tUB pooled (ms x233, bar 8.05)')
    best = None
    for X in (5.7, 5.12, 4.18, 4.0, 3.75, 3.5, 3.42, 3.25, 3.0, 2.85, 2.66):
        W = [w for w in range(2, 17) if F['w'][w][1] + OPT * (MERGE + X) * F['w'][w][3] >
             MERGE * F['w'][w][0] + X * F['w'][w][2]]
        uf = ub(F, X, W) * M_X1 / F['m'] / 1e6
        uh = ub(H, X, W) * M_X1 / H['m'] / 1e6
        up = (ub(F, X, W) + ub(H, X, W)) * M_X1 / (F['m'] + H['m']) / 1e6
        print(f'{X}\t{W[0] if W else "-"}..{W[-1] if W else "-"}\t{uf:.2f}\t{uh:.2f}\t{up:.2f}')
    lo, hi = 0.5, 6.0
    for _ in range(60):
        X = (lo + hi) / 2
        W = [w for w in range(2, 17) if F['w'][w][1] + OPT * (MERGE + X) * F['w'][w][3] >
             MERGE * F['w'][w][0] + X * F['w'][w][2]]
        up = (ub(F, X, W) + ub(H, X, W)) * M_X1 / (F['m'] + H['m']) / 1e6
        lo, hi = (X, hi) if up > 8.05 else (lo, X)
    print(f'break-even X (pooled UB = 8.05): {lo:.2f} ns per co-travelling gated thin run')


if __name__ == '__main__':
    for OPT in (0, 1):
        print(['charged as in forest.py (every gated group pays merge + X)',
               'most favourable: oracle groups pay no selection cost'][OPT])
        main(sys.argv[1])
