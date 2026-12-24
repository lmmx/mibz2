"""R3 post-p8-residual: exact x1 par_fused ledger of the Runs->Output span after P8, split by visit class.

Inputs: ledger8.jsonl (ledger_counts.py on 8 fresh blocks) for class SHARES of records/bands/steps; x1 totals and class
visit/byte counts from census-tour C233 (map/census-tour.md 2.1, 2.2) and map/prices.md s1; prices from map/prices.md s3
(stage_table.out pf rows) and s4. Every price is cited inline. Output: markdown tables on stdout."""
import json, sys

# ---------------- x1 totals (map/prices.md s1; census-tour C233)
m_x1 = 26_567_581
n_x1 = 209_697_662
outb_x1 = 209_691_304
long_spells_x1 = 1_707_792          # cost-map count used by the planner weight
records_x1 = 16_320_934             # Open blocks (planner unit mtf_runs_all = 16,326,954 incl. non-Open blocks)
records_all = 16_326_954
thin_runs_x1 = 14_386_587           # census-tour 1
strips_x1 = 755_021
bands_open_x1 = 827_858
CLS = ['ident-lit', 'other-lit', 'inline', 'long']
vis_x1 = [11_467_407, 21_672_913 - 11_467_407, 3_186_535, 1_708_133]   # census-tour 2.1/2.2
byt_x1 = [11_467_407, 21_672_913 - 11_467_407, 17_563_701, 170_461_048]
assert sum(vis_x1) == m_x1 and sum(byt_x1) == n_x1

# ---------------- prices (pf = 10t_par_fused), ns per unit
pass1_stage_ms = 33.408; pass1_ns = pass1_stage_ms * 1e6 / records_all        # prices.md s3 row pass1 (2.0462)
wire_ms = 8.990; wire_band_w = 0.34623961557927274                              # stage_table.out wiring weights
wire_row_ns = wire_ms * (1 - wire_band_w) * 1e6 / m_x1                           # 0.2212
wire_band_ns = wire_ms * wire_band_w * 1e6 / bands_open_x1                       # 3.760 (band_ns, provisional)
chase_ns = 1.4331                                                                # prices.md s3 chase_or_walk pf
ss_ms = 60.427; w_out, w_long = 0.24, 0.2665267637771752; w_m = 1 - w_out - w_long   # stage_table.out spell_settle
ss_m_ns = ss_ms * w_m * 1e6 / m_x1                                               # 1.1224
ss_long_ns = ss_ms * w_long * 1e6 / long_spells_x1                               # 9.4305
ss_out_ns = ss_ms * w_out * 1e6 / outb_x1                                        # 0.0692
check_ms = 0.134 + 0.025                                                         # rle1 + crc rows pf (stage_table.out)
check_ns = check_ms * 1e6 / outb_x1
# P8 (principal notes P8; CONDITIONAL step price): step in {1.33 = rand_hop_mlp_open_l2 10T (i9p:4961), 1.433 chase stage}
# (principal used 1.15 = the 1T price of the same row; pf is a 10T route), band finish 5.92 (seal floor 10T, i9f),
# F-piece table 7.79 per strip (strip-construction floor 10T, i9f)
step_lo, step_hi = 1.33, 1.4331
step_1t = 1.15
fin_ns = 5.92; fpiece_ns = 7.79

# ---------------- sample shares
rows = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else 'ledger8.jsonl')]
S = lambda key: [sum(r[key][c] for r in rows) for c in range(len(rows[0][key]))]
s_vis = S('visits'); s_byt = S('bytes'); s_rec = S('rec_attr'); s_band = S('band_attr'); s_steps = S('steps_attr')
s_m = sum(r['m'] for r in rows); s_n = sum(r['n'] for r in rows)
s_thin = sum(r['runs_thin'] for r in rows); s_thickrec = sum(r['records_thick'] for r in rows)
s_bands = sum(r['bands'] for r in rows); s_strips = sum(r['runs_thick'] for r in rows)
s_steps_tot = sum(s_steps)
print(f"sample: {len(rows)} blocks {[r['block'] for r in rows]}  n {s_n:,}  m {s_m:,} ({s_m/m_x1:.4f} of x1)  "
      f"thin runs {s_thin:,}  thick records {s_thickrec:,}  P8 bands {s_bands:,}  steps {s_steps_tot:,.0f} = {s_steps_tot/s_m:.4f} m")
