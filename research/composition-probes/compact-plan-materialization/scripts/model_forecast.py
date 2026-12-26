#!/usr/bin/env python3
"""Constructor-first price ceiling, L3 simulation delta summary, and overlap model
calibrated to PR #4114 (i9-10900K, 10 threads, Wikidata x4, 0.8388 GB output)."""
import re

# PR #4114 measured i9-10900K calibration anchors (10 threads, Wikidata x4):
# - Baseline a60552ac / v0.5.38: 127.09 ms, 1.414 GB R + 1.840 GB W = 3.254 GB
# - 4.89 GHz x 10 workers => 1 ms = 48.9e6 core-cycles
# - Dead line DRAM vs L3 load stall: 20-24 cyc (range [12, 32])
# - rep stosb fill: 12-15 cyc (range [11, 19])
# - 1,724 total blocks in Wikidata x4, of which 932 (4 * 233) are Open/Program blocks
# - 64 B cache line
CORE_CYC_PER_MS = 48.9e6
OPEN_BLKS_X4 = 4 * 233  # 932
LINE_B = 64

# Measured A2 delta in PR #4114: +2,690 DRAM_R lines/blk (+160 MB R for 932 Open blocks)
# Check: 2690 * 932 * 64 / 1e6 = 160.45 MB
A2_MEAS_R_PER_BLK = 2690

# Read sim_l3_results.txt
sim_path = "research/composition-probes/compact-plan-materialization/data/sim_l3_results.txt"
data = {}
with open(sim_path) as f:
    for line in f:
        m = re.match(
            r"^(\S+)\s+wikidata\s+P=(\d)\s+S=(\d)\s+\|\s+DRAM_R=\s*(\d+)\s+"
            r"\(tape\s*(\d+)\s+dict\s*(\d+)\s+links\s*(\d+)\s+own\s*(\d+)\s+out\s*(\d+)\)\s+\|\s+"
            r"DRAM_W=\s*(\d+)\s+\|\s+bufs=([\d.]+)/(\d+)\s+fp=(\d+)\s+\|\s+tape=(\d+)\s+dict=(\d+)",
            line.strip(),
        )
        if m:
            arm, p, s = m.group(1), int(m.group(2)), int(m.group(3))
            data[(p, s, arm)] = dict(
                R=int(m.group(4)),
                tape_R=int(m.group(5)),
                dict_R=int(m.group(6)),
                links_R=int(m.group(7)),
                own_R=int(m.group(8)),
                out_R=int(m.group(9)),
                W=int(m.group(10)),
                fp=int(m.group(13)),
                tape_lines=int(m.group(14)),
                dict_lines=int(m.group(15)),
            )

POL_NAME = {0: "LRU", 1: "Random", 2: "QLRU"}

print("=== CALIBRATION CHECK (ship_nofill - ship) ===")
for p in (0, 1, 2):
    a = data[(p, 0, "ship")]
    b = data[(p, 0, "ship_nofill")]
    dR = b["R"] - a["R"]
    mb = dR * OPEN_BLKS_X4 * LINE_B / 1e6
    print(f"  {POL_NAME[p]:6s} S=0: +{dR} DRAM_R lines/blk (+{mb:.1f} MB) | PR #4114 A2 = +{A2_MEAS_R_PER_BLK} (+160 MB)")

