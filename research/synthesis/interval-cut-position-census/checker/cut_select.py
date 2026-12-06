"""Frozen rule evaluation for the interval-cut census (README sections 4-6).

python3 cut_select.py train.tsv                 -> training table, Pareto frontier, chosen rule
python3 cut_select.py heldout.tsv RULE          -> held-out verdict for the committed RULE
RULE is printed by the training run, e.g. fixed:G:4:16, score:GF:2, nest:2:9.
"""
import collections
import sys

KAPPAS = [0.25, 0.5, 1, 2, 4, 8]


def load(path):
    rows = collections.defaultdict(dict)  # block -> key -> row
    v0 = {}
    with open(path) as f:
        head = f.readline().rstrip('\n').split('\t')
        for line in f:
            r = dict(zip(head, line.rstrip('\n').split('\t')))
            for k in ('block', 'a', 'b', 'l', 'h', 'n', 'V0', 'valid', 'V', 'S1', 'S2', 'groups',
                      'literal_groups', 'pool_bytes', 'residual_runs', 'T_E', 'R_E'):
                r[k] = int(r[k])
            b = r['block']
            v0[b] = (r['V0'], r['n'])
            rows[b][(r['kind'], r['grid'], r['a'], r['b'])] = r
    return rows, v0


def outcome(r):
    """(displaced, strip visits, applied) for one candidate row; invalid cut -> Open unchanged."""
    if not r['valid']:
        return 0, 0, False
    return r['V0'] - r['V'], r['S1'] + r['S2'], True


def rules():
    for g in ('G', 'GF'):
        for a in range(16):
            for b in range(a + 1, 17):
                if (a, b) != (0, 16):
                    yield f'fixed:{g}:{a}:{b}'
        for k in KAPPAS:
            yield f'score:{g}:{k}'
    for a in range(1, 15):
        for b in range(a + 1, 16):
            yield f'nest:{a}:{b}'


def choose(rule, block):
    p = rule.split(':')
    if p[0] == 'fixed':
        return block[('single', p[1], int(p[2]), int(p[3]))]
    if p[0] == 'nest':
        return block[('nest', 'G', int(p[1]), int(p[2]))]
    g, k = p[1], float(p[2])
    cands = [r for key, r in block.items() if key[0] == 'single' and key[1] == g and r['valid']]
    return max(cands, key=lambda r: (r['T_E'] - k * r['R_E'], -r['a'], -r['b']))


def evaluate(rule, rows, v0):
    D = S = applied = 0
    per = {}
    for b, block in rows.items():
        r = choose(rule, block)
        d, s, ok = outcome(r)
        D += d
        S += s
        applied += ok
        per[b] = (d, s, r)
    return D, S, applied, per


def oracle(rows):
    D = S = 0
    for block in rows.values():
        best = (0, 0)
        for r in block.values():
            d, s, ok = outcome(r)
            if ok and s <= d and d > best[0]:
                best = (d, s)
        D += best[0]
        S += best[1]
    return D, S


def main():
    rows, v0 = load(sys.argv[1])
    V0 = sum(v for v, _ in v0.values())
    N = sum(n for _, n in v0.values())
    print(f'blocks {len(rows)}  bytes {N}  Open V0 {V0}')
    results = []
    for rule in rules():
        D, S, applied, _ = evaluate(rule, rows, v0)
        results.append((rule, D, S, applied))
    if len(sys.argv) == 2:
        admissible = [r for r in results if r[2] <= r[1]]
        admissible.sort(key=lambda r: (-r[1], r[2]))
        print('\n# Training Pareto frontier over all rules (max displaced for given strip visits)')
        print('rule\tdisplaced\tstrip_visits\tdisplaced/V0\tS/displaced\tblocks_applied')
        front = sorted(results, key=lambda r: (r[2], -r[1]))
        best = -1
        for rule, D, S, ap in front:
            if D > best:
                best = D
                print(f'{rule}\t{D}\t{S}\t{D / V0:.3f}\t{(S / D) if D else float("nan"):.3f}\t{ap}')
        print('\n# Reference rows')
        for name in ('fixed:G:8:16', 'fixed:G:0:8'):
            for rule, D, S, ap in results:
                if rule == name:
                    print(f'{rule}\t{D}\t{S}\t{D / V0:.3f}\t{(S / D) if D else float("nan"):.3f}\t{ap}')
        print('\n# Best five admissible (sum S <= sum displaced)')
        for rule, D, S, ap in admissible[:5]:
            print(f'{rule}\t{D}\t{S}\t{D / V0:.3f}\t{S / D:.3f}\t{ap}')
        od, os_ = oracle(rows)
        print(f'\n# Per-block oracle envelope (non-deployable): displaced {od} ({od / V0:.3f} of V0), strip visits {os_}')
        if admissible:
            print(f'\nCHOSEN {admissible[0][0]}')
        else:
            print('\nCHOSEN none (no admissible rule)')
        return
    rule = sys.argv[2]
    D, S, applied, per = evaluate(rule, rows, v0)
    hit = sum(1 for b, (d, s, r) in per.items() if d >= 0.10 * v0[b][0])
    print(f'rule {rule}: displaced {D} ({D / V0:.4f} of V0), strip visits {S} (S/displaced {S / D if D else float("nan"):.3f}), '
          f'blocks applied {applied}, blocks with displaced >= 10% of their V0: {hit}/{len(rows)}')
    od, os_ = oracle(rows)
    print(f'per-block oracle envelope (non-deployable): displaced {od} ({od / V0:.4f}), strip visits {os_}')
    if D >= 0.20 * V0 and S <= D and hit >= 0.9 * len(rows):
        print('VERDICT EARNS EMITTER TEST')
    elif D >= 0.10 * V0 and S <= D:
        print('VERDICT MARGINAL')
    else:
        print('VERDICT STOP')


if __name__ == '__main__':
    main()
