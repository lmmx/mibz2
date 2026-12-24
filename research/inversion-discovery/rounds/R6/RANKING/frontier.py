#!/usr/bin/env python3
"""R6 RANKING: structure x floors frontier (build-free arithmetic + exact x1 counts from existing records).

Inputs (read-only):
  research/cost-map/results/i9-floors.json   (i9 10T stage floors, 'headroom' entries; ghz_10t 4.881)
  research/cost-map/results/block-costs.tsv  (per-block Open counts; m per block for the link-residency test)
  rounds/R1/oracle-price-list/out/all233.jsonl (exact x1 LZ77 hybrid stats per LAMBDA, all 233 blocks)
  rounds/R1/oracle-price-list/price.py (copy_ms, NS: the sheet's copy prices; imported, not re-typed)
Counts quoted (with source) where no record exists: d_2, d_SS, census orders, maximal bands.
No capture is loaded; runs < 1 s.
"""
import json, math, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, '..', '..', '..'))          # research/inversion-discovery
CM = os.path.abspath(os.path.join(ROOT, '..', 'cost-map', 'results'))
sys.path.insert(0, os.path.join(ROOT, 'rounds', 'R1', 'oracle-price-list'))
import price as OPL  # noqa: E402  (copy_ms, NS, RESUME)

GHZ = 4.881  # i9 10T clock (R4 envelope; i9-floors basis)
fl = {e['stage']: e for e in json.load(open(os.path.join(CM, 'i9-floors.json')))['headroom']}
F = dict(pass1=fl['pass1']['floor_10t_ns'], arena=fl['elim_construct']['floor_10t_ns'],
         elim=fl['elimination']['floor_10t_ns'], seal=fl['elim_seal']['floor_10t_ns'],
         wire=fl['wiring']['floor_10t_ns'], chase=fl['chase_or_walk']['floor_10t_ns'],
         spell=fl['spell_settle_bundle']['floor_10t_ns'])
PF = dict(pass1=2.046, arena=11.69, elim=11.00, seal=11.68, wire=0.338, chase=1.433, spell=2.275)  # prices.md s3 pf
X1 = dict(records=16_320_934, r=15_141_602, strips=755_021, steps=2_668_970, bands=827_858, m=26_567_581,
          out=209_691_304, long=1_707_792, n=209_697_662)                                     # prices.md s1
FIXED = 0.159  # rle1/crc rows (R4 envelope)
CAP = 119.16

# spell_settle floor split (i9-floors basis string: ~4.05 cyc/row spelling incl. LONG branch, llvm-mca 2.05;
# p5 settle-crc 14 cyc/64 B = 1.73 cyc/row). Basis A = this cycle split; basis B = count-weight split (R4 agg).
crc_ns_B = 14 / 64 / GHZ
SPELL_A = dict(byte=crc_ns_B, short=2.05 / GHZ)
SPELL_A['long_extra'] = (F['spell'] * X1['m'] - SPELL_A['byte'] * X1['out'] - SPELL_A['short'] * X1['m']) / X1['long']
spell_ms = F['spell'] * X1['m'] / 1e6
SPELL_B = dict(byte=0.24 * spell_ms * 1e6 / X1['out'], short=0.4935 * spell_ms * 1e6 / X1['m'],
               long_extra=0.2665 * spell_ms * 1e6 / X1['long'])
CHASE_PORT6 = 2.71 / GHZ  # chase floor without L2/L3 misses (port-6 2.71 cyc/row)

out = []
P = out.append


def ms(c, ns):
    return c * ns / 1e6


def f1_total(counts, chase_ns=None, spell=SPELL_A):
    """F1 at i9 10T floors with given counts; spell split by basis."""
    ch = F['chase'] if chase_ns is None else chase_ns
    st = dict(pass1=ms(counts['records'], F['pass1']), arena=ms(counts['strips'], F['arena']),
              elim=ms(counts['steps'], F['elim']), seal=ms(counts['bands'], F['seal']),
              wire=ms(counts['m_wired'], F['wire']), chase=ms(counts['m_chased'], ch),
              spell=ms(counts['out'], spell['byte']) + ms(counts['m_spelled'], spell['short'])
              + ms(counts['long_spelled'], spell['long_extra']) + counts.get('copies_ms', 0.0)
              + counts.get('resumes_ms', 0.0))
    return st, sum(st.values()) + FIXED


