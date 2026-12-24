"""R3 RANKING-1 independent arithmetic (x1 ms, pf/10T prices).  Prices: map/prices.md s2-s4 rows as cited, or the
R3 forward-band-sim check's Tier B rows (rounds/R3/checks/forward-band-sim/price_check.txt), which cite i9p lines.
Inputs: limit_sweep.jsonl (FT + Open replay at LIMIT 4/8/12/16, 8 fresh blocks), wide_mass.jsonl (thin-run width
classes, twins; 8 fresh blocks).  usage: python3 arith.py > arith.out
"""
import json

M_X1 = 26_567_581          # visits x1 (block-costs.tsv sum; prices.md s1)
BAR = 8.05                 # pf bar (prices.md s2)
ms = lambda cnt, ns: cnt * ns / 1e6  # noqa: E731

print("== 1. FT (R3 forward-band-sim) tiers, Strips->Bands, replaced 47.84 / budget 39.79 (holes-output.txt:196)")
EV = 3_204_281 + 121_763   # kernel events + lane drain (R3 check Tier B)
FIX_B = 39.34 - ms(EV, 6.19)
print(f"  Tier B fixed part {FIX_B:.2f} ms; events+drain {EV:,}")
M3 = 3.096 + 0.662 - 0.73  # Pass-1 one-sweep F-piece emission (R3 pass1-without-arena M3, CONDITIONAL) replaces
#                            the radix bucket pass (radix_pass_8b 4.1 x 755,021) + F-piece records (0.52 x 1.27M)
rows = []
for label, fix in (("B", FIX_B), ("B-seq", FIX_B - 1.12), ("B+M3", FIX_B - M3), ("B-seq+M3", FIX_B - 1.12 - M3)):
    for e in (2.85, 4.50, 6.19, 7.90):
        tot = fix + ms(EV, e)
        rows.append((label, e, tot))
    be = (39.79 - fix) / EV * 1e6
    be6 = (35.28 - fix) / EV * 1e6
    t = fix + ms(EV, 6.19)
    print(f"  {label:9s} @A-ev 6.19: {t:6.2f} ms, saving vs 47.84 {47.84 - t:5.2f} ({(47.84 - t) / BAR:.2f} bar), "
          f"break-even event {be:.2f} ns (V6 budget 35.28: {be6:.2f} ns)")
print("  event-price ladder (ms): " + "; ".join(f"{l}@{e}={t:.2f}" for l, e, t in rows))
print(f"  M3 credit {M3:.2f} ms (CONDITIONAL: per-byte segments in F order, directory as FT's idx6)")
v6 = 47.84 - ms(2_668_970, 6.19 - 4.50)
print(f"  V6 repricing (R2 RANKING-2 K2): Open replaced {v6:.2f}, budget {v6 - BAR:.2f}")
for label, fix in (("B", FIX_B), ("B-seq+M3", FIX_B - 1.12 - M3)):
    own = fix + ms(EV, 6.19)
    cons = fix + ms(EV, 4.50)
    print(f"  {label:9s} vs V6: FT at its own A-ev {own:.2f} (margin {v6 - BAR - own:+.2f}); FT with a V6-like event "
          f"4.50 {cons:.2f} (margin {v6 - BAR - cons:+.2f})")
print(f"  Open at floors (prices.md s3): {ms(755_021, 7.79) + ms(2_668_970, 5.33) + ms(827_858, 5.92):.2f} ms; "
      f"FT at 2.85 ns/event with B-seq+M3 fixed: {FIX_B - 1.12 - M3 + ms(EV, 2.85):.2f}")

