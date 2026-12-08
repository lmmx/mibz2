"""Summarise induction-*.tsv and apply the frozen rules of README section 7 (held-out decides).

python3 -I summarise.py induction-heldout.tsv induction-train.tsv > summary.txt
"""
import csv
import sys
from collections import defaultdict

INT = ['n', 'V0', 'valid', 'bad', 'base', 'groups', 'literal', 'S', 'V', 'word_runs', 'distinct',
       'distinct_tok', 'route', 'pieces', 'rB', 'sigmaB', 'W', 'subpieces', 'rows', 'passes',
       'lines8', 'jumps8', 'instr', 'bytes', 'wide_bytes', 'g_instr', 'g_bytes', 'g_wide_bytes']

# Held-out guards (README section 2), from clock-fibre-wavefront/data/summary.txt.
GUARDS = {
    ('direct', 1): {'V0': 13525480, 'V': 3782581, 'S': 8870593, 'groups': 1546491, 'W': 6707182,
                    'subpieces': 8244961, 'jumps8': 1508470},
    ('direct', 2): {'V': 1769220, 'S': 16572046, 'W': 14391094, 'jumps8': 4007412},
}
JUMP, BYTE = 1.0, 0.02     # paper prices in dependent-visit units (section 7)


def load(path):
    rows = list(csv.DictReader(open(path), delimiter='\t'))
    for r in rows:
        for k in INT:
            r[k] = int(r[k])
        r['level'] = int(r['level'])
    return rows


def agg(rows):
    t = defaultdict(lambda: defaultdict(int))
    for r in rows:
        key = (r['arm'], r['level'])
        for k in INT:
            t[key][k] += r[k]
        t[key]['blocks'] += 1
    return t


def f(x):
    return f'{x:,}'


