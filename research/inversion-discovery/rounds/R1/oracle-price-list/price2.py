#!/usr/bin/env python3
"""oracle-price-list pricer, part 2 (build-free): LZ77-with-byte, LZ-End, exact BMS sweep consumers, SLP,
the full parse in Open's frame, and the 10 GB/s cap of a free tour. Reads out/{census,all233,lz77c,lzend,
bms_sched}.jsonl; prices exactly as price.py (same consumer, same constants). -> out/price_extra.{json,md}

Same-sample rule: a parse is compared with LZ77 on the SAME blocks, then the sample's per-byte consumer
ms is scaled by n_x1 / n_sample (labelled 'scaled'); whole-corpus rows are exact.
"""
import contextlib, io, json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from price import NS, ROUTE, X1, copy_ms  # noqa: E402

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/map/prices')
with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
    import price_body  # noqa: E402  (read-only use of plan.py through the map helper)


def jl(name):
    p = os.path.join(HERE, 'out', name + '.jsonl')
    return [json.loads(l) for l in open(p)] if os.path.exists(p) else []


def addh(a, b):
    return [[a[i][j] + b[i][j] for j in range(3)] for i in range(4)]


Z = [[0] * 3 for _ in range(4)]


def f1_from(hist, exc, lits, scale, rt):
    R = ROUTE[rt]
    K = copy_ms(hist, exc, scale) + lits * NS['le16'] * scale / 1e6
    body = K + R['settle']
    return dict(copies_ms=round(K, 2), consumer_ms=round(body, 2), V=round(R['RO_rep'] - body, 2),
                A_max=round(R['RO_bud'] - body, 2), A_10=round(R['RO_cap'] - body, 2) if R['RO_cap'] is not None else None)