print("\n== 2. LIMIT knee under FT (does a cheaper constructor move it?)  sample -> x1 by m(16)")
S = [json.loads(x) for x in open("limit_sweep.jsonl")]
agg = {}
for d in S:
    a = agg.setdefault(d["limit"], dict(m=0, strips=0, pieces=0, events=0, pushes=0, bands=0, inline=0, long_bands=0,
                                        long_bytes=0, long_visits=0, rigid=0, open_steps=0, lit_visits=0, blocks=0))
    for k in ("m", "strips", "pieces", "events", "pushes", "bands", "long_bands", "long_bytes", "long_visits", "rigid",
              "open_steps", "lit_visits"):
        a[k] += d[k]
    a["inline"] += d["inline_bands"]
    a["blocks"] += 1
k = M_X1 / agg[16]["m"]
print(f"  blocks {sorted({d['block'] for d in S})}; all FT==Open, text==T, CRC: "
      f"{all(d['equal_open'] and d['text_eq_T'] and d['crc_ok'] for d in S)}; x1 factor {k:.2f}")
print(f"  x1 at 16 (sanity): strips {agg[16]['strips'] * k:,.0f} (755,021), events {agg[16]['events'] * k:,.0f} "
      f"(3,204,281), bands {agg[16]['bands'] * k:,.0f} (827,858), steps {agg[16]['open_steps'] * k:,.0f} (2,668,970)")
for lim in (4, 8, 12, 16):
    a = agg[lim]
    print(f"  LIMIT {lim:2d}: m {a['m'] * k / 1e6:6.2f}M  strips {a['strips'] * k / 1e6:5.2f}M  events {a['events'] * k / 1e6:5.2f}M "
          f"steps {a['open_steps'] * k / 1e6:5.2f}M  FT/Open {a['events'] / a['open_steps']:.3f}  bands {a['bands'] * k / 1e6:5.2f}M "
          f"long visits {a['long_visits'] * k / 1e6:5.2f}M  events per removed visit vs 16: "
          + (f"{(a['events'] - agg[16]['events']) / (agg[16]['m'] - a['m']):.3f}" if lim != 16 else "-"))


def ft_cost(a, e, seq=True):
    """FT Tier B rows per unit (R3 check price_check.txt), x1 ms for aggregate a (sample units x k)."""
    c = 0.0
    c += ms(a["strips"] * k, 4.1 + (0.52 if seq else 2.0) + 0.52)       # radix 8b, rigid test, roots
    c += ms(a["pieces"] * k, 0.52 + 0.52 + 0.40)                         # records, idx6 fill, idx6 overflow share
    c += ms(a["rigid"] * k, 5.10)                                        # memo (2.955 ms / 579,899 rigid at 16)
    c += ms(a["events"] * k * 1.038, e) + ms(a["events"] * k, 0.52)       # events + drain, chain pushes
    c += ms((a["bands"] + a["pushes"]) * k, 3.65)                        # band-end + split mispredicts
    c += ms((a["bands"] + a["inline"]) * k, 0.52)                        # band records + inline16
    c += ms(a["bands"] * k, 0.67 + 1.19) + ms(a["m"] * k / 64, 0.296)    # seal-order interface
    c += ms(a["long_bands"] * k, 0.67 + 0.918) + ms(a["long_bytes"] * k, 0.062 + 0.017)
    return c


def visit_side(a, lam):
    """per-m and per-band terms that change with the retained set (prices.md s3 weights)."""
    c = ms(a["m"] * k, 1.433 + 0.2212 + lam)          # chase_or_walk pf 1.433; wire row 0.2212; spell m-share lam
    c += ms(a["bands"] * k, 3.76)                     # wiring band_ns 3.76
    c += ms(a["long_visits"] * k, 9.45)               # long spell weight 0.267 x 60.43 / 1.708M (plan.py)
    c += ms(a["strips"] * k, 12.1 - 0.86)            # pass1_thick_strip 12.1 - pass1_thin_run 0.86 (i9p:5167-5174)
    return c


