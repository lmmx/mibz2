#!/usr/bin/env python3
"""wire_alias_relief.py (paid-inversion-climb): the cross-stage relief W2 (`AliasedLinks`) leaves uncredited,
screened with E1's shared-L3 occupancy model. MODEL, not measurement: evidence class UNKNOWN.

Question: W2 makes the Links tail reuse lines the same block already touched, so each worker's distinct
scratch shrinks by the overlap dW. In E1's model (synth/C/b-seed-sys-output-l3-evict.md section 3,
scripts/l3evict_sim.py) the shipped arm's induced traffic falls faster than the footprint near the calibrated W
(the output below shows 1.9-2.5 KB of reads for each KB of footprint), because a smaller W shortens every
scratch line's reuse distance (10 W + output + input + tapes against a 20.97 MB L3). So the relief may exceed
the overlap's own lines. Could it lift W2 over the 10.58 ms bar? (The E1 check found this steepness has no
out-of-sample support: synth/C/b-seed-sys-output-l3-evict--1--check.md:167-178.)

Method: for each policy, the shipped arm at the policy's calibrated W (l3evict_price.json) and at W - dW, with
dW the mean overlap a block of each exact variant on the 233 x1 blocks (wire_alias_check.py part C; the arena
overlap counts too). Three seeds a point. The model's removed reads beyond dW are "cliff" lines: lines of
other scratch that now survive in L3.

Price (generous ceiling, UNKNOWN): the variant's direct ceiling (wire_alias_check.py part D: covered share of
wiring's 7.63 ms backend excess) plus the cliff lines at the average stall a non-wiring induced line costs,
E1's non-wiring route excess (mtf 7.37 + pass1 15.85 + induction 23.96 + chase 22.83 ms x4 = 17.50 ms x1)
over the non-wiring induced read lines (E1: 4.67 M induced read lines x1, less the 1.02 M lines of the true
Links tail). Every cliff line is credited as a removed DRAM round trip at that average.

Cross-check (UNKNOWN by transfer, measured inputs): the only in-situ price for capacity traffic in the record,
L194's res:2/res:0 pair, 1.8 to 9.0 ms x1 per B/B (geometric mean 4.05; E1 check section 4.4,
synth/C/b-seed-sys-output-l3-evict--1--check.md:178-195), applied to the removed traffic in B/B: the overlap's
own round trip (2 dW a block) and the model's whole removal.

Held-out scaling (PRICED counts, UNKNOWN stall): covered bytes per output byte on the 8 distinct captures against
the 233 x1 blocks, at each variant's x1 X.

    python3 wire_alias_relief.py          # about three minutes
"""
import contextlib
import io
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from l3evict_sim import run  # noqa: E402
import wire_alias_check as C  # noqa: E402

CAL = json.loads((HERE / "out/l3evict_price.json").read_text())["calibration"]["policies"]
POLICIES = ["LRU", "QLRU-A", "SRRIP"]
SEEDS = (1, 2, 3)
EXCESS_WIRE = 7.63                                   # ms x1, wiring backend direct - stream (part D)
NONWIRE_MS = (7.37 + 15.85 + 23.96 + 22.83) / 4      # E1 route excess without wiring, ms x1
READ_LINES_X1 = 4.67e6                               # E1 induced read lines x1
L194 = (1.8, 4.05, 9.0)                              # ms x1 per B/B: low, geometric mean, high
N_X1 = 209_697_662


def induced(policy, W):
    r = w = 0.0
    for s in SEEDS:
        a = run(policy, int(W), False, seed=s)
        r += a["induced_read_KB_block"]
        w += a["induced_write_KB_block"]
    return r / len(SEEDS), w / len(SEEDS)