base = dict(records=X1['records'], strips=X1['strips'], steps=X1['steps'], bands=X1['bands'], m_wired=X1['m'],
            m_chased=X1['m'], m_spelled=X1['m'], long_spelled=X1['long'], out=X1['out'])
st0, T0 = f1_total(base)
P('== F0. F1 at i9 10T floors (Open counts) ==')
P(f"floors ns: " + ', '.join(f"{k} {v:.4f}" for k, v in F.items()))
P(f"spell split A (cycle basis): byte {SPELL_A['byte']:.5f} ns/B, short visit {SPELL_A['short']:.4f}, long extra "
  f"{SPELL_A['long_extra']:.3f} ns/long visit; B (count weights): byte {SPELL_B['byte']:.5f}, short "
  f"{SPELL_B['short']:.4f}, long extra {SPELL_B['long_extra']:.3f}")
P('stage ms: ' + ', '.join(f"{k} {v:.2f}" for k, v in st0.items()) + f"; total {T0:.2f} (R4: 104.50)")
rho0 = (CAP - FIXED) / (T0 - FIXED)
P(f"rho0 = {rho0:.4f} (R4 1.1406)")

# ---------------------------------------------------------------- levers
P('\n== L. Exact structural count levers (x1), priced at the F1 floors ==')
lev = {}
# L1 steps
d2, dss_lo, dss_hi, dss_c = 1_831_217, 870_000, 940_000, 910_000   # CLB; CLB check (d_SS 0.87-0.94M, pooled 0.91M)
census_best = 2_223_511                                             # CLB / rauzy-census README:17-23 best order
for name, c in [('d_SS central 0.91M (bound, gap tags free)', dss_c), ('d_SS lo 0.87M', dss_lo),
                ('d_SS hi 0.94M', dss_hi), ('d_2 (gap tags charged as compositions)', d2),
                ('census best measured order (exact, attained)', census_best)]:
    P(f"steps -> {name}: removed {X1['steps'] - c:,} -> {ms(X1['steps'] - c, F['elim']):.2f} ms at floor 5.327")
lev['steps_bound'] = ms(X1['steps'] - dss_c, F['elim'])
lev['steps_d2'] = ms(X1['steps'] - d2, F['elim'])
lev['steps_attained'] = ms(X1['steps'] - census_best, F['elim'])
# measured selection overhead of the attained orders (census, VM): best order 831 ns/step, online_flat 159.6 ns/step
P(f"  attained orders' measured selection: best order 831 ns/step x {census_best:,} = {ms(census_best, 831):.0f} ms; "
  f"online_flat 159.6 ns/step x ~2.24M = {ms(2_240_000, 159.6):.0f} ms (census, VM, reject-only): no attained order is "
  f"a lever; reopen needs <= +4.9 ns/step (census) and the bound needs zero")
# L2 bands
maxb = 598_260  # P_G maximal bands (R2 RANKING-1 W3 / listBandMaps_mergeCoherentBands)
lev['bands'] = ms(X1['bands'] - maxb, F['seal'])
P(f"bands -> maximal {maxb:,}: removed {X1['bands'] - maxb:,} x seal floor {F['seal']:.3f} = {lev['bands']:.2f} ms "
  f"(wiring is per row in F1; coalescing test labelled free)")
# L3 records
lev['records'] = ms(X1['records'] - X1['r'], F['pass1'])
P(f"records -> maximal runs: removed {X1['records'] - X1['r']:,} 127-cut continuation records x pass1 floor "
  f"{F['pass1']:.4f} = {lev['records']:.2f} ms (upper bound: continuations ride the thick path; crosses the hole input)")

# L4 visits: in-frame long-phrase copies (exact x1 from OPL all233.jsonl), at floors
rows = [json.loads(l) for l in open(os.path.join(ROOT, 'rounds', 'R1', 'oracle-price-list', 'out', 'all233.jsonl'))]
assert len(rows) == 233 and sum(r['m'] for r in rows) == X1['m']
P(f"\nvisits: LZ77 copies of phrases >= LAMBDA inside Open's frame (OPL hybrid; exact x1, 233 blocks; wiring kept)")
P("| LAMBDA | z_L | groups | skipped short | skipped long | saved A | saved B | copies | resumes 16.2 / 6.5 | "
  "V A (16.2) | V A (6.5) | V B (6.5) | A_10 room per phrase (A, 6.5) |")
