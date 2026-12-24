#!/usr/bin/env python3
"""R4 check of simd-realisation: re-price P8-SIMD (K-T) against the right budget with P9 realisation applied.

Sources (no new prices):
- Budgets: Strips->Bands stale 39.79 (replaced 47.84, map/prices.md s2) and the V6 budget 35.28 (replaced 43.33;
  rounds/R2/RANKING-2.md K2: shipped V6b step elim_step_l2_v6 4.5 ns i9p:5012-5019; principal P10.3 uses it).
- Walk: rand_hop_mlp_open_l2 1.33 (i9p:4961; the candidate's S1/F); candidate M 1.77 / R 1.99 (static);
  P9.3 realised exact AVX2 walk16 2.82-2.88 ns/lookup (VM), which P9.3 directs to use as THE realised price
  ("not one MLP hop"; RANKING-2 K5 applies it to the tower the same way).
- Drain: candidate's own split2.py scheduler re-run on 8 FRESH blocks (cand_split2_fresh8.txt).
- Fixed costs: the candidate's tiers (price.txt), and the principal's VM measurements (P10.2, P10.4), paired to
  the i9 with Open's replaced stages: VM 236 us/blk (0.549 C0, P10) <-> 43.33 ms (V6) or 47.84 ms (stale).
x1 counts: P9 native and R2 (lookups 12,072,613; literal 458,991; bands 827,858)."""
LOOK, LIT, BANDS = 12_072_613, 458_991, 827_858
LS = LOOK - LIT
BUD = {"V6": (35.28, 43.33), "stale": (39.79, 47.84)}
BAR = 8.05
OPEN_VM = 236.0                                   # us/blk, Open's arena+elimination+seal on the VM (P10)
NBLK = 233


def vm_to_i9(us_blk, budget):                     # paired ratio: candidate share of Open's VM time x Open i9 ms
    return us_blk / OPEN_VM * BUD[budget][1]


WALK = {"S1 one MLP hop 1.33 (cand F)": 1.33, "cand M 1.77": 1.77, "cand R 1.99": 1.99,
        "P9.3 realised 2.85": 2.85}
# fresh-block drain (candidate's scheduler, my blocks): config-matched to the candidate's tiers
DRAIN = {"F": ("G1 W2 X=256", 0.070, 0.016), "M": ("G2 W2 X=128", 0.111, 0.052), "R": ("G1 W1 X=64", 0.136, 0.177),
         "W1-16": ("G2 W1 X=64", 0.268, 0.294)}
SEEDS_FRESH = {"F": 781, "M": 2434, "R": 7178}    # per 8 fresh blocks (X = 256 / 128 / 64)
SC = NBLK / 8


def fixed_sets():
    out = {}
    out["cand F"] = 29.85 - LS * 1.33 * 1.016 / 1e6
    out["cand M"] = 40.15 - LS * 1.77 * 1.052 / 1e6
    out["cand R"] = 57.41 - LS * 1.99 * 1.177 / 1e6
    small = 0.84 + SEEDS_FRESH["M"] * SC * 3.68 / 1e6 + 0.28 + 0.31          # comp-start, seeds, margins, byte log
    for bud in ("V6", "stale"):
        rec = vm_to_i9(17, bud)                   # word copies + 5 band-record stores, P10.2 (measured)
        ctl = vm_to_i9(12 + 24, bud)              # literal path 12 + non-literal band control 24, P10.4 (measured, scalar)
        cur_lo, cur_hi = vm_to_i9(39 + 30 + 15, bud), vm_to_i9(39 + 30 + 35, bud)   # pieces + Mv32 measured, balancing est.
        opt_lo, opt_hi = vm_to_i9(20, bud), vm_to_i9(30, bud)                       # P10.4 lever (b), unbuilt
        out[f"measured-current [{bud}]"] = (cur_lo + rec + ctl + small, cur_hi + rec + ctl + small)
        out[f"measured-optimised [{bud}]"] = (opt_lo + rec + ctl + small, opt_hi + rec + ctl + small)
    return out