def main():
    pop = C.population_rows()
    tail_pop = sum(max(0, r["links"] - r["hot_true"]) for r in pop)
    tail_lines = tail_pop / 64
    per_line_ns = NONWIRE_MS * 1e6 / (READ_LINES_X1 - tail_lines)
    print(f"true Links tail x1 {tail_pop/1e6:.1f} MB = {tail_lines/1e6:.2f} M lines; non-wiring induced read lines"
          f" {(READ_LINES_X1 - tail_lines)/1e6:.2f} M; average stall a non-wiring line {per_line_ns:.2f} ns"
          f" ({NONWIRE_MS:.2f} ms x1)")
    variants = {}
    for name, dead in C.VARIANTS.items():
        if name.startswith("V0"):
            X = C.X_STATED
        else:
            X = max(C.GRID, key=lambda x: C.cover(pop, dead, x)[0])
        cov, arena, _ = C.cover(pop, dead, X)
        dW = (cov + arena) * tail_pop / len(pop)          # bytes a block that stop being separate lines
        variants[name] = dict(X=X, cov=cov, arena=arena, dW=dW, direct=(cov + arena) * EXCESS_WIRE)
    with contextlib.redirect_stdout(io.StringIO()):
        caps = C.capture_rows()
    dev = [r for r in caps if r["tag"].startswith("dev")]
    print("held-out scaling: covered bytes per output byte, 8 distinct captures against the 233 x1 blocks")
    for name, v in variants.items():
        d = C.VARIANTS[name]
        cov_dev = sum(C.overlap(v["X"], v["X"] + d(r), 16 * r["ns"], r["links"]) for r in dev)
        per_dev = cov_dev / sum(r["n"] for r in dev)
        per_x1 = v["dW"] * len(pop) / N_X1
        bb = 2 * per_x1
        print(f"   {name:52s} x1 {per_x1:.4f} B/B covered (round trip {bb:.3f} B/B -> L194 {L194[0]*bb:.2f} /"
              f" {L194[1]*bb:.2f} / {L194[2]*bb:.2f} ms x1); distinct {per_dev:.4f} B/B = {per_dev/per_x1:.2f}x x1")
    print()
    base = {p: induced(p, CAL[p]["W_KB"] * 1000) for p in POLICIES}
    for p in POLICIES:
        print(f"{p:6s} calibrated W {CAL[p]['W_KB']} KB: shipped induced R/W {base[p][0]:7.1f} / {base[p][1]:7.1f}"
              f" KB a block (3 seeds)")
    print()
    for name, v in variants.items():
        print(f"{name}: dW = {v['dW']/1e3:.1f} KB a block (X {v['X']//1024} KiB); direct ceiling {v['direct']:.2f}")
        for p in POLICIES:
            W = CAL[p]["W_KB"] * 1000
            r1, w1 = induced(p, W - v["dW"])
            r0, w0 = base[p]
            removed_r = r0 - r1
            cliff = max(0.0, removed_r - v["dW"] / 1e3)
            cliff_lines_x1 = cliff * 1e3 * 233 / 64
            extra = cliff_lines_x1 * per_line_ns / 1e6
            share = (r0 + w0 - r1 - w1) / (r0 + w0)
            bb = (r0 + w0 - r1 - w1) * 1e3 * 233 / N_X1
            print(f"   {p:6s} W {W/1e3:6.0f} -> {(W - v['dW'])/1e3:6.0f} KB: induced R/W {r1:7.1f} / {w1:7.1f};"
                  f" removed reads {removed_r:6.1f} KB (overlap {v['dW']/1e3:5.1f}, cliff {cliff:6.1f});"
                  f" removed share of induced traffic {share:.3f}; generous ceiling {v['direct']:.2f} + {extra:.2f}"
                  f" = {v['direct'] + extra:.2f} ms x1 (bar {C.BAR}); model removal {bb:.3f} B/B -> L194"
                  f" {L194[0]*bb:.2f} / {L194[1]*bb:.2f} / {L194[2]*bb:.2f} ms x1", flush=True)


if __name__ == "__main__":
    main()