vis = {}
for lam in ['2', '4', '8', '12', '16', '32', '64', '128', '256', '512', '1024']:
    agg = dict(z=0, groups=0, skip_short=0, skip_long=0, hist=[[0] * 3 for _ in range(4)], long_excess=0.0)
    for r in rows:
        s = r['lz']['F2'].get(lam)
        if not s or not s.get('z'):
            continue
        for k in ('z', 'groups', 'skip_short', 'skip_long'):
            agg[k] += s[k]
        agg['hist'] = OPL.add_hist(agg['hist'], s['hist'])
        agg['long_excess'] += s['long_excess']
    sk = agg['skip_short'] + agg['skip_long']
    sav = {}
    for b, SP in (('A', SPELL_A), ('B', SPELL_B)):
        sav[b] = ms(sk, F['chase'] + SP['short']) + ms(agg['skip_long'], SP['long_extra'])
    cop = OPL.copy_ms(agg['hist'], agg['long_excess'], 1.0)
    res_hi, res_lo = ms(agg['groups'], OPL.RESUME), ms(agg['groups'], 2.85 + 3.65)
    VA_hi, VA_lo, VB_lo = sav['A'] - cop - res_hi, sav['A'] - cop - res_lo, sav['B'] - cop - res_lo
    vis[lam] = dict(z=agg['z'], groups=agg['groups'], skipped=sk, skip_long=agg['skip_long'], saved_A=sav['A'],
                    saved_B=sav['B'], copies=cop, res_hi=res_hi, res_lo=res_lo, VA_hi=VA_hi, VA_lo=VA_lo, VB_lo=VB_lo)
    P(f"| {lam} | {agg['z']:,} | {agg['groups']:,} | {agg['skip_short']:,} | {agg['skip_long']:,} | {sav['A']:.2f} | "
      f"{sav['B']:.2f} | {cop:.2f} | {res_hi:.2f} / {res_lo:.2f} | {VA_hi:.2f} | {VA_lo:.2f} | {VB_lo:.2f} | "
      f"{VA_lo * 1e6 / max(agg['z'], 1):.1f} ns |")
P("V = saved - copies - resume mechanics; the 6.5 ns resume = one P9.3 select 2.85 + one miss 3.65 per group (P5's one "
  "non-local rank acquisition). (S, Len) per phrase is NOT charged in V.")
P("\nnet of a further (S, Len) acquisition a' ns per phrase (basis A, resume 6.5): V - a' x z_L")
AP = (0.0, 2.85, 6.5, 12.0, 20.0)
P('| LAMBDA | ' + ' | '.join(f"a'={a}" for a in AP) + ' |')
for lam, d in vis.items():
    P(f"| {lam} | " + ' | '.join(f"{d['VA_lo'] - ms(d['z'], a):.2f}" for a in AP) + ' |')
for a in AP:
    bl = max(vis, key=lambda k: vis[k]['VA_lo'] - ms(vis[k]['z'], a))
    P(f"  best LAMBDA at a'={a}: {bl} -> {vis[bl]['VA_lo'] - ms(vis[bl]['z'], a):.2f} ms")
lev['visits_l64_free'] = vis['64']['VA_lo']
lev['visits_l64_a6.5'] = vis['64']['VA_lo'] - ms(vis['64']['z'], 6.5)
lev['visits_l2_free'] = vis['2']['VA_lo']

# same lever at today's pf stage prices (OPL f2 form: chase 1.433, spell_m 1.122, spell_long 9.43, resume 16.2 / 6.5)
spm, spl = 0.4935 * 60.427 / 26.567581, 0.2665 * 60.427 / 1.707792
for lam in ('16', '64', '256'):
    d = vis[lam]
    sv = ms(d['skipped'], 1.433 + spm) + ms(d['skip_long'], spl)
    P(f"  pf-stage form LAMBDA {lam}: saved {sv:.2f}, V {sv - d['copies'] - d['res_hi']:.2f} (resume 16.2) / "
      f"{sv - d['copies'] - d['res_lo']:.2f} (6.5) ms = {(sv - d['copies'] - d['res_lo']) * 1e6 / d['z']:.1f} ns/phrase "
      f"allowance for (S, Len, resume-row) acquisition; + skip-wiring if the parse is known before wiring: "
      f"{ms(d['skipped'], 0.338):.2f} pf / {ms(d['skipped'], F['wire']):.2f} at floor")

# L5 chase misses: links L2-resident
cols = None
mb = []
for line in open(os.path.join(CM, 'block-costs.tsv')):
    f = line.rstrip('\n').split('\t')
    if cols is None:
        cols = f
        continue
    d = dict(zip(cols, f))
    if d['is_open'] == '1':
        mb.append(int(d['m']))
