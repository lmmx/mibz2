"""RANKING-2 (R4 skeptical ranker): in-situ per-visit spelling price (lambda) from EXISTING i9 counters.

Source: research/cost-map/results/i9-stage-counters.json (pr 3718, v0.5.33, i9-10900K, wikidata-x4, 1T default
build; spelling unfused from settle).  Counts x4 = 4 x block-costs.tsv sums (m 26,567,581; long_spells 1,707,792
x1).  Attribution (labelled inference, not a price row):
  - every bad-speculation cycle belongs to LONG visits (the only data-dependent branch in the shipped loop is
    `len != LONG`, src/open/out_tail_tour.rs:465-520);
  - non-speculative cycles split between short and long visits by instruction share, with I_long instructions
    per long visit (decode + bounds + copy_long_avx2_bl64 on a 99.8 B mean word);
  - 10T scaling by the catalogue 10T/1T ratio of the two spelling rows (word_copy_le16 0.52/0.48, long visit
    9.43/8.685; map/prices.md rows 99-100).
usage: python3 -B i9_lambda.py
"""
import json

D = json.load(open('/home/user/mibz2/research/cost-map/results/i9-stage-counters.json'))
s = D['builds']['default']['1t']['roles']['all']['stages']['spelling']
cyc, ins, brm, wall = s['cycles_med'], s['insns_med'], s['br_misses_med'], s['wall_ms_med']
bad, ret, be, fe = (s[k] / 100 for k in ('bad_spec_pct', 'retiring_pct', 'be_bound_pct', 'fe_bound_pct'))
M4, L4 = 4 * 26_567_581, 4 * 1_707_792
S4 = M4 - L4
f = cyc / (wall * 1e6)                    # GHz
print(f"spelling 1T x4: cycles {cyc / 1e6:.1f}M insns {ins / 1e6:.1f}M wall {wall:.1f} ms -> {f:.2f} GHz; "
      f"IPC {ins / cyc:.2f}; bad-spec {bad:.3f} retiring {ret:.3f} BE {be:.3f} FE {fe:.3f}")
print(f"per visit: {cyc / M4:.2f} cyc, {ins / M4:.1f} insns; mispredicts per long visit {brm / L4:.2f} "
      f"({bad * cyc / brm:.1f} cyc each)")
print(f"H row long visit 8.685 ns 1T = {8.685 * f:.1f} cyc")
sc = (0.52 / 0.48 + 9.43 / 8.685) / 2
for I_long in (30, 40, 60, 80):
    nonspec = (1 - bad) * cyc
    long_ins = L4 * I_long
    short_cyc = nonspec * (ins - long_ins) / ins / S4
    long_cyc = (bad * cyc + nonspec * long_ins / ins) / L4
    lam1 = short_cyc / f
    print(f"  I_long {I_long:3d}: short {short_cyc:.2f} cyc = {lam1:.3f} ns 1T -> lambda10T {lam1 * sc:.3f}; "
          f"long {long_cyc:.1f} cyc = {long_cyc / f:.2f} ns 1T (H row 8.685)")
# variant: half of the bad speculation belongs to short visits (literal/inline transitions)
for I_long in (40, 80):
    nonspec = (1 - bad) * cyc
    long_ins = L4 * I_long
    short_cyc = (nonspec * (ins - long_ins) / ins + 0.5 * bad * cyc) / S4
    print(f"  half bad-spec on short visits, I_long {I_long}: lambda10T {short_cyc / f * sc:.3f}")
# variant: long visits exactly at the H row (stale-split logic: stage minus long minus nothing else)
short_cyc = (cyc - L4 * 8.685 * f) / S4
print(f"  long visit at H row exactly: short {short_cyc:.2f} cyc -> lambda10T {short_cyc / f * sc:.3f}")
# lower bound: short visits retire at the 4-wide limit with I_long = 80 (fewest short instructions)
short_ins = (ins - L4 * 80) / S4
print(f"  floor: short insns {short_ins:.1f}/visit at IPC 4 -> {short_ins / 4:.2f} cyc -> lambda10T "
      f"{short_ins / 4 / f * sc:.3f}")