def main():
    F = fixed_sets()
    print(f"lane-steps x1 {LS:,} (lookups {LOOK:,} - literal {LIT:,}); bands {BANDS:,}")
    print("fixed-cost sets (ms x1):")
    for k, v in F.items():
        print(f"  {k:<30} {v if isinstance(v, float) else v}")
    print("\n1) Candidate's own tiers against the V6 budget 35.28 (replaced 43.33):")
    for t, tot in (("F", 29.85), ("M", 40.15), ("R", 57.41)):
        print(f"  tier {t}: {tot:6.2f} ms  margin {35.28 - tot:+6.2f}  saving {(43.33 - tot) / BAR:+.2f} bars"
              f"  (stale: margin {39.79 - tot:+6.2f}, {(47.84 - tot) / BAR:+.2f} bars)")
    print("\n2) Fresh-block drain on the candidate's tiers (same walk prices):")
    for t, tot, s in (("F", 29.85, 1.33), ("M", 40.15, 1.77), ("R", 57.41, 1.99)):
        cfg, dn, do = DRAIN[t]
        nt = tot + LS * s * (dn - do) / 1e6
        print(f"  tier {t} [{cfg}] drain {do:+.3f} -> {dn:+.3f}: {nt:6.2f} ms; V6 margin {35.28 - nt:+6.2f} ({(43.33 - nt) / BAR:+.2f} bars)")
    print("\n3) Walk price x fixed set, fresh config-matched drain (M config +0.111 unless noted), V6 budget:")
    rows = []
    for wn, s in WALK.items():
        for fk in ("cand F", "cand M", "measured-optimised [V6]", "measured-current [V6]"):
            fv = F[fk]
            lo, hi = (fv, fv) if isinstance(fv, float) else fv
            dr = DRAIN["F"][1] if fk == "cand F" else DRAIN["M"][1]
            walk = LS * s * (1 + dr) / 1e6
            rows.append((wn, fk, walk + lo, walk + hi))
            print(f"  walk {wn:<28} fixed {fk:<26} total {walk + lo:6.2f}-{walk + hi:6.2f}  V6 margin"
                  f" {35.28 - walk - hi:+6.2f}..{35.28 - walk - lo:+6.2f}  saving {(43.33 - walk - hi) / BAR:+.2f}..{(43.33 - walk - lo) / BAR:+.2f} bars")
    print("\n4) Break-even walk price (ns per lane-step) at V6 35.28 and stale 39.79:")
    for fk in ("cand F", "cand M", "cand R", "measured-optimised [V6]", "measured-current [V6]"):
        fv = F[fk]
        lo, hi = (fv, fv) if isinstance(fv, float) else fv
        dr = DRAIN["F"][1] if fk == "cand F" else DRAIN["R"][1] if fk == "cand R" else DRAIN["M"][1]
        be = [(35.28 - x) * 1e6 / (LS * (1 + dr)) for x in (hi, lo)]
        fs = F[fk.replace("V6", "stale")] if "V6" in fk else fv
        slo, shi = (fs, fs) if isinstance(fs, float) else fs
        bs = [(39.79 - x) * 1e6 / (LS * (1 + dr)) for x in (shi, slo)]
        print(f"  {fk:<26} fixed {lo:5.2f}-{hi:5.2f}: V6 {be[0]:+.2f}..{be[1]:+.2f} ns; stale {bs[0]:+.2f}..{bs[1]:+.2f} ns"
              f"  (P9.3 realised 2.85; MLP row 1.33)")
    print("\n5) VM paired-ratio check (reject-only). Criterion: candidate VM all-in <= budget/replaced x Open VM:")
    for bud, (b, rep) in BUD.items():
        print(f"  {bud}: <= {b / rep:.4f} x {OPEN_VM:.0f} = {b / rep * OPEN_VM:.1f} us/blk")
    meas = 146 + 39 + 17
    print(f"  walk16-form measured subset: floor 146-149 (P9.3) + pieces 39 + records/words 17 = {meas}-{meas + 3} us/blk"
          f" = {meas / OPEN_VM:.3f}-{(meas + 3) / OPEN_VM:.3f} x Open (236); vs Open 262 (most favourable P10 session) {meas / 262:.3f}")
    for extra, lab in ((15, "+ balancing 15 (lowest estimate)"), (34, "+ serial refill 34 (P10.2 +8 ms est.)"),
                       (0.07 * 147, "+ fresh drain 7% of the floor")):
        print(f"    {lab:<40}: {(meas + extra) / OPEN_VM:.3f} x Open -> V6 {vm_to_i9(meas + extra, 'V6'):.2f} ms"
              f" (vs 35.28), stale {vm_to_i9(meas + extra, 'stale'):.2f} (vs 39.79)")
    allin = meas + 15 + 34 + 0.07 * 147
    print(f"    all three: {allin:.0f} us/blk = {allin / OPEN_VM:.3f} x Open -> V6 {vm_to_i9(allin, 'V6'):.2f} ms, stale {vm_to_i9(allin, 'stale'):.2f} ms")
    print(f"  candidate's pairing 50-65 / 48-70 ms (cross-session) = 0.71-1.35; P10 paired Open 55-61 ms gives"
          f" {50 / 61:.2f}-{65 / 55:.2f} -> V6 {50 / 61 * 43.33:.1f}-{65 / 55 * 43.33:.1f} ms, stale {50 / 61 * 47.84:.1f}-{65 / 55 * 47.84:.1f}")
    # R2 / R1 quick re-evaluation
    print("\n6) R2 tower realisations vs V6 35.28: Tier B 33.86 (A1-A4) +1.42; scalar M 40.07 -4.79; scalar R 46.27 -10.99;"
          " K-R2 static 36.93 -1.65; K-R2 x1.6 48.45 -13.17.")
    ev = 6_040_140
    for s, lab in ((2.85, "P9.3 realised SIMD event"), (7.9 * 43.33 / 55.0, "P9 scalar floor2 7.9 ns VM, paired V6")):
        tot = 12.21 + 1.45 + ev * s / 1e6
        print(f"  events at {s:.2f} ns ({lab}) + setup 12.21 + bands 1.45 = {tot:.2f} ms (V6 margin {35.28 - tot:+.2f}),"
              f" before pushes/search/mispredicts")
    walked = 26_567_581 * (1 - 0.262)
    for f in (1.0, 1.7, 2.0):
        ct = 7 * f / (4 * 17.8 / 3.65)
        print(f"  R1 lazy claim: 7 uops x {f} realisation = {ct:.3f} ns/walked step exposed; hiding needed hot"
              f" {max(0, (ct - 0.276) / ct):.0%}, DRAM {max(0, (ct - 0.130) / ct):.0%}; exposed cost {walked * ct / 1e6:.2f} ms vs margins 5.41/2.54")


if __name__ == "__main__":
    main()