def summarise(path):
    rows = load(path)
    split = rows[0]['split']
    t = agg(rows)
    out = [f'== {path} ({split})']
    bad = sum(r['bad'] for r in rows) + sum(1 for r in rows if r['valid'] != 1)
    out.append(f'identity failures or invalid rows: {bad}')
    n = t[('direct', 1)]['n']
    out.append(f'blocks {t[("direct", 1)]["blocks"]}, bytes n {f(n)}, Open V0 {f(t[("direct", 1)]["V0"])}')
    if split == 'heldout':
        for key, g in GUARDS.items():
            for k, v in g.items():
                got = t[key][k]
                out.append(f'guard {key[0]} B{key[1]} {k}: {f(got)} expected {f(v)} {"OK" if got == v else "MISMATCH"}')
    hdr = ('arm/base', '|B|', 'G', 'distinct', 'route', 'pieces', 'rows/pc', 'word runs', 'V', 'W',
           'instr', 'R', 'jumps8', 'passes')
    out.append('\t'.join(hdr))
    for key in [('direct', 1), ('direct', 2), ('direct', 3), ('nested', 2), ('nested', 3)]:
        a = t[key]
        out.append('\t'.join([
            f'{key[0]} B{key[1]}', f(a['base']), f(a['groups']), f(a['distinct']), f(a['route']),
            f(a['pieces']), f'{a["base"] / a["pieces"]:.2f}', f(a['word_runs']), f(a['V']), f(a['W']),
            f(a['instr']), f'{a["bytes"] / a["instr"]:.2f}', f(a['jumps8']), f(a['passes'])]))
    out.append('per level detail:')
    for key in [('direct', 1), ('direct', 2), ('direct', 3), ('nested', 2), ('nested', 3)]:
        a = t[key]
        ng_i, ng_b = a['instr'] - a['g_instr'], a['bytes'] - a['g_bytes']
        out.append(
            f'  {key[0]} B{key[1]}: route/|B| {a["route"] / a["base"]:.3f}, route/G {a["route"] / a["groups"]:.3f}, '
            f'route/distinct {a["route"] / a["distinct"]:.3f}, pieces/word runs {a["pieces"] / a["word_runs"]:.4f}, '
            f'pieces vs bound r_B+G-sigma_B {f(a["pieces"])} / {f(a["rB"] + a["groups"] - a["sigmaB"])}, '
            f'distinct in own alphabet {f(a["distinct_tok"])}, S {f(a["S"])}, sub-pieces {f(a["subpieces"])}, '
            f'exterior rows {f(a["rows"])}, lines8 {f(a["lines8"])}')
        out.append(
            f'    tape: instr {f(a["instr"])}, bytes {f(a["bytes"])}, R {a["bytes"] / a["instr"]:.2f}, '
            f'bytes in width>=8 {a["wide_bytes"] / a["bytes"]:.3f}; GUID R '
            f'{a["g_bytes"] / max(1, a["g_instr"]):.2f} ({f(a["g_instr"])} instr, {a["g_bytes"] / a["bytes"]:.3f} of bytes, '
            f'width>=8 {a["g_wide_bytes"] / max(1, a["g_bytes"]):.3f}); non-GUID R {ng_b / max(1, ng_i):.2f} '
            f'({f(ng_i)} instr, width>=8 {(a["wide_bytes"] - a["g_wide_bytes"]) / max(1, ng_b):.3f})')
        per = a['blocks']
        out.append(f'    per block: |B| {a["base"] / per:,.0f}, route {a["route"] / per:,.0f}, '
                   f'pieces {a["pieces"] / per:,.0f}, V {a["V"] / per:,.0f}, instr {a["instr"] / per:,.0f}, '
                   f'jumps8 {a["jumps8"] / per:,.0f}')
    # Section 7 rules.
    d1, d2, d3, n2, n3 = (t[k] for k in [('direct', 1), ('direct', 2), ('direct', 3), ('nested', 2), ('nested', 3)])
    w12 = (d2['base'] / d2['pieces']) / (d1['base'] / d1['pieces'])
    w23 = (d3['base'] / d3['pieces']) / (d2['base'] / d2['pieces'])

    def q1(x):
        return 'WIDENS' if x >= 1.5 else ('NARROWS' if x <= 1.0 else 'FLAT')
    out.append(f'Q1 widening: rows/piece B2/B1 = {w12:.3f} -> {q1(w12)}; B3/B2 = {w23:.3f} -> {q1(w23)}')
    for j, (prev, cur, nest) in [(2, (d1, d2, n2)), (3, (d2, d3, n3))]:
        dv = prev['V'] - cur['V']
        c_opt = JUMP * nest['jumps8']
        c_mat = c_opt + BYTE * n
        verdict = 'PAYS' if dv > c_mat else ('OBSTRUCTION' if dv <= c_opt else 'PAYS ONLY DEFERRED')
        out.append(f'Q2 level {j}: dV = {f(dv)}, C_opt = jumps8 {f(int(c_opt))}, C_mat = {f(int(c_mat))} '
                   f'(dV/C_opt {dv / max(1, c_opt):.3f}, dV/C_mat {dv / c_mat:.3f}) -> {verdict}')
        out.append(f'   unpriced: nested sub-pieces (appends) {f(nest["subpieces"])}, passes {f(nest["passes"])}, '
                   f'nested W {f(nest["W"])}')
    for j, (route, direct) in [(2, ([d1, n2], d2)), (3, ([d1, n2, n3], d3))]:
        ni, nj = sum(x['instr'] for x in route), sum(x['jumps8'] for x in route)
        nw = sum(x['W'] for x in route)
        di, dj = direct['instr'], direct['jumps8']
        verdict = ('NESTING SIMPLIFIES' if ni <= di and nj <= dj else
                   'DIRECT CHEAPER' if ni > di and nj > dj else 'SPLIT')
        out.append(f'Q3 to B{j}: nested instr {f(ni)} vs direct {f(di)} ({ni / di:.3f}); nested jumps8 {f(nj)} vs '
                   f'direct {f(dj)} ({nj / dj:.3f}); nested W {f(nw)} vs direct {f(direct["W"])} -> {verdict}')
    # Per-block ranges of the Q2 ratios.
    byb = defaultdict(dict)
    for r in rows:
        byb[r['block']][(r['arm'], r['level'])] = r
    for j, pk, ck in [(2, ('direct', 1), ('direct', 2)), (3, ('direct', 2), ('direct', 3))]:
        ratios = []
        for b, m in byb.items():
            dv = m[pk]['V'] - m[ck]['V']
            c = m[('nested', j)]['jumps8'] + BYTE * m[pk]['n']
            ratios.append(dv / c)
        out.append(f'   level {j} per-block dV/C_mat range {min(ratios):.3f}..{max(ratios):.3f}, '
                   f'blocks paying {sum(x > 1 for x in ratios)} of {len(ratios)}')
    return out


if __name__ == '__main__':
    for p in sys.argv[1:]:
        print('\n'.join(summarise(p)))