print("sample visit shares:", [f"{v/s_m:.4f}" for v in s_vis], " x1 shares:", [f"{v/m_x1:.4f}" for v in vis_x1])

# per-visit intensities per class in the sample, projected on x1 class visits, then normalised to the x1 totals
def project(sample_attr, total_x1):
    per_visit = [sample_attr[c] / s_vis[c] for c in range(4)]
    raw = [per_visit[c] * vis_x1[c] for c in range(4)]
    k = total_x1 / sum(raw) if total_x1 else 1.0
    return [x * k for x in raw], k

rec_c, krec = project(s_rec, thin_runs_x1)
band_c, kband = project(s_band, bands_open_x1)
steps_proj, _ = project(s_steps, 0)
steps_x1_est = sum(steps_proj)
# x1 step total: least-squares fit steps = 0.3343 x put_bytes on 24 blocks (rel-rms 7.6%), x1 put_bytes 32,908,218
STEPS_X1 = 11_000_464
steps_c = [x * STEPS_X1 / steps_x1_est for x in steps_proj]
thick_rec_x1 = records_x1 - thin_runs_x1
print(f"normalisation factors: records {krec:.4f}, bands {kband:.4f}; projected P8 steps x1 {steps_x1_est:,.0f} = "
      f"{steps_x1_est/m_x1:.4f} m (principal 0.553 m)")

def ms(count, ns):
    return count * ns / 1e6

lines = []
ledger = {c: {} for c in CLS + ['thick']}
for c in range(4):
    L = ledger[CLS[c]]
    L['pass1'] = ms(rec_c[c], pass1_ns)
    L['p8_steps_lo'] = ms(steps_c[c], step_lo); L['p8_steps_hi'] = ms(steps_c[c], step_hi)
    L['p8_finish'] = ms(band_c[c], fin_ns)
    L['wire_rows'] = ms(vis_x1[c], wire_row_ns); L['wire_bands'] = ms(band_c[c], wire_band_ns)
    L['chase'] = ms(vis_x1[c], chase_ns)
    L['spell_m'] = ms(vis_x1[c], ss_m_ns)
    L['spell_long'] = ms(long_spells_x1 if c == 3 else 0, ss_long_ns)
    L['spell_bytes'] = ms(byt_x1[c] * outb_x1 / n_x1, ss_out_ns + check_ns)
T = ledger['thick']
T['pass1'] = ms(thick_rec_x1 + (records_all - records_x1), pass1_ns)
T['p8_fpiece'] = ms(strips_x1, fpiece_ns)

keys = ['pass1', 'p8_steps_lo', 'p8_finish', 'p8_fpiece', 'wire_rows', 'wire_bands', 'chase', 'spell_m', 'spell_long', 'spell_bytes']
def tot(L, hi=False):
    s = 0.0
    for k in keys:
        if k == 'p8_steps_lo' and hi:
            s += L.get('p8_steps_hi', 0.0)
        else:
            s += L.get(k, 0.0)
    return s

print("\n| class | visits x1 | bytes x1 | pass1 | P8 steps (1.33-1.433) | P8 band finish | P8 F-piece table | wire rows | wire bands | chase | spell m-part | spell long-part | spell bytes+check | total lo-hi | per visit ns |")
print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
grand_lo = grand_hi = 0.0
for c, name in enumerate(CLS + ['thick']):
    L = ledger[name]
    lo, hi = tot(L), tot(L, True)
    grand_lo += lo; grand_hi += hi
    v = vis_x1[c] if c < 4 else 0; by = byt_x1[c] if c < 4 else 0
    stp = f"{L.get('p8_steps_lo',0):.2f}-{L.get('p8_steps_hi',0):.2f}" if c < 4 else "-"
    pv = f"{lo*1e6/v:.2f}-{hi*1e6/v:.2f}" if v else "-"
    print(f"| {name} | {v:,} | {by:,} | {L.get('pass1',0):.2f} | {stp} | {L.get('p8_finish',0):.2f} | {L.get('p8_fpiece',0):.2f} | "
          f"{L.get('wire_rows',0):.2f} | {L.get('wire_bands',0):.2f} | {L.get('chase',0):.2f} | {L.get('spell_m',0):.2f} | "
          f"{L.get('spell_long',0):.2f} | {L.get('spell_bytes',0):.2f} | {lo:.2f}-{hi:.2f} | {pv} |")
