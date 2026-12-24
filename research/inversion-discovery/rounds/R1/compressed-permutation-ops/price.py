"""Charged budget of every compressed-permutation route (x1 ms, 233 blocks). usage: python3 price.py
Prices: map/prices.md (pins there): s3 stage table (pf/direct ns per unit, 10T i9 floors), s4 10T primitives
(i9p line numbers), s2 budgets; holes.py copies() (claude/exciting-shannon-0vsbqx e7c6cb45, holes.py:167-187,
full-charge terms :263-272) replicated exactly (self-check below reproduces T_twin_text).  Counts: out/*.jsonl."""
import json, pathlib
H = pathlib.Path(__file__).resolve().parent / 'out'
ld = lambda f: [json.loads(l) for l in open(H / f)]
N = dict(n=209_697_662, r=15_141_602, m=26_567_581, strips=755_021, bands=827_858, steps=2_668_970, long=1_708_133)
# --- prices (ns) ---
P = dict(mlp_l1=0.67, mlp_l2=1.33, mlp_l3=4.45, wire_row=0.214, seq_read=0.006, le64=1.02, chunk32=0.017,
         long_exit=14.11, long_visit=9.43, rank512=5.07, wavelet=5.43, mispredict=3.65)          # 10T, prices.md s4
STAGE = dict(pf=dict(chase=38.07, spell=60.43, w_m=0.493, w_long=0.267, wire=8.99, step=11.00, strip=11.69, band=11.68,
                     band_wire=3.76, bar=8.05, runs_out=180.85, links_out=90.61, floors=10.09 + 3.56),
             di=dict(chase=42.64, spell=111.45, w_m=0.485, w_long=0.145, wire=13.31, step=12.24, strip=13.01, band=13.00,
                     band_wire=3.76, bar=10.58, runs_out=260.99, links_out=159.89, floors=10.09 + 3.56 + 41.34))
FLOOR10T = dict(step=5.33, strip=7.79, band=5.92, chase=0.933)                                   # i9f, prices.md s3
ms = lambda count, ns: count * ns / 1e6


def copies_model(route, chased, spelled, n_copies, copied_bytes, tests, copy_extra_ns=None):
    """holes.py copies() (non-oracle) + its full-charge extra; copy_extra_ns replaces the per-copy
    (long_exit + mlp_l3 - le64) term when given (refined charge)."""
    s = STAGE[route]; m = N['m']
    row_w = s['w_m'] + s['w_long']
    hop = s['chase'] * 1e6 / m
    saved = s['chase'] * (1 - chased / m) + s['spell'] * row_w * (1 - spelled / m)
    absorbed = m - chased
    added = (chased * P['wire_row'] + n_copies * (3 * hop + P['le64']) + absorbed * (8 * P['seq_read'] + P['wire_row'])
             + copied_bytes * P['chunk32']) / 1e6
    per_copy = (P['long_exit'] + P['mlp_l3'] - P['le64']) if copy_extra_ns is None else copy_extra_ns
    extra = (tests * P['mlp_l1'] - absorbed * 8 * P['seq_read'] + 2 * m * P['wire_row']) / 1e6 + ms(n_copies, 1) * per_copy
    return dict(saved=round(saved, 2), added=round(added, 2), net=round(saved - added, 2), extra=round(extra, 2),
                full_net=round(saved - added - extra, 2), bar=s['bar'])


out = []
pr = lambda *a: out.append(' '.join(str(x) for x in a))
# self-check: T_twin_text (holes-output.txt: saved 25.06 added 9.62 net 15.44 full_charge_net -21.13 pf)
chk = copies_model('pf', 18_915_237, 18_416_491, 498_746, 53_533_163, 25_108_919)
pr('self-check T_twin_text pf', chk)
assert (chk['saved'], chk['added'], chk['net'], chk['full_net']) == (25.06, 9.62, 15.44, -21.13)

pr('\n[A] pointwise compressed evaluation over the n-cycle (RLBWT / Barbay-Navarro / move structure)')
for name, ns in (('mlp_l2 (optimistic: structure >= 2r words > 256 KiB L2)', P['mlp_l2']), ('i9 10T chase floor', FLOOR10T['chase']),
                 ('mlp_l3', P['mlp_l3'])):
    body = ms(N['n'], ns) + STAGE['pf']['floors']
    pr(f'  n x {ns} ({name}) + CRC+stores = {body:.1f} ms vs Runs->Output pf {STAGE["pf"]["runs_out"]} -> {"STOP" if body > 180.85 else "fits"}')

pr('\n[C] psiR by its ascending runs (select on the derived label string), per tour step vs Open link+wire')
d = ms(N['m'], P['rank512'] - (STAGE['pf']['chase'] * 1e6 / N['m'] + STAGE['pf']['wire'] * 1e6 / N['m']))
pr(f'  m x (rank512 {P["rank512"]} - (hop 1.433 + wire 0.338)) = +{d:.1f} ms added -> STOP')