print("\n=== DRAM TRAFFIC DELTAS vs ship (lines/blk & MB total for x4) ===")
arms = ["tag128_256", "tag128_512", "mask8_256", "d1d2", "tag128_d2", "m5"]
for (p, s) in [(0, 0), (1, 0), (2, 0), (1, 1), (2, 2)]:
    base = data[(p, s, "ship")]
    print(f"\n[{POL_NAME[p]} S={s}] ship: {base['R']} R / {base['W']} W lines/blk")
    for arm in arms:
        if (p, s, arm) not in data:
            continue
        x = data[(p, s, arm)]
        dR = x["R"] - base["R"]
        dW = x["W"] - base["W"]
        dTot_mb = (dR + dW) * OPEN_BLKS_X4 * LINE_B / 1e6
        dR_mb = dR * OPEN_BLKS_X4 * LINE_B / 1e6
        dW_mb = dW * OPEN_BLKS_X4 * LINE_B / 1e6
        # DRAM-only ms estimate: assume 20-24 cyc/R-line [12, 32] (PR #4114),
        # ignore W saving latency except bandwidth contribution (conservative!)
        ms_r_mid = dR * OPEN_BLKS_X4 * 22.0 / CORE_CYC_PER_MS
        ms_r_lo = dR * OPEN_BLKS_X4 * 12.0 / CORE_CYC_PER_MS
        ms_r_hi = dR * OPEN_BLKS_X4 * 32.0 / CORE_CYC_PER_MS
        print(
            f"  {arm:12s}: dR={dR:+5d} ({dR_mb:+6.1f} MB)  dW={dW:+5d} ({dW_mb:+6.1f} MB)  "
            f"dTot={dTot_mb:+6.1f} MB | R-only ms={ms_r_mid:+.2f} [{ms_r_hi:+.2f}, {ms_r_lo:+.2f}]"
        )

print("\n=== OVERLAP WITH 2 KiB SHARED FRAME POOL (fp_tag128_d2 - frame_pool) ===")
for (p, s) in [(0, 0), (1, 0), (2, 0), (1, 1), (2, 2)]:
    ship = data[(p, s, "ship")]
    t = data[(p, s, "tag128_d2")]
    fp = data[(p, s, "frame_pool")]
    fpt = data[(p, s, "fp_tag128_d2")]
    dR_solo = t["R"] - ship["R"]
    dW_solo = t["W"] - ship["W"]
    dR_res = fpt["R"] - fp["R"]
    dW_res = fpt["W"] - fp["W"]
    ov_r = 100.0 * (1.0 - dR_res / dR_solo)
    ov_w = 100.0 * (1.0 - dW_res / dW_solo)
    fp_pct = 100.0 * (fpt["fp"] - fp["fp"]) / fp["fp"]
    rss_kb = (fpt["fp"] - fp["fp"]) * 2.0  # 2 KiB frames
    print(
        f"  {POL_NAME[p]:6s} S={s}: solo=({dR_solo:+d} R, {dW_solo:+d} W) | "
        f"resid_on_fp=({dR_res:+d} R, {dW_res:+d} W) | overlap=({ov_r:.1f}% R, {ov_w:.1f}% W) | "
        f"peak_frames: {fp['fp']}->{fpt['fp']} ({fp_pct:+.1f}%, {rss_kb/1024:+.2f} MiB)"
    )

print("\n=== CONSTRUCTOR-FIRST PRICE CEILING (tag128-d2 vs ship, Wikidata x4) ===")
# Using R-line delta across S=0/1/2 (Random & QLRU range): [-2390, -1593] R lines/blk
# Note: PR #4114 20-24 cyc/line gives median read-stall savings; bandwidth-bound write traffic
# (-2111 to -2641 W lines/blk = -126 to -158 MB W) adds secondary savings (~0-1.5 ms on dual-ch DDR4).
dR_lo, dR_mid, dR_hi = -1593, -2011, -2390
for label, cpl in [("low (12 cyc/R)", 12), ("mid (22 cyc/R)", 22), ("high (32 cyc/R)", 32)]:
    cyc_lo = -dR_lo * OPEN_BLKS_X4 * cpl
    cyc_mid = -dR_mid * OPEN_BLKS_X4 * cpl
    cyc_hi = -dR_hi * OPEN_BLKS_X4 * cpl
    print(
        f"  {label}: R-stall budget = {cyc_mid/1e6:.1f}M cyc ({cyc_mid/CORE_CYC_PER_MS:.2f} ms) "
        f"[range {cyc_lo/CORE_CYC_PER_MS:.2f}..{cyc_hi/CORE_CYC_PER_MS:.2f} ms]"
    )
print(
    f"  Per-visit ceiling (26.57M x4 = 106.3M visits): "
    f"{(-dR_mid * OPEN_BLKS_X4 * 22) / (4 * 26.567581e6):.2f} cyc/visit "
    f"(range {(-dR_lo * OPEN_BLKS_X4 * 12) / (4 * 26.567581e6):.2f}.."
    f"{(-dR_hi * OPEN_BLKS_X4 * 32) / (4 * 26.567581e6):.2f} cyc/visit)"
)
