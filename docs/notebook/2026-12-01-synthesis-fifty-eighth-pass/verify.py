#!/usr/bin/env python3
"""Audit archived constructor rows; no timings or counterfactual executions."""

import csv
import hashlib
import statistics
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PROBE = ROOT / "research/permutation-constructor-probes/band-bipartite-f1a"
SOURCES = {
    "data/v7/baseline.txt": "c50a27a224259171733324889a032057128f03e152bcd058554e1dda20f3a6e2",
    "data/v7/native.txt": "7f118dd8a8ffee1b20e72020870d577037836e60223655cc36dcbb99486bd252",
    "src/band_bipartite.rs": "5006dc1b329ffa0325994359f962524f50e3ab781af397108068c0ad0a894c52",
    "src/main.rs": "d89d972fe5dbe193f043e79cf7bf048ded5ec8d582194c937c6adeffa3b23ef7",
}


def read_checked(name):
    data = (PROBE / name).read_bytes()
    assert hashlib.sha256(data).hexdigest() == SOURCES[name], name
    return data.decode()


def main():
    source = read_checked("src/band_bipartite.rs")
    read_checked("src/main.rs")
    body = source.split("fn run_band_bipartite_directory<", 1)[1]
    body = body.split("#[cfg(test)]", 1)[0]
    start = body.index("let tr0 = Instant::now();")
    end = body.index("// Phase 3b: DstBand-order", start)
    rank = body[start:end]
    for operation in (
        "for &tr in &scratch.thin_runs",
        "record_elim_span_v6(",
        "// Build compact single-load packed rank table",
        "// Pre-pack elim_v in-place",
        "rank1_v5(rank_tbl, mark)",
    ):
        assert operation in rank, operation
    assert "find_dst_band" not in body[start:]
    assert body[:start].count("find_dst_band::<DIR_SHIFT>") == 2
    print("Digests: 4/4. Rank timer includes elimination, rank tables and remapping.")
    print("Changed directory lookups: two census sites, none in rank/wiring.")

    detail = []
    summaries = []
    gates = []
    for build in ("baseline", "native"):
        cells = defaultdict(dict)
        for row in csv.reader(read_checked(f"data/v7/{build}.txt").splitlines()):
            if not row or row[0] != "RAW" or "HELDOUT" not in row[1]:
                continue
            _, label, mode, arm, repeat, *fields = row
            assert len(fields) == 9
            index = int(repeat)
            assert index not in cells[mode, arm]
            cells[mode, arm][index] = [int(v) / 1e6 for v in fields]
        assert len(cells) == 20
        for values in cells.values():
            assert sorted(values) == list(range(7))
        for (mode, arm), values in sorted(cells.items()):
            if not arm.startswith(("v6_", "v7_")):
                continue
            control = cells[mode, "ctrl_fwd_4lane"]
            rows = []
            for repeat, fields in sorted(values.items()):
                # qdec at index 8 is already in census (index 3).
                total = sum(fields[:8])
                ctrl = sum(control[repeat][:8])
                rank_free = total - fields[5]
                joint_free = rank_free - fields[2] - fields[3]
                rows.append((total, ctrl, rank_free, joint_free))
                detail.append(
                    [
                        build,
                        mode,
                        arm,
                        repeat,
                        total,
                        ctrl,
                        rank_free,
                        joint_free,
                        rank_free - ctrl,
                        joint_free - ctrl,
                    ]
                )
            med = [statistics.median(row[i] for row in rows) for i in range(4)]
            gaps = [[row[i] - row[1] for row in rows] for i in (2, 3)]
            summaries.append(
                [
                    build,
                    mode,
                    arm,
                    *med,
                    *[f(x) for x in gaps for f in (min, statistics.median, max)],
                    min(row[2] for row in rows) - max(row[1] for row in rows),
                ]
            )
            if arm.startswith("v7_") and "4l" not in arm:
                prior = cells[mode, arm.replace("v7_", "v6_", 1)]
                phase = statistics.median(v[2] + v[3] for v in values.values())
                previous = statistics.median(v[2] + v[3] for v in prior.values())
                full = statistics.median(sum(v[:8]) for v in prior.values())
                gates.append((phase <= 0.95 * previous, med[0] <= 1.02 * full))
    assert len(detail) == 224 and len(summaries) == 32 and len(gates) == 8
    assert sum(g[0] for g in gates) == 1
    assert sum(g[1] for g in gates) == 5
    print("Held-out cells: 40 complete; candidate repeats: 224; summaries: 32.")
    print("Frozen v7 primary gates reproduced: phase 1/8; full cost 5/8.")
    for name, header, rows in (
        (
            "repeats.csv",
            "build,mode,arm,repeat,total,control4,rank_free,joint_free,rank_gap,joint_gap",
            detail,
        ),
        (
            "summary.csv",
            "build,mode,arm,total,control4,rank_free,joint_free,rank_gap_min,rank_gap_median,rank_gap_max,joint_gap_min,joint_gap_median,joint_gap_max,rank_free_min_minus_control_max",
            summaries,
        ),
    ):
        with (HERE / name).open("w", newline="") as stream:
            writer = csv.writer(stream, lineterminator="\n")
            writer.writerow(header.split(","))
            for row in rows:
                writer.writerow([f"{v:.6f}" if isinstance(v, float) else v for v in row])
    print("All ledger values in milliseconds; subtractions are accounting, not predictions.")


if __name__ == "__main__":
    main()