pr('\n[E2] head tours (exact elimination replay, out/elim_*233.jsonl)')
E = {k: ld(f'elim_{k}233.jsonl') for k in ('open', 'thinheads', 'allheads')}
S = lambda rows, k: sum(o[k] for o in rows)
o = {k: S(E['open'], k) for k in ('m', 'strips', 'steps', 'bands', 'long_visits')}
for mode in ('thinheads', 'allheads'):
    x = {k: S(E[mode], k) for k in ('m', 'strips', 'steps', 'bands', 'long_visits')}
    dm, ds, dst, db, dl = (o['m'] - x['m'], x['strips'] - o['strips'], x['steps'] - o['steps'], x['bands'] - o['bands'],
                           o['long_visits'] - x['long_visits'])
    for route in ('pf',):
        s = STAGE[route]
        # saving upper bound: chase, wiring rows, spell per-visit and per-long-spell weights scale with the removed units
        save = s['chase'] * dm / o['m'] + s['wire'] * dm / o['m'] + s['spell'] * (s['w_m'] * dm / o['m'] + s['w_long'] * max(dl, 0) / o['long_visits'])
        cost = ms(dst, s['step']) + ms(ds, s['strip']) + ms(db, s['band'] + s['band_wire'])
        costf = ms(dst, FLOOR10T['step']) + ms(ds, FLOOR10T['strip']) + ms(db, FLOOR10T['band'])
        pr(f'  {mode}: visits {x["m"]:,} (-{dm:,}); +steps {dst:,} +strips {ds:,} +bands {db:,}; long visits -{dl:,}')
        pr(f'    saving <= {save:.1f} ms; added >= {cost:.1f} ms at pf stage prices, >= {costf:.1f} ms at i9 10T floors -> STOP (x{costf / save:.1f} at floors)')

pr('\n[F] lockstep run-level walk (all arcs advanced together; S12 ratios scaled to C233)')
seg = ld('seg_s12.jsonl')
m12 = sum(x['m'] for x in seg); r12 = sum(x['r'] for x in seg)
best = min(('lock_psi_HE', 'lock_psi_H', 'lock_LF_HE', 'lock_LF_H'), key=lambda k: sum(x[k] for x in seg))
ops = sum(x[best] for x in seg) / m12 * N['m']
seeds = sum(x['seeds_HE'] for x in seg) / r12 * N['r']
body = ms(ops, 1.433) + ms(N['n'], P['mlp_l1']) + ms(seeds, 1.433) + STAGE['pf']['floors']
pr(f'  best schedule {best}: {ops / N["m"]:.3f} m interval ops; body >= ops x hop 1.433 ({ms(ops, 1.433):.1f}) + n arc appends x mlp_l1 0.67 ({ms(N["n"], 0.67):.1f})'
   f' + stitch {seeds / N["r"]:.3f} r x 1.433 ({ms(seeds, 1.433):.1f}) + floors 13.65 = {body:.1f} ms vs 180.85 -> STOP')

pr('\n[G1] translated-copy LZ of the n-cycle (S12 ratios)')
t = {k: sum(x['tlz_n']['64'][k] for x in seg) for k in ('lits', 'copies', 'copied', 'phrases')}
n12 = sum(x['n'] for x in seg)
lits = t['lits'] / m12 * N['m']
for name, ns in (('L3 (3.6 MB/block row->time table)', P['mlp_l3']), ('L1 (inadmissible lower bound)', P['mlp_l1'])):
    cps = t['copies'] / r12 * N['r']
    body = ms(N['n'], ns) + ms(lits, P['mlp_l2']) + ms(cps, 3 * 1.433 + P['le64']) + STAGE['pf']['floors']
    pr(f'  lits {t["lits"] / m12:.3f} m, copies {t["copies"] / r12:.3f} r, coverage {t["copied"] / n12:.4f} n; n row->time writes x {ns} ({name})'
       f' + lits x 1.33 + copies x (3 hops + le64) + floors = {body:.1f} ms vs 180.85 (run decoding/pass1 uncharged) -> {"STOP" if body > 180.85 else "fits"}')

pr('\n[G2] translated-copy LZ of the tour (C233, |d| <= 16), holes.py copies() model')
tz = ld('tlzR233.jsonl')
z = {k: sum(x['D16'][k] for x in tz) for k in ('copies', 'lits', 'copied', 'copied_bytes', 'tests_bits', 'tests_valid', 'long_copies')}
pr('  counts', z)
sd = open(H / 'tlz_srcdist_s12.txt').read().splitlines()[-2]
tot = json.loads(sd.split('TOTAL ', 1)[1])
f32, f256 = tot['le32k'] / tot['copies'], tot['le256k'] / tot['copies']
refined = f32 * P['mlp_l1'] + (f256 - f32) * P['mlp_l2'] + (1 - f256) * P['mlp_l3'] \
    + z['long_copies'] / z['copies'] * (P['long_visit'] - P['le64'])
for route in ('pf', 'di'):
    for label, tests, cx in (('full charge (holes.py)', z['tests_bits'], None),
                             ('refined copy charge (measured source distance, long-visit price)', z['tests_bits'], refined),
                             ('refined + oracle tests (only valid partners gathered)', z['tests_valid'], refined)):
        res = copies_model(route, z['lits'], z['lits'], z['copies'], z['copied_bytes'], tests, cx)
        pr(f'  {route} {label}: {res}  -> {"clears bar" if res["full_net"] > res["bar"] else "STOP"}')
pr(f'  refined per-copy extra = {refined:.3f} ns (sources <= 32 KiB {f32:.3f}, <= 256 KiB {f256:.3f})')

pr('\n[E1] head-time recurrence from one seed: >= r - 1 head ops = 1.000 ops per run-start sample vs DE:134 c* = 0.424 -> STOP')
txt = '\n'.join(out)
print(txt)
(H / 'price.txt').write_text(txt + '\n')
