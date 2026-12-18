"""Forward prediction for idea 4 of docs/journal/2026-12-17-neon-moonshots.md, committed before it is built.

    python3 -I research/performance-model/forward_idea4.py > research/performance-model/forward-idea4.tsv

Idea 4 (fanout-1 zero-split pullback + 16-bit edge table): the idea's own census says Wikidata's
retained rows fall 38.7% (to about 61.8k a block, under 65,536) and bands fall 23.8%, with no new
strips; edges then pack as u16, 123 KB a block instead of 456 KB. The prediction is for the
streaming reader (release-scaling harness) on the i9, pinned Wikidata, against v0.5.33 as the
base, at 1, 4, 8, 10 and 20 threads, on whichever of Open's kernels it lands in.

Two versions are stated, and both are frozen by this commit:
  v1  the relations of model.py unchanged. R5 prices the walk at the loaded L3 latency over 4
      lanes with 3.15 busy, and the remaining rows at the L2 latency once the table fits there.
      The one new input is the L2 latency (14 cycles, bench/moonshot/calibration.json, i9).
  v2  a revision logged in REVISIONS.md, prompted by v1's misses on the six releases (0.5.23's
      wall gain 1.5x over; the proposal's section 4). It changes only R5's price: a removed row
      costs what removing rows measurably saved in the shipped four-lane walk, which already
      holds the latency each row hides, instead of latency / lanes.
Neither version has a band term: no price for a band exists. A larger gain than v2 states has to
come from the 23.8% fewer bands, as the proposal says, and would show that this term is missing.

The idea's construction cost (its fanout-1 filter) is unmeasured. Each version is given at zero
filter cost and at the idea's own kill threshold, 0.08 ns per output byte.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import model  # noqa: E402  (v1, frozen; imported, not modified)

BASE = "0.5.33"
NEXT = "0.5.34"  # the detection bar uses every release up to the base
ROW_CUT = 0.387  # measured by the idea's author (neon-moonshots idea 4), not counted here
FILTER_KILL_NS_B = 0.08  # the idea's kill threshold, ns per output byte
BLOCK_BYTES = 900_000  # a full block's output (counted: 233 full blocks of the pinned file)
GHZ = 4.9  # effective clock of the T97 phase table (as model.py's L3 latency uses)
L2_LAT_NS = (
    14 / GHZ,
    "measured",
    "L2 14 cycles: bench/moonshot/calibration.json (i9, evidence fa9707e9)",
)

# v2's price: walk saved a block per retained row removed, in the shipped four-lane walk of the
# streaming decoder, with the residual table moved into L2 by the same cut.
V2_ROW_NS = (
    151.2e3 / (114_000 - 32_000),
    "measured",
    "interval-cut-real-pool-kappa (2026-12-08, evidence 57e63165, i9 workstation run): walk "
    "saving 151.2 us an Open block in the stream decoder for the interval cut's residual, "
    "114.0k -> 32.0k kept rows (research/synthesis/fused-interval-cut table): 1.84 ns a removed row. "
    "Cross-check, not mixed in: 176 us / 86.6k = 2.0 ns on the 4-vCPU VM (fused-interval-cut)",
)
PLAN_0533 = {
    1: ("serial", 1),
    4: ("workers", 3),
    8: ("workers", 6),
    10: ("workers", 7),
    20: ("workers", 8),
}


def walk_saving_us(version, ms):
    """Worker time saved on the walk (us), mean over the Open blocks, before any filter cost.
    v1 applies its capacity rule a block at a time: a block whose kept rows stay at or above
    65,536 keeps 32-bit edges, 4 x kept >= 256 KiB, so its table stays in L3."""
    busy = model.m("lanes_busy")
    total = 0.0
    for m_b in ms:
        removed, kept = ROW_CUT * m_b, (1 - ROW_CUT) * m_b
        if version == "v1":
            lat_after = L2_LAT_NS[0] if kept < 65_536 else model.m("L3_lat_loaded_ns")
            total += (m_b * model.m("L3_lat_loaded_ns") - kept * lat_after) / busy
        else:
            total += removed * V2_ROW_NS[0]
    return 1e-3 * total / len(ms)


def main():
    base = model.baseline()
    blocks = model.open_blocks("0.5.28")  # counted at 0.5.28's routing; assumed unchanged to 0.5.33
    n_open = len(blocks)
    ms = [int(r["m"]) for r in blocks]
    m_block = sum(ms) / n_open
    fit = sum(1 for x in ms if (1 - ROW_CUT) * x < 65_536)
    delta = model.thresholds(NEXT)
    filt_us = FILTER_KILL_NS_B * BLOCK_BYTES / 1e3
    cols = [
        "version",
        "threads",
        "plan",
        "W_old_ms",
        "walk_saved_us_block",
        "filter_us_block",
        "dW_ms",
        "wall_old_ms",
        "wall_new_ms",
        "ratio",
        "bar",
        "call",
        "binds_new",
        "kappa_new",
    ]
    print("\t".join(cols))
    for version in ("v1", "v2"):
        save = walk_saving_us(version, ms)
        for t in model.THREADS:
            old = base[(BASE, t)]
            s, o = old["scan_ms"], old["other_ms"]
            if t == 1:
                s, o = base[(BASE, 4)]["scan_ms"], 0.0
            w_old = old["cpu_ms"] - s - o
            fam, n = PLAN_0533[t]
            b_old = model.bounds(t, fam, n, w_old, s, o)
            c = old["wall_ms"] - max(b_old.values())
            for f_us in (0.0, filt_us):
                dw = n_open * (save - f_us) / 1e3
                w_new = w_old - dw
                b_new = model.bounds(t, fam, n, w_new, s, o)
                wall_new = model.wall(c, b_new)
                rho = wall_new / old["wall_ms"]
                print(
                    "\t".join(
                        str(x)
                        for x in [
                            version,
                            t,
                            f"{fam}/{n}/open",
                            round(w_old, 1),
                            round(save, 1),
                            round(f_us, 1),
                            round(dw, 1),
                            old["wall_ms"],
                            round(wall_new, 1),
                            round(rho, 4),
                            round(max(delta[t], model.m("layout_floor")), 4),
                            model.classify(rho, delta[t]),
                            max(b_new, key=b_new.get),
                            round(model.kappa(t, fam, n, w_new, s, o), 3),
                        ]
                    )
                )
    print(
        f"# Open blocks {n_open}, mean retained rows {m_block:,.0f} (counted); {fit} of {n_open} fall under 65,536 after the cut; "
        f"table 4m = {4 * m_block / 1e3:.0f} KB -> 2(1-{ROW_CUT})m = {2 * (1 - ROW_CUT) * m_block / 1e3:.0f} KB",
        file=sys.stderr,
    )


if __name__ == "__main__":
    main()