print(f"| **total** | {m_x1:,} | {n_x1:,} | | | | | | | | | | | **{grand_lo:.2f}-{grand_hi:.2f}** | |")

# stage view
st = {k: sum(ledger[c].get(k, 0.0) for c in ledger) for k in keys + ['p8_steps_hi']}
p8_lo = st['p8_steps_lo'] + st['p8_finish'] + st['p8_fpiece']; p8_hi = st['p8_steps_hi'] + st['p8_finish'] + st['p8_fpiece']
print(f"\nstage view x1 ms: pass1 {st['pass1']:.2f}; P8 {p8_lo:.2f}-{p8_hi:.2f} (steps {st['p8_steps_lo']:.2f}-{st['p8_steps_hi']:.2f}, finish "
      f"{st['p8_finish']:.2f}, F-pieces {st['p8_fpiece']:.2f}); wiring {st['wire_rows']+st['wire_bands']:.2f}; chase {st['chase']:.2f}; "
      f"spell+check {st['spell_m']+st['spell_long']+st['spell_bytes']:.2f}")
p8_principal = (14.7e6 * step_1t / 1e6 + 4.9 + 5.9, 14.7e6 * step_hi / 1e6 + 4.9 + 5.9)
print(f"P8 at the principal's own range (1.15-1.433 ns, 14.7M steps): {p8_principal[0]:.1f}-{p8_principal[1]:.1f}")
cap = 119.16; bar_budget = 180.85; open_rto = 188.90
print(f"post-P8 Runs->Output body {grand_lo:.2f}-{grand_hi:.2f} ms vs Open replaced {open_rto} (saving {open_rto-grand_hi:.2f}-{open_rto-grand_lo:.2f}); "
      f"10 GB/s cap {cap}: gap {grand_lo-cap:.2f}-{grand_hi-cap:.2f} ms")
# floors
D1 = 13.85
tour_floor = m_x1 * (0.9326 + 0.2151 + 0.830) / 1e6
print(f"floors: D1 {D1} ms (R1 visit-lower-bound); tour over Open's m at chase+wiring+spelling floors {tour_floor:.2f} ms; "
      f"A1 inline-only tour >= 13.11M visits x 1.978 = 25.92 ms consumption")
for c in range(4):
    L = ledger[CLS[c]]
    print(f"  {CLS[c]}: ledger {tot(L):.2f}-{tot(L,True):.2f} ms = {tot(L)*1e6/vis_x1[c]:.2f}-{tot(L,True)*1e6/vis_x1[c]:.2f} ns/visit, "
          f"{tot(L)*1e6/byt_x1[c]:.3f} ns/B; share of total {tot(L)/grand_lo:.3f}")
json.dump(dict(ledger=ledger, grand=[grand_lo, grand_hi], vis_x1=vis_x1, byt_x1=byt_x1, rec_c=rec_c, band_c=band_c, steps_c=steps_c,
               prices=dict(pass1_ns=pass1_ns, wire_row_ns=wire_row_ns, wire_band_ns=wire_band_ns, chase_ns=chase_ns, ss_m_ns=ss_m_ns,
                           ss_long_ns=ss_long_ns, ss_out_ns=ss_out_ns, check_ns=check_ns, step_lo=step_lo, step_hi=step_hi,
                           fin_ns=fin_ns, fpiece_ns=fpiece_ns)),
          open('ledger.json', 'w'), indent=1)
