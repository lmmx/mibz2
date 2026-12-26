"""RECONCILE--check: independent re-derivation of RECONCILE.md s4 arithmetic, plus the checker's corrections.
Inputs: frozen MODEL prices, spi--check E1 (price-train.txt figures and the line-level dfs2 Cachegrind JSON of the
24-block TRAIN sample), spi-math-basis reader (merge proper), RESCUE s3 replay. No HELD capture is read.
usage: python3 -I ledger_check.py"""
import json
W2 = "/home/user/mibz2/research/uc-intermediate/waves/W2"
CYC, MISP = 0.2048, 3.65
REM, REM_LO, REM_HI = 110.42, 106.22, 131.32
CON, CON_LO, CON_HI = 23.57, 18.29, 35.55
BAR, MARGIN = 9.80, 1.3
R, E = 15.549, 28.583                        # runs, forward events x1 (M)

def chk(c):  return REM - MARGIN * (CON + c)
def one(c):  return REM - CON - c
def show(label, c):
    print(f"{label:<92s} ctor {c:8.2f}  1.0x {one(c):8.2f}  checked {chk(c):8.2f}  {'CLOSED' if chk(c) < BAR else 'NOT closed'} at the bar")

print("== (a) re-derivation of RECONCILE s4 (independent code)")
line = (REM - BAR) / MARGIN - CON
print(f"admission line {line:.2f} (1.0x {REM - CON - BAR:.2f}); free ceiling checked {REM - MARGIN * CON:.2f} (ceiling only)")
terms = {"front": (3.10, 0.0, 7.10), "merge3": (63.80, 44.41, 94.13), "roots": (0.42, 0.42, 0.84),
         "dfs2": (316.39, 173.21, 438.44), "dict": (0.92, 0.35, 3.67), "meta": (0.86, 0.43, 1.73),
         "wiring": (1.05, 0.0, 2.10), "cap": (6.62, 0.83, 9.93)}
c, lo, hi = (sum(t[i] for t in terms.values()) for i in range(3))
print(f"B1 guarded {c:.2f} [{lo:.2f}, {hi:.2f}]; checked {chk(c):.2f} [{REM_LO - MARGIN * (CON_HI + hi):.2f}, {REM_HI - CON_LO - lo:.2f}]; 1.0x {one(c):.2f}")
mp = 29.82
show("B1 with merge proper (fragment price, sensitivity)", c - 63.80 + mp)
for lbl, x in (("K-iii", 552.8), ("chain collapse all-in", 181.80), ("chain-collapse floor + head issue", 85.14),
               ("1->1 contraction cheapest-term composite", 113.1), ("out_deg==1 core composite", 106.5),
               ("BCSC complete", 1939.4), ("WordIET elimination alone (lo)", 105.0)):
    show(lbl, x)

print("\n== (a) RECONCILE LB2-LB7 as stated")
iss_avg = 73.6 / 4 * CYC
fixed_nofront, guard_lo = 0.42 + 0.92 + 0.86 + 1.05, 0.83
show(f"LB3: r x dfs2 AVERAGE issue {iss_avg:.3f} ns + fixed(no front) + guard, merge free", R * iss_avg + fixed_nofront + guard_lo)
show("LB4: LB3 + merge proper", R * iss_avg + fixed_nofront + guard_lo + mp)
show("LB7 at r: chase hop 1.10 + merge proper + fixed 6.35 + guard", R * 1.10 + mp + 6.35 + guard_lo)