print("  net saving vs LIMIT 16 (ms x1; + = saving), FT B-seq rows, lam = spell m-share (0.52 le16 / 1.121 stale):")
for e in (0.0, 2.85, 6.19):
    for lam in (0.52, 1.121):
        base = ft_cost(agg[16], e) + visit_side(agg[16], lam)
        cells = []
        for lim in (4, 8, 12):
            tot = ft_cost(agg[lim], e) + visit_side(agg[lim], lam)
            cells.append(f"L{lim} {base - tot:+7.2f}")
        print(f"    event {e:4.2f} ns, lam {lam:5.3f}: " + "  ".join(cells))
# Pass-1 strip price sensitivity: what per-strip Pass-1 increment would make LIMIT 8 clear the bar at free events
for lam in (0.52, 1.121):
    a, b0 = agg[8], agg[16]
    dstr = (a["strips"] - b0["strips"]) * k
    base = ft_cost(b0, 0.0) + visit_side(b0, lam)
    tot = ft_cost(a, 0.0) + visit_side(a, lam) - ms(dstr, 12.1 - 0.86)
    need = (base - tot - BAR) / dstr * 1e6
    print(f"    free events, lam {lam}: LIMIT 8 clears the bar only if a narrow strip costs <= {need:.2f} ns more than a"
          f" thin run in Pass 1 (cited increment 11.24)")

print("\n== 3. Visit-contraction union (M2, RIF, C-thin, lazy claims act on wide thin runs)")
W = [json.loads(x) for x in open("wide_mass.jsonl")]
mw = sum(d["m"] for d in W)
kk = M_X1 / mw
f = lambda key: sum(d[key] for d in W) / mw  # noqa: E731
print(f"  blocks {[d['block'] for d in W]}, m {mw:,}; rows in thin runs w=1 {f('rows_w1_1'):.3f}, w2-5 {f('rows_w2_5'):.3f},"
      f" w6-7 {f('rows_w6_7'):.3f}, w8-16 {f('rows_w8_16'):.3f}")
print(f"  twins (oracle, parallel paths) {f('twins'):.3f} m; literal visits {f('literal'):.3f} m; long {f('long_visits'):.4f} m")
w6 = f("rows_w6_7") + f("rows_w8_16")
print(f"  rows in runs w>=6: {w6:.3f} m; RIF static6 removes 0.301 m (its 12 blocks); M2 removes rows of w 8-16 "
      f"({f('rows_w8_16'):.3f} m here, 0.266 claimed); overlap >= {0.301 + f('rows_w8_16') - w6:.3f} m")
for lab, frac in (("w>=6 rows", w6), ("all twins", f("twins"))):
    for pv, plab in ((2.80, "RIF reuse-adjusted 2.80"), (1.763, "floor 0.933+0.830")):
        print(f"  gross ceiling {lab}: {frac * M_X1 / 1e6:.2f}M visits x {plab} = {ms(frac * M_X1, pv):.1f} ms (free construction)")

print("\n== 4. Composition of compatible survivors (plausible central, x1 ms)")
ft_cur = 47.84 - (FIX_B - 1.12 - M3 + ms(EV, 6.19))
ft_v6 = 43.33 - (FIX_B - 1.12 - M3 + ms(EV, 6.19))
# literal-streaks removes literal rows of thin runs with w >= 2 (R1 literal-streaks: 12.1M candidates), which overlap the
# V-wide rows (literal visits in w >= 6 runs here: see wide_mass) -> not added; take the V-wide maximum (RIF / C-thin 6.5)
vwide = 6.5
lw6 = f("literal_w6_7") + f("literal_w8_16")
print(f"  literal visits inside w>=6 runs: {lw6:.3f} m (shared by literal-streaks and the V-wide members) -> V-lit not added")
for lab, ftv in (("0.5.35 table", ft_cur), ("V6 budget", ft_v6)):
    tot = ftv + vwide
    print(f"  {lab:12s}: FT B-seq+M3 {ftv:5.2f} + V-wide max {vwide:.1f} = {tot:5.2f} ms = {tot / BAR:.2f} bars = "
          f"{100 * tot / 69.74:.0f}% of 69.74; gap {69.74 - tot:.1f} ms")