def main():
    census = {o['id']: o for o in jl('census')}
    allr = jl('all233')
    lz77c = {o['id']: o for o in jl('lz77c')}
    lzend = {o['id']: o for o in jl('lzend')}
    bms = {o['id']: o for o in jl('bms_sched')}
    res = {}
    # ---- parse family on common samples: LZ77 factorisation vs LZ77-with-byte vs LZ-End
    for label, ids in (('lz12', sorted(lz77c)), ('lzend5', sorted(lzend))):
        n = sum(census[i]['n'] for i in ids)
        sc = X1['n'] / n
        h_f = Z; x_f = 0; lit_f = 0; zf = 0
        h_c = Z; x_c = 0; lit_c = 0; zc = 0
        h_e = Z; x_e = 0; lit_e = 0; ze = 0
        for i in ids:
            o = census[i]['lz']
            h_f = addh(h_f, o['F1']['hist']); x_f += o['F1']['long_excess']; lit_f += o['literals']; zf += o['z']
            c = lz77c[i]
            h_c = addh(h_c, c['hist']); x_c += c['long_excess']; lit_c += c['z77c'] - c['copies']; zc += c['z77c']
            if i in lzend:
                e = lzend[i]
                h_e = addh(h_e, e['hist']); x_e += e['long_excess']; lit_e += e['z_end'] - e['copies']; ze += e['z_end']
        r = dict(blocks=ids, n=n, z_fact=zf, z77c=zc, z_end=ze if label == 'lzend5' else None)
        for rt in ('pf', 'di'):
            r[rt] = dict(lz77_fact=f1_from(h_f, x_f, lit_f, sc, rt), lz77_with_byte=f1_from(h_c, x_c, lit_c, sc, rt))
            if label == 'lzend5':
                r[rt]['lz_end'] = f1_from(h_e, x_e, lit_e, sc, rt)
        res[label] = r
    # ---- exact BMS sweep consumers (12 blocks): sub-phrases of constant sweep index
    ids = sorted(bms)
    n = sum(bms[i]['n'] for i in ids)
    sc = X1['n'] / n
    b = dict(blocks=ids)
    for k in ('lex', 'phi'):
        h = Z; x = 0; ex = 0; subs = 0; fw = 0; sweeps = []
        for i in ids:
            o = bms[i][k]
            h = addh(h, o['hist']); x += o['long_excess']; ex += o['explicit']; subs += o['sub_phrases']; fw += o['sub_fwd']
            sweeps.append(o['sweeps'])
        b[k] = dict(sub_phrases=subs, sub_phrases_over_n=round(subs / n, 4), sub_fwd=fw, sweeps_min_max=[min(sweeps), max(sweeps)])
        for rt in ('pf', 'di'):
            b[k][rt] = f1_from(h, x, ex, sc, rt)
    res['bms_exact_sweeps'] = b
    # ---- BMS resolved to a one-pass copy parse (bms_resolve.py), same 12 blocks; resolution itself unpriced
    rv = {o['id']: o for o in jl('bms_resolve')}
    if rv:
        ids = sorted(rv)
        n = sum(rv[i]['n'] for i in ids)
        sc = X1['n'] / n
        zf = sum(census[i]['lz']['z'] for i in ids)
        r2 = dict(blocks=ids, z_fact=zf)
        for k in ('lex', 'phi'):
            h = Z; x = 0; lit = 0; pcs = 0
            for i in ids:
                o = rv[i][k]
                h = addh(h, o['hist']); x += o['long_excess']; lit += o['literals']; pcs += o['pieces']
            r2[k] = dict(pieces=pcs, pieces_over_z=round(pcs / zf, 3))
            for rt in ('pf', 'di'):
                r2[k][rt] = f1_from(h, x, lit, sc, rt)
        res['bms_resolved_one_pass'] = r2
    # ---- full LZ77 parse in Open's frame (F2 with LAMBDA = 1: no stops, no resumes), whole corpus
    if len(allr) == 233:
        h = Z; x = 0; lit = 0
        for o in allr:
            h = addh(h, o['lz']['F1']['hist']); x += o['lz']['F1']['long_excess']; lit += o['lz']['literals']
        K = copy_ms(h, x, 1.0) + lit * NS['le16'] / 1e6
        open_frame = {}
        for rt in ('pf', 'di'):
            R = ROUTE[rt]
            saved = (X1['m'] * (R['chase'] + R['spell_m']) + 1_708_133 * R['spell_long']) / 1e6
            V = saved - K
            open_frame[rt] = dict(saved=round(saved, 2), copies=round(K, 2), V=round(V, 2), A_max=round(V - R['bar'], 2),
                                  A_max_ns_per_phrase=round((V - R['bar']) * 1e6 / X1['z'], 2),
                                  A_10=round(V - (R['LO_rep'] - R['LO_cap']), 2) if R['LO_cap'] is not None else None)
        res['lz77_full_parse_open_frame'] = open_frame
    # ---- SLP of size g: memoised first-expansion decoder >= LZ77 copy loop + g rule visits
    # rule visit = rule-table gather (L2 class) + half a mispredict on the first-expansion test
    c_rule = NS['g'][1] + 0.5 * NS['miss']
    slp = dict(c_rule_ns=round(c_rule, 3))
    for rt in ('pf', 'di'):
        R = ROUTE[rt]
        f1lz = res.get('lz_all_f1', None)
        # whole-corpus LZ77 F1 (price.py): consumer pf 34.09, di 77.15 -> A_max 146.76 / 183.84; A_10 85.07 / 13.57
        base = json.load(open(os.path.join(HERE, 'out', 'price_all233.json')))[rt]['F1_lz77_recent']
        A, A10 = base['A_max'], base['A_10']
        slp[rt] = dict(A_max_at_g_eq_z=round(A - X1['z'] * c_rule / 1e6, 2), A_max_at_g_3z=round(A - 3 * X1['z'] * c_rule / 1e6, 2),
                       g_break_even=round(A * 1e6 / c_rule), g_break_even_over_z=round(A * 1e6 / c_rule / X1['z'], 2),
                       g_break_even_over_n=round(A * 1e6 / c_rule / X1['n'], 4),
                       g_10gbs=round(A10 * 1e6 / c_rule) if A10 and A10 > 0 else None,
                       A_max_bwt_rlslp_0274n=round(A - 0.274 * X1['n'] * c_rule / 1e6, 2))
    res['slp'] = slp
    # ---- 10 GB/s cap of a free tour (ThinQ+Bands -> Tour zeroes wiring + chase) and Runs->Tour
    with contextlib.redirect_stderr(io.StringIO()):
        caps = {}
        for rt, route in (('pf', 'par_fused'), ('di', 'direct')):
            caps[rt] = dict(tour_from_bands=price_body.ten_gbs_body_cap(route, ['wiring', 'chase_or_walk']),
                            links_to_tour=price_body.ten_gbs_body_cap(route, ['chase_or_walk']))
    res['ten_gbs_caps'] = {rt: {k: (round(v, 2) if v is not None else None) for k, v in c.items()} for rt, c in caps.items()}
    return res


