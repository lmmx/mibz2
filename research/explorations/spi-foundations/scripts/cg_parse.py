"""Parse Cachegrind outputs for spi-floor-probe kernels and price with frozen MODEL.md.

MODEL.md formula (i9 geometry, 4.885 GHz = 0.2047 ns/cycle, 4-wide issue peak):
  issue_ns    = (Ir / 4.0) * 0.2048
  bmiss_ns    = Bcm * 3.65
  l2_hit_ns   = max(0, D1mr + D1mw - LLmr - LLmw) * 1.33
  l3_hit_ns   = (LLmr + LLmw) * 4.45
  total_ns    = issue_ns + bmiss_ns + l2_hit_ns + l3_hit_ns
Also reports the pure issue+bmiss floor (zero memory latency, assuming perfect prefetch/MLP).
"""
from __future__ import annotations

import pathlib
import sys


def parse_cg_file(path: pathlib.Path, targets: list[str]) -> dict[str, dict[str, int]]:
    events: list[str] = []
    cur_fn = ""
    totals: dict[str, list[int]] = {t: [] for t in targets}
    for line in path.read_text().splitlines():
        if line.startswith("events: "):
            events = line.split()[1:]
            for t in targets:
                totals[t] = [0] * len(events)
        elif line.startswith("fn="):
            raw = line[3:].strip()
            # Match demangled Rust substring
            cur_fn = ""
            for t in targets:
                if t in raw:
                    cur_fn = t
                    break
        elif cur_fn and line and (line[0].isdigit() or line[0] == "*"):
            parts = line.split()
            if len(parts) == len(events) + 1:
                acc = totals[cur_fn]
                for i in range(len(events)):
                    acc[i] += int(parts[i + 1])
    out = {}
    for t in targets:
        out[t] = dict(zip(events, totals[t]))
    return out


def main():
    # Total runs across the 24 TRAIN sample blocks (ord 0, 5, ..., 115)
    # Read dynamically from manifest
    import os
    data = pathlib.Path(os.environ.get("UC_DATA", "/tmp/spi-foundations-work/data"))
    man = {}
    for line in (data / "x1" / "manifest.tsv").read_text().splitlines()[1:]:
        cols = line.split("\t")
        man[int(cols[0])] = (int(cols[2]), int(cols[5]))
    sample_ids = list(range(0, 116, 5))
    tot_r = sum(man[i][1] for i in sample_ids)
    # Scale to x1 (all 233 Open blocks: 15,141,602 runs, 26,567,581 m)
    # Match W2's x1_r = 15.549 M (or exact 15,141,602 / 15.549M)
    r_x1 = 15_549_000.0
    print(f"24-block TRAIN sample: {len(sample_ids)} blocks, total r = {tot_r:,} (x1 r = {r_x1/1e6:.3f} M)")
    print(f"\n{'kernel':24s} {'Ir/r':>6s} {'D1r/r':>6s} {'D1w/r':>6s} {'L2r/r':>6s} {'L2w/r':>6s} {'Bcm/r':>6s} {'iss+b':>7s} {'all-in':>7s} {'x1_ib':>7s} {'x1_all':>7s}")
    jobs = [
        ("cg-l2-read.out", "kernel_read_floor"),
        ("cg-l2-scatter.out", "kernel_f_scatter"),
        ("cg-l2-seqrow.out", "kernel_seq_psi_row"),
        ("cg-l2-sample.out", "kernel_sample_lookup"),
    ]
    out_dir = pathlib.Path("/tmp/spi-foundations-work/repo-work/out")
    for fname, fn in jobs:
        p = out_dir / fname
        if not p.exists():
            continue
        d = parse_cg_file(p, [fn])[fn]
        ir = d.get("Ir", 0) / tot_r
        d1r = d.get("D1mr", 0) / tot_r
        d1w = d.get("D1mw", 0) / tot_r
        l2r = d.get("DLmr", 0) / tot_r
        l2w = d.get("DLmw", 0) / tot_r
        bcm = d.get("Bcm", 0) / tot_r
        iss = (ir / 4.0) * 0.2048
        bm = bcm * 3.65
        l2_hit = max(0.0, d1r + d1w - l2r - l2w) * 1.33
        l3_hit = (l2r + l2w) * 4.45
        ib = iss + bm
        all_in = ib + l2_hit + l3_hit
        print(
            f"{fn:24s} {ir:6.2f} {d1r:6.3f} {d1w:6.3f} {l2r:6.3f} {l2w:6.3f} {bcm:6.4f}"
            f" {ib:6.2f}n {all_in:6.2f}n {ib*r_x1/1e6:6.1f}m {all_in*r_x1/1e6:6.1f}m"
        )


if __name__ == "__main__":
    main()