print("\n== (a)/(c) dfs2 event types, from spi--check line-level E1 (24 TRAIN blocks, LL 256 KiB)")
d = json.load(open(f"{W2}/spi--check/out/e1/split24.262144.dfs2-lines.json"))
rows = [json.loads(l) for l in open(f"{W2}/spi--check/out/e1/split24.262144.stdout") if l.startswith("{")]
cs, ev = sum(r["chain_steps"] for r in rows), sum(r["events"] for r in rows)
chain_lines = [x for x in d if x["file"] == "main.rs" and (1136 <= x["line"] <= 1153 or x["line"] == 41)]  # fk dfs2 chain loop + atc! load
stats = sum(x["Ir"] for x in chain_lines if x["line"] in (1148, 1149, 1150))  # covered/events/chain counters
ir_tot, ir_ch = sum(x["Ir"] for x in d), sum(x["Ir"] for x in chain_lines)
ch_ir = (ir_ch - stats) / cs
ch_bcm, ch_d1, ch_l2 = (sum(x[k] for x in chain_lines) / cs for k in ("Bcm", "D1mr", "DLmr"))
print(f"events {ev}, chain steps {cs} ({cs/ev:.3f} of events); dfs2 Ir/event {ir_tot/ev:.2f} (incl. 2.64 stats)")
print(f"chain step: {ch_ir:.2f} Ir (stats removed), {ch_bcm:.3f} Bcm, {ch_d1:.3f} D1mr, {ch_l2:.3f} L2mr; non-chain event {(ir_tot-ir_ch)/(ev-cs):.1f} Ir")
iss_ch = ch_ir / 4 * CYC
print(f"chain-step issue {iss_ch:.3f} ns (dfs2 average {iss_avg:.3f}); chain-step mispredict {ch_bcm*MISP:.3f} ns")
show("LB3' r x chain-step issue + fixed(no front) + guard, merge free", R * iss_ch + fixed_nofront + guard_lo)
show("LB4' LB3' + merge proper (branchy, measured)", R * iss_ch + fixed_nofront + guard_lo + mp)
show("LB4' with a 22-Ir 0-mispredict merge (17.51, unmeasured)", R * iss_ch + fixed_nofront + guard_lo + 17.51)
show("LB4' + RESCUE pooled walk memory 0.589 ns an event at r", R * (iss_ch + 0.589) + fixed_nofront + guard_lo + mp)
show("LB4' + per-block-minimum memory 0.229 x 1.87 = 0.428 ns at r", R * (iss_ch + 0.229 * 1.87) + fixed_nofront + guard_lo + mp)
show("LB4' + chain-step measured mispredicts at r", R * (iss_ch + ch_bcm * MISP) + fixed_nofront + guard_lo + mp)
show("same with a 22-Ir merge and pooled memory", R * (iss_ch + 0.589) + fixed_nofront + guard_lo + 17.51)
for m, lbl in ((0.0, "merge free"), (17.51, "22-Ir merge"), (mp, "merge proper")):
    room = line - fixed_nofront - guard_lo - m
    print(f"  issue-only per-event Ir that breaks the bar at r events ({lbl}): < {room / R / CYC * 4:.1f} Ir")

print("\n== R1 walk budget (front included, 6.35 fixed)")
for m, lbl in ((17.51, "22-Ir 0-mispredict merge (R1's own merge clause)"), (mp, "measured branchy merge proper"), (63.80, "merge3")):
    b = line - 6.35 - guard_lo - m
    print(f"  {lbl:<50s} walk budget {b/E:6.3f} ns at 1.838 r, {b/R:6.3f} at r (1.0x {(REM - CON - BAR - 6.35 - guard_lo - m)/E:.3f})")

print("\n== W2 condition (3) '0.13 r' reconstructions (11.3 ns an event already includes the 0.232 ns CAP guard)")
for lbl, b in (("stated terms (53.83 - 6.35 - 17.51 - 0.83)", line - 6.35 - 17.51 - 0.83),
               ("guard not subtracted (inside 11.3)", line - 6.35 - 17.51),
               ("fixed terms twice", line - 2 * 6.35 - 17.51 - 0.83),
               ("full CAP guard 6.62 subtracted again", line - 6.35 - 17.51 - 6.62)):
    print(f"  {lbl:<45s} {b/11.3/R:.3f} r")

print("\n== s4 whole-cliff ceiling (MODEL s4: 963.5 MB x4 write misses, ~3 cycles a line, plus equal refetch reads)")
lines = 963.5e6 / 4 / 64
print(f"  writes {lines*3*CYC*1e-6:.2f} ms x1; with refetch reads {2*lines*3*CYC*1e-6:.2f}")

print("\n== chain-step all-in at spi--check s2 conventions (chain loads at MLP 1: L2 hit 2.87, L3 hit 14.0, DRAM 87.8)")
d3 = json.load(open(f"{W2}/spi--check/out/e1/split24.2097152.dfs2-lines.json"))
l3 = sum(x["DLmr"] for x in d3 if x["file"] == "main.rs" and (1136 <= x["line"] <= 1153 or x["line"] == 41)) / cs
mem = (ch_d1 - ch_l2) * 2.87 + (ch_l2 - l3) * 14.0 + l3 * 87.8
allin = iss_ch + ch_bcm * MISP + mem
print(f"  chain step: L3mr {l3:.4f}; memory {mem:.2f} ns; all-in {allin:.2f} ns (dfs2 average 11.07)")
print(f"  LB5 at the cheapest measured ALL-IN event type: r x {min(allin, 11.07):.2f} = {R*min(allin, 11.07):.2f} ms x1 (walk alone) vs line 53.83")
