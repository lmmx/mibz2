"""Scores the frozen screen (README section 4) from its JSONL."""
import json
import statistics
import sys

G = 53_000  # ns per block, #2616's development g
rows = [json.loads(line) for line in open(sys.argv[1])]
for arm in sorted({r["arm"] for r in rows} - {"none"}):
    procs = sorted({r["proc"] for r in rows if r["arm"] == arm})
    if not procs:
        continue
    rs, bs, cs = [], [], []
    for p in procs:
        passes = [r for r in rows if r["arm"] == arm and r["proc"] == p]
        ratios = [r["build_per_block_ns"] / (r["c0_per_block_ns"] + G) for r in passes]
        rs.append(statistics.median(ratios))
        bs.append(statistics.median(r["build_per_block_ns"] for r in passes))
        cs.append(statistics.median(r["c0_per_block_ns"] for r in passes))
    r = statistics.median(rs)
    verdict = "FIT" if r <= 1.00 else ("STOP" if r > 1.25 else "MARGINAL")
    print(f"{arm}: per-process r {[round(x, 3) for x in rs]}; median r {r:.3f} -> {verdict}")
    print(f"  builder per block (median of process medians) {statistics.median(bs) / 1e3:.1f} us;"
          f" Open C per block same passes {statistics.median(cs) / 1e3:.1f} us")
none = [r["c0_per_block_ns"] for r in rows if r["arm"] == "none"]
if none:
    print(f"none (context): Open C per block, median of passes {statistics.median(none) / 1e3:.1f} us")