assert len(mb) == 233 and sum(mb) == X1['m']
P(f"\nchase residency: floor {F['chase']:.4f} (latency-bound, miss@256K 15.0%) vs port-6 {CHASE_PORT6:.4f} ns/row: "
  f"<= {ms(X1['m'], F['chase'] - CHASE_PORT6):.2f} ms on all m")
for bits_extra in (0, 4, 8, 16):
    fit_b = [x for x in mb if x * (math.ceil(math.log2(x)) + bits_extra) / 8 <= 256 * 1024]
    P(f"  links of ceil(log2 m_b) + {bits_extra} bits fit 256 KiB L2 (links alone, nothing else resident): "
      f"{len(fit_b)}/233 blocks, {sum(fit_b) / X1['m']:.3f} of m")
ent = [x * (math.log2(x) - 1.4427) / 8 for x in mb]  # >= log2(m_b!) / 8 bytes (Stirling) for an arbitrary permutation
P(f"  entropy floor of an arbitrary tour permutation: mean {sum(ent) / len(ent) / 1024:.0f} KiB/block, "
  f"{sum(1 for e in ent if e <= 256 * 1024)}/233 blocks <= 256 KiB before any code bits")
lev['misses_all'] = ms(X1['m'], F['chase'] - CHASE_PORT6)

# ---------------------------------------------------------------- tiers
P('\n== T. Compatible tiers (levers act on disjoint stages unless noted) ==')
def tier(name, use, lam='64', a=0.0):
    v = vis[lam]
    c = dict(base)
    chase_ns = None
    if 'records' in use:
        c['records'] = X1['r']
    if 'bands' in use:
        c['bands'] = maxb
    if 'steps_bound' in use:
        c['steps'] = dss_c
    if 'steps_d2' in use:
        c['steps'] = d2
    if 'visits' in use:
        c['m_chased'] = X1['m'] - v['skipped']
        c['m_spelled'] = X1['m'] - v['skipped']
        c['long_spelled'] = X1['long'] - v['skip_long']
        c['copies_ms'] = v['copies']
        c['resumes_ms'] = v['res_lo'] + ms(v['z'], a)
    if 'misses' in use:
        chase_ns = CHASE_PORT6
    if 'skipwire' in use:
        c['m_wired'] = X1['m'] - v['skipped']
    st, T = f1_total(c, chase_ns)
    rho = (CAP - FIXED) / (T - FIXED)
    return dict(name=name, use=use, st=st, T=T, rho=rho, counts=c, chase_ns=chase_ns)


def today_spell(c):
    """pf spell_settle with the tier's counts: per-byte settle share fixed, per-visit and long shares scaled."""
    sp = ms(X1['m'], PF['spell'])
    return (0.24 * sp + 0.4935 * sp * c['m_spelled'] / X1['m'] + 0.2665 * sp * c['long_spelled'] / X1['long']
            + c.get('copies_ms', 0) + c.get('resumes_ms', 0))


tiers = [tier('T0 F1 (Open counts)', []),
         tier('T1 attained exact counts (maximal bands + maximal-run records)', ['bands', 'records']),
         tier('T2a T1 + steps at d_2 (gap tags charged)', ['bands', 'records', 'steps_d2']),
         tier('T2 T1 + steps at the d_SS bound (zero selection overhead)', ['bands', 'records', 'steps_bound']),
         tier("T3 T2 + copies of LZ77 phrases >= 64 B in Open's frame, (S,Len) free", ['bands', 'records', 'steps_bound', 'visits']),
         tier("T3b T3 with (S,Len) at a' = 6.5 ns/phrase", ['bands', 'records', 'steps_bound', 'visits'], '64', 6.5),
         tier("T3x T2 + every LZ77 phrase copied in Open's frame, (S,Len) free (F2-in-frame edge)",
              ['bands', 'records', 'steps_bound', 'visits'], '2'),
         tier('T4 T3 + L2-resident links (chase at port-6 floor)', ['bands', 'records', 'steps_bound', 'visits', 'misses']),
         tier('T3w T3 + skip-wiring of copied rows', ['bands', 'records', 'steps_bound', 'visits', 'skipwire'])]
