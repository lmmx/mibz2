#!/usr/bin/env python3
"""oracle-price-list pricer (R1). Build-free; reads out/<census>.jsonl (census.py) and prices, per oracle
representation, (1) its value V as a FREE oracle = replaced stage ms - the consumer's charged ms, and
(2) A_max = V - 3% bar = the largest acquisition cost that still clears the bar (and A_10 for 10 GB/s).

Usage: python3 price.py [out/all233.jsonl | out/census.jsonl]   -> out/price_<name>.json + .md

Prices (x1 ms = count x ns / 1e6; 10T prices, i9-prices.json atlas_primitives ns_10t, map/prices.md s4):
  gather by source class (independent, MLP): rand_hop_mlp_open_l1 0.67 / _l2 1.33 / _l3 4.45 (i9p:4954-4968)
  copy by length class: <=16 word_copy_le16 0.52; 17-32 word_copy_le32_avx2 0.72 + branch_miss 3.65;
    33-64 word_copy_le64_avx2 1.02 + branch_miss 3.65; >64 measured long visit 9.4305 (release-prices.json
    long_visit, 10T clock-scaled = spell_settle long weight / long_spells) + 0.017 ns per byte beyond 99.8 B
    (word_copy_chunk32_byte) + (l3 - l2 gather) when the source is beyond L2;
  oracle record read 8 B/phrase at seq_read_l1l2_byte 0.006 ns/B; literal = one le16 store.
Stage prices (cost map 0.5.35, plan.py _base_stage_table): pf chase 1.43306 ns/row, spell_settle 60.427 ms
  = 0.24 out_bytes (settle 14.50) + 0.26653 long_spells (9.4305 ns/long visit) + 0.49347 m (1.12241 ns/visit);
  direct chase 1.60510, spelling 111.449 = 0.37090 out_bytes (first touch 41.34) + 0.14451 long + 0.48459 m
  (2.03280 ns/visit), rle1 3.628, crc 12.752. Hole budgets/caps: map/prices/holes.json, price_body.out.
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
X1 = dict(n=209_697_662, r=15_141_602, m=26_567_581, z=5_824_154, v=5_754_608, long_spells=1_707_792,
          bands=827_858)  # z, v: map/census-text/results/lz_corpus_totals.md (233 blocks)
NS = dict(g=[0.67, 1.33, 4.45], le16=0.52, le32=0.72, le64=1.02, long=9.4305, chunk=0.017, miss=3.65, seqb=0.006,
          rank512_1t=5.07, radix=2.9, l3dep=21.27)
ROUTE = {
    'pf': dict(chase=1.4330623, spell_m=0.4934732 * 60.427 / 26.567581 * 1e6 / 1e6, spell_long=0.2665268 * 60.427 / 1.707792,
               settle=0.24 * 60.427 + 0.134 + 0.025, bar=8.052, RO_rep=188.90, RO_bud=180.85, RO_cap=119.16,
               LO_rep=98.66, LO_bud=90.61, LO_cap=28.92, wire=8.99, chase_ms=38.073, chase_floor=0.933,
               TB_bud=39.01, RT_bud=120.27, RT_cap=58.58, RL_bud=82.19, RB_bud=39.79),
    'di': dict(chase=1.6051038, spell_m=0.4845878 * 111.449 / 26.567581, spell_long=0.1445092 * 111.449 / 1.707792,
               settle=3.628 + 12.752 + 0.3709030 * 111.449, bar=10.580, RO_rep=271.57, RO_bud=260.99, RO_cap=90.72,
               LO_rep=170.47, LO_bud=159.89, LO_cap=None, wire=13.312, chase_ms=42.644, chase_floor=0.933,
               TB_bud=45.38, RT_bud=133.16, RT_cap=None, RL_bud=90.52, RB_bud=42.67),
}
ROUTE['pf']['spell_m'] = 0.4934732 * 60.427 / 26.567581  # ns per visit (ms/Mvisits)
RESUME = 2 * NS['g'][2] + 2 * NS['miss']  # stop flag scatter + lane end/restart + restart load + spell switch


def copy_ms(hist, long_excess, scale):
    """K_class: copies by (length class x source class), ms x1 after scaling"""
    g = NS['g']
    cp = [NS['le16'], NS['le32'] + NS['miss'], NS['le64'] + NS['miss'], NS['long']]
    tot = 0.0
    for lc in range(4):
        for dc in range(3):
            c = hist[lc][dc]
            if lc < 3:
                tot += c * (cp[lc] + g[dc])
            else:
                tot += c * (cp[3] + (g[2] - g[1] if dc == 2 else 0.0))
    tot += long_excess * NS['chunk']
    nph = sum(sum(h) for h in hist)
    tot += nph * 8 * NS['seqb']
    return tot * scale / 1e6


def add_hist(a, b):
    return [[a[i][j] + b[i][j] for j in range(3)] for i in range(4)]


def load(path):
    rows = [json.loads(l) for l in open(path)]
    return rows


def aggregate(rows):
    A = dict(n=0, r=0, m=0, z=0, v=0, phi=0, lz_lit=0, lex_lit=0, phi_lit=0, visits_long=0)
    A['lzF1'] = [[0] * 3 for _ in range(4)]; A['lzF1x'] = 0.0
    A['lzF1c'] = [[0] * 3 for _ in range(4)]; A['lzF1cx'] = 0.0
    A['lexF1'] = [[0] * 3 for _ in range(4)]; A['lexF1x'] = 0.0
    A['phiF1'] = [[0] * 3 for _ in range(4)]; A['phiF1x'] = 0.0
    for k in ('lex', 'phi'):
        for f in ('backward', 'forward', 'backward_bytes', 'forward_bytes'):
            A[f'{k}_{f}'] = 0
    A['F2'] = {p: {} for p in ('lz', 'lex', 'phi')}
    A['cyl'] = {}
    A['lz_len_ge'] = {}
    for o in rows:
        A['n'] += o['n']; A['r'] += o['r']; A['m'] += o['m']; A['visits_long'] += o['visits_long']
        A['z'] += o['lz']['z']; A['v'] += o['lex']['v']; A['phi'] += o['phi']['phrases']
        A['lz_lit'] += o['lz']['literals']; A['lex_lit'] += o['lex']['literals']; A['phi_lit'] += o['phi']['literal_heads']
        A['lzF1'] = add_hist(A['lzF1'], o['lz']['F1']['hist']); A['lzF1x'] += o['lz']['F1']['long_excess']
        A['lzF1c'] = add_hist(A['lzF1c'], o['lz']['F1_census_src']['hist']); A['lzF1cx'] += o['lz']['F1_census_src']['long_excess']
        A['lexF1'] = add_hist(A['lexF1'], o['lex']['F1_ignoring_direction']['hist']); A['lexF1x'] += o['lex']['F1_ignoring_direction']['long_excess']
        A['phiF1'] = add_hist(A['phiF1'], o['phi']['F1_ignoring_direction']['hist']); A['phiF1x'] += o['phi']['F1_ignoring_direction']['long_excess']
        for k in ('lex', 'phi'):
            for f in ('backward', 'forward', 'backward_bytes', 'forward_bytes'):
                A[f'{k}_{f}'] += o[k][f]
        for k, c in o['cyl'].items():
            A['cyl'][k] = A['cyl'].get(k, 0) + c
        for k, (c, b) in o['lz']['len_ge'].items():
            x = A['lz_len_ge'].setdefault(k, [0, 0]); x[0] += c; x[1] += b
        for p in ('lz', 'lex', 'phi'):
            for lam, s in o[p]['F2'].items():
                d = A['F2'][p].setdefault(lam, dict(z=0, groups=0, bytes=0, hist=[[0] * 3 for _ in range(4)], long_excess=0.0,
                                                     skip_short=0, skip_long=0, skip_bytes=0))
                if s.get('z', 0) == 0:
                    continue
                for f in ('z', 'groups', 'bytes', 'skip_short', 'skip_long', 'skip_bytes'):
                    d[f] += s[f]
                d['hist'] = add_hist(d['hist'], s['hist']); d['long_excess'] += s['long_excess']
    return A


def f1(hist, excess, lits, scale, rt):
    """pure parse decoder replacing Runs -> Output: copies + literals + settle (+ first touch on direct)"""
    R = ROUTE[rt]
    K = copy_ms(hist, excess, scale) + lits * NS['le16'] * scale / 1e6
    body = K + R['settle']
    V = R['RO_rep'] - body
    return dict(consumer_ms=round(body, 2), copies_ms=round(K, 2), V=round(V, 2), A_max=round(R['RO_bud'] - body, 2),
                A_10=round(R['RO_cap'] - body, 2) if R['RO_cap'] is not None else None)


def f2(s, scale, rt):
    """hybrid on Open (Links kept): copy backward phrases >= LAMBDA, chase+spell the rest"""
    R = ROUTE[rt]
    saved = (s['skip_short'] * (R['chase'] + R['spell_m']) + s['skip_long'] * (R['chase'] + R['spell_m'] + R['spell_long'])) * scale / 1e6
    copies = copy_ms(s['hist'], s['long_excess'], scale)
    resumes = s['groups'] * RESUME * scale / 1e6
    V = saved - copies - resumes
    out = dict(z=round(s['z'] * scale), groups=round(s['groups'] * scale), saved=round(saved, 2), copies=round(copies, 2),
               resumes=round(resumes, 2), V=round(V, 2), A_max=round(V - R['bar'], 2))
    out['A_max_ns_per_phrase'] = round((V - R['bar']) * 1e6 / (s['z'] * scale), 1) if s['z'] else None
    out['A_max_ns_per_group'] = round((V - R['bar']) * 1e6 / (s['groups'] * scale), 1) if s['groups'] else None
    if R['LO_cap'] is not None:
        out['A_10'] = round(V - (R['LO_rep'] - R['LO_cap']), 2)
    return out


def typed(z, scale_z, rt, n):
    """holes.py copies() oracle consumer (Links -> Output frame): z hops at chase price + z le64 + n chunk32"""
    R = ROUTE[rt]
    saved = R['chase_ms'] + (60.427 * (0.4934732 + 0.2665268) if rt == 'pf' else 111.449 * (0.4845878 + 0.1445092))
    added = (z * (R['chase'] + NS['le64']) + n * NS['chunk']) / 1e6
    return dict(z=z, saved=round(saved, 2), added=round(added, 2), V=round(saved - added, 2), A_max=round(saved - added - R['bar'], 2),
                A_max_ns_per_phrase=round((saved - added - R['bar']) * 1e6 / z, 2))


def main(path):
    rows = load(path)
    A = aggregate(rows)
    scale = X1['n'] / A['n']  # sample -> x1 by bytes (exact 1.0 on the whole corpus)
    res = dict(source=os.path.relpath(path, HERE), blocks=len(rows), scale_to_x1=round(scale, 4),
               counts=dict(n=A['n'], r=A['r'], m=A['m'], z=A['z'], v=A['v'], phi_phrases=A['phi'], visits_long=A['visits_long']))
    for rt in ('pf', 'di'):
        R = ROUTE[rt]
        o = res.setdefault(rt, {})
        # ---- typed-hole reproduction and correction (Links -> Output frame)
        o['typed_z_n_over_42.5'] = typed(round(X1['n'] / 42.5), 1, rt, X1['n'])
        o['typed_z_true'] = typed(round(A['z'] * scale), 1, rt, X1['n'])
        # ---- F1 pure copy decoders
        o['F1_lz77_recent'] = f1(A['lzF1'], A['lzF1x'], A['lz_lit'], scale, rt)
        o['F1_lz77_census_src'] = f1(A['lzF1c'], A['lzF1cx'], A['lz_lit'], scale, rt)
        o['F1_lex_ignoring_direction'] = f1(A['lexF1'], A['lexF1x'], A['lex_lit'], scale, rt)
        o['F1_phi_ignoring_direction'] = f1(A['phiF1'], A['phiF1x'], A['phi_lit'], scale, rt)
        # ---- F2 hybrids
        for p in ('lz', 'lex', 'phi'):
            o[f'F2_{p}'] = {lam: f2(s, scale, rt) for lam, s in A['F2'][p].items() if s['z']}
        # ---- cylinders: k-step walker (F1 frame), optimistic: perfect MLP lanes for free
        cyl = {}
        for k, P in A['cyl'].items():
            k_ = int(k)
            Pk = P * scale
            per_block_bytes = P / len(rows) * (16 + k_)
            gc = 1 if per_block_bytes <= 256 * 1024 else 2  # L2 (i9 256 KiB) or L3 class for the piece table
            copyk = NS['le16'] if k_ <= 16 else (NS['le32'] if k_ <= 32 else NS['le64'])
            step = NS['g'][gc] + copyk + 0.534 * NS['miss']  # 0.534 fast-forwards/step (capped move structure, lit. s2.2)
            steps = X1['n'] / k_
            body = steps * step / 1e6 + R['settle']
            V = R['RO_rep'] - body
            Amax = R['RO_bud'] - body
            write_floor = Pk * (16 + k_) * NS['chunk'] / 1e6
            cyl[k] = dict(P_k=round(Pk), P_over_n=round(P / A['n'], 4), table_kib_per_block=round(per_block_bytes / 1024, 1),
                          step_ns=round(step, 2), consumer_ms=round(body, 2), V=round(V, 2), A_max=round(Amax, 2),
                          A_max_ns_per_piece=round(Amax * 1e6 / Pk, 2), table_write_floor_ms=round(write_floor, 2),
                          A_10=round(R['RO_cap'] - body, 2) if R['RO_cap'] is not None else None)
        o['cylinders'] = cyl
        # ---- tour / band itinerary / anchors (stage arithmetic)
        m = X1['m']
        o['tour_codes'] = dict(V=round(R['wire'] + R['chase_ms'], 2), A_max_from_bands=R['TB_bud'], A_max_from_runs=R['RT_bud'],
                               A_10_from_runs=R['RT_cap'])
        o['tour_row_ids'] = dict(V_best_L1=round(R['chase_ms'] - m * (NS['g'][0] + 4 * NS['seqb']) / 1e6, 2),
                                 V_open_locality=round(R['chase_ms'] - m * (0.85 * NS['g'][1] + 0.15 * NS['g'][2] + 4 * NS['seqb']) / 1e6, 2))
        o['anchors'] = dict(V_max=round((R['chase'] - R['chase_floor']) * m / 1e6, 2),
                            A_max=round((R['chase'] - R['chase_floor']) * m / 1e6 - R['bar'], 2))
        # ---- SA samples at run heads (+ tails) = Phi-BMS coordinates in row order: text-order sort charged
        sort_scatter = (X1['r'] * NS['g'][2] + X1['n'] * 4 * NS['seqb']) / 1e6
        sort_radix = X1['r'] * 2 * NS['radix'] / 1e6
        o['sa_samples_sort_ms'] = dict(scatter_l3_plus_scan=round(sort_scatter, 2), radix_2pass=round(sort_radix, 2))
    return res


def md(res):
    L = []
    pf, di = res['pf'], res['di']
    L.append(f"source {res['source']}, blocks {res['blocks']}, scale to x1 {res['scale_to_x1']}, counts {res['counts']}")
    L.append('')
    L.append('| entry | pf V | pf A_max | pf A_10 | di V | di A_max | di A_10 |')
    L.append('|---|---:|---:|---:|---:|---:|---:|')
    for k in ('F1_lz77_recent', 'F1_lz77_census_src', 'F1_lex_ignoring_direction', 'F1_phi_ignoring_direction'):
        a, b = pf[k], di[k]
        L.append(f"| {k} (consumer pf {a['consumer_ms']}, di {b['consumer_ms']}) | {a['V']} | {a['A_max']} | {a['A_10']} | {b['V']} | {b['A_max']} | {b['A_10']} |")
    for k in ('typed_z_n_over_42.5', 'typed_z_true'):
        a, b = pf[k], di[k]
        L.append(f"| {k} (z {a['z']}) | {a['V']} | {a['A_max']} | | {b['V']} | {b['A_max']} | |")
    L.append('')
    L.append('| F2 hybrid | LAMBDA | z_L | groups | pf saved | pf copies | pf resumes | pf V | pf A_max | ns/phrase | ns/group | pf A_10 | di V | di A_max |')
    L.append('|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
    for p in ('lz', 'lex', 'phi'):
        for lam, a in pf[f'F2_{p}'].items():
            b = di[f'F2_{p}'][lam]
            L.append(f"| {p} | {lam} | {a['z']} | {a['groups']} | {a['saved']} | {a['copies']} | {a['resumes']} | {a['V']} | {a['A_max']} | "
                     f"{a['A_max_ns_per_phrase']} | {a['A_max_ns_per_group']} | {a.get('A_10')} | {b['V']} | {b['A_max']} |")
    L.append('')
    L.append('| cylinders k | P_k | P/n | KiB/block | step ns | pf consumer | pf V | pf A_max | ns/piece | write floor | pf A_10 | di V | di A_max |')
    L.append('|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|')
    for k, a in pf['cylinders'].items():
        b = di['cylinders'][k]
        L.append(f"| {k} | {a['P_k']} | {a['P_over_n']} | {a['table_kib_per_block']} | {a['step_ns']} | {a['consumer_ms']} | {a['V']} | {a['A_max']} | "
                 f"{a['A_max_ns_per_piece']} | {a['table_write_floor_ms']} | {a['A_10']} | {b['V']} | {b['A_max']} |")
    L.append('')
    for k in ('tour_codes', 'tour_row_ids', 'anchors', 'sa_samples_sort_ms'):
        L.append(f"- {k}: pf {pf[k]} | di {di[k]}")
    return '\n'.join(L) + '\n'


if __name__ == '__main__':
    path = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, 'out', 'census.jsonl')
    res = main(path)
    name = os.path.splitext(os.path.basename(path))[0]
    json.dump(res, open(os.path.join(HERE, 'out', f'price_{name}.json'), 'w'), indent=1)
    t = md(res)
    open(os.path.join(HERE, 'out', f'price_{name}.md'), 'w').write(t)
    print(t)