def md(res):
    L = []
    for label in ('lz12', 'lzend5'):
        r = res[label]
        L.append(f"### {label}: blocks {r['blocks']}, n {r['n']}, z_fact {r['z_fact']}, z77c {r['z77c']}, z_end {r['z_end']} (scaled to x1 by n)")
        L.append('| parse | pf consumer | pf V | pf A_max | pf A_10 | di consumer | di V | di A_max | di A_10 |')
        L.append('|---|---:|---:|---:|---:|---:|---:|---:|---:|')
        for k in r['pf']:
            a, b = r['pf'][k], r['di'][k]
            L.append(f"| {k} | {a['consumer_ms']} | {a['V']} | {a['A_max']} | {a['A_10']} | {b['consumer_ms']} | {b['V']} | {b['A_max']} | {b['A_10']} |")
        L.append('')
    b = res['bms_exact_sweeps']
    L.append(f"### exact BMS sweep consumers, blocks {b['blocks']}")
    L.append('| parse | sub-phrases | /n | forward subs | sweeps min-max | pf consumer | pf V | pf A_max | di V | di A_max |')
    L.append('|---|---:|---:|---:|---|---:|---:|---:|---:|---:|')
    for k in ('lex', 'phi'):
        a = b[k]
        L.append(f"| {k} | {a['sub_phrases']} | {a['sub_phrases_over_n']} | {a['sub_fwd']} | {a['sweeps_min_max']} | {a['pf']['consumer_ms']} | {a['pf']['V']} | {a['pf']['A_max']} | {a['di']['V']} | {a['di']['A_max']} |")
    L.append('')
    if 'bms_resolved_one_pass' in res:
        r2 = res['bms_resolved_one_pass']
        L.append(f"### BMS resolved to a one-pass copy parse (12 blocks, z_fact {r2['z_fact']}; resolution cost NOT charged)")
        L.append('| parse | pieces | /z | pf consumer | pf V | pf A_max | pf A_10 | di V | di A_max |')
        L.append('|---|---:|---:|---:|---:|---:|---:|---:|---:|')
        for k in ('lex', 'phi'):
            a = r2[k]
            L.append(f"| {k} | {a['pieces']} | {a['pieces_over_z']} | {a['pf']['consumer_ms']} | {a['pf']['V']} | {a['pf']['A_max']} | {a['pf']['A_10']} | {a['di']['V']} | {a['di']['A_max']} |")
        L.append('')
    if 'lz77_full_parse_open_frame' in res:
        L.append(f"- full LZ77 parse in Open's frame (LAMBDA = 1, exact x1): {res['lz77_full_parse_open_frame']}")
    L.append(f"- SLP: {res['slp']}")
    L.append(f"- 10 GB/s caps (body ms x1): {res['ten_gbs_caps']}")
    return '\n'.join(L) + '\n'


if __name__ == '__main__':
    res = main()
    json.dump(res, open(os.path.join(HERE, 'out', 'price_extra.json'), 'w'), indent=1)
    t = md(res)
    open(os.path.join(HERE, 'out', 'price_extra.md'), 'w').write(t)
    print(t)