P('| tier | total ms | vs F1 | rho (uniform realisation/floor) | headroom capture needed from today pf |')
for t in tiers:
    # today pf with the same counts: stage prices per unit, copies/resumes at sheet prices
    c = t['counts']
    today = (ms(c['records'], PF['pass1']) + ms(c['strips'], PF['arena']) + ms(c['steps'], PF['elim'])
             + ms(c['bands'], PF['seal']) + ms(c['m_wired'], PF['wire']) + ms(c['m_chased'], PF['chase'])
             + today_spell(c) + FIXED)
    t['today'] = today
    cap_share = (today - CAP) / (today - t['T'])
    P(f"| {t['name']} | {t['T']:.2f} | {t['T'] - T0:+.2f} | {t['rho']:.4f} | today {today:.2f}: {cap_share:.3f} |")

# per-stage cycle budgets at T1 and T2 (and T0 for reference)
for t in (tiers[0], tiers[1], tiers[3], tiers[4]):
    P(f"\n-- per-stage budgets at {t['name']} (rho {t['rho']:.4f}; cycles at {GHZ} GHz) --")
    P('| stage | count | floor ns (cyc) | floor ms | uniform budget ns (cyc) | today pf ns (ratio) | cut needed ms | '
      'max if rest at floor ns (cyc) | keep at pf, rest at floors |')
    c = t['counts']
    cnt = dict(pass1=c['records'], arena=c['strips'], elim=c['steps'], seal=c['bands'], wire=c['m_wired'],
               chase=c['m_chased'], spell=c['m_spelled'])
    slack = CAP - t['T']
    for k in ('pass1', 'arena', 'elim', 'seal', 'wire', 'chase', 'spell'):
        flr = F[k] if not (k == 'chase' and t['chase_ns']) else t['chase_ns']
        stm = t['st'][k]
        ns_eff = stm * 1e6 / cnt[k]  # effective floor per unit (spell includes byte part, copies, resumes)
        bud = ns_eff * t['rho']
        today_ms = today_spell(c) if k == 'spell' else ms(cnt[k], PF[k])
        today_ns = today_ms * 1e6 / cnt[k]
        cut = today_ms - stm * t['rho']
        mx = ns_eff + slack * 1e6 / cnt[k]
        keep = t['T'] - stm + today_ms
        P(f"| {k} | {cnt[k]:,} | {ns_eff:.4f} ({ns_eff * GHZ:.2f}) | {stm:.2f} | {bud:.4f} ({bud * GHZ:.2f}) | "
          f"{today_ns:.3f} ({today_ns / ns_eff:.2f}) | {cut:.2f} | {mx:.4f} ({mx * GHZ:.2f}) | "
          f"{keep:.2f} {'BLOCKS' if keep > CAP else 'ok'} |")
    P(f"whole call: {CAP / X1['r'] * 1e6 / 1e6 * 1e6 / 1e6:.0f}") if False else None
    P(f"cap per maximal run {CAP * 1e6 / X1['r']:.3f} ns = {CAP * 1e6 / X1['r'] * GHZ:.1f} cyc; this tier at floors "
      f"{t['T'] * 1e6 / X1['r'] * GHZ:.1f} cyc/run; Open today {188.90 * 1e6 / X1['r'] * GHZ:.1f} cyc/run")
# pass1 bottom-up reading (R3 pass1-without-arena 21.86) for the blocking test
for t in (tiers[0], tiers[3]):
    P(f"pass1 kept at bottom-up 21.86 (R3), rest at floors ({t['name'][:3]}): {t['T'] - t['st']['pass1'] + 21.86:.2f}")
# spell kept at pf with each tier
P('\nsensitivity: spell split basis B (count weights) at T2: '
  f"{f1_total(tiers[3]['counts'], None, SPELL_B)[1]:.2f}")
# P11 claim check: 'together they relax F1 from 1.14x to roughly 1.5x'
P(f"\nP11 check: rho T2 {tiers[3]['rho']:.3f}; T3 {tiers[4]['rho']:.3f}; T3b {tiers[5]['rho']:.3f}; T3x {tiers[6]['rho']:.3f}")
json.dump(dict(T={t['name']: dict(total=round(t['T'], 3), rho=round(t['rho'], 4), today=round(t['today'], 2),
                                  stages={k: round(x, 3) for k, x in t['st'].items()}) for t in tiers},
               levers={k: round(x, 3) for k, x in lev.items()},
               visits={k: {kk: (round(vv, 3) if isinstance(vv, float) else vv) for kk, vv in d.items()} for k, d in vis.items()}),
          open(os.path.join(HERE, 'frontier.json'), 'w'), indent=1)
print('\n'.join(x for x in out if x is not None))
