"""Read-only audit of archived scanner composition evidence; no benchmarks."""

import collections
import hashlib
import json
import math
from pathlib import Path
import statistics
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent


def blob(path):
    data = subprocess.check_output(["git", "show", f"43340e7d:{path}"], cwd=ROOT)
    sources[path] = hashlib.sha256(data).hexdigest()
    return data.decode()


sources = {}
summary = {
    "source_commit": subprocess.check_output(
        ["git", "rev-parse", "43340e7d"], cwd=ROOT, text=True
    ).strip()
}
groups = collections.defaultdict(list)
reported = {}
parallel = []
for build in ("default", "jcc32"):
    data = blob(f"research/fused-scan-mtf/data/attempt5_{build}.tsv")
    for line in data.splitlines():
        fields = line.split("\t")
        if fields[0] == "RAW_SM":
            groups[tuple(fields[1:4])].append([float(v) for v in fields[5:]])
        elif fields[0] == build and len(fields) == 23:
            reported[tuple(fields[:3])] = [float(v) for v in fields[3:]]
        elif fields[0] == build and len(fields) == 14:
            parallel.append(
                dict(
                    zip(
                        (
                            "build",
                            "corpus",
                            "ship_ms",
                            "seg_ms",
                            "v3_ms",
                            "ship_ratio",
                            "ship_lo",
                            "ship_hi",
                            "seg_ratio",
                            "seg_lo",
                            "seg_hi",
                            "finder_ms",
                            "decode_ms",
                            "join_ms",
                        ),
                        fields[:2] + [float(v) for v in fields[2:]],
                    )
                )
            )

errors = []
primary = []
for key, rows in sorted(groups.items()):
    assert len(rows) == 11 and len(rows[0]) == 5
    observed = reported[key]
    for arm, offset in enumerate((2, 6, 10, 14), start=1):
        logs = [math.log(row[arm] / row[0]) for row in rows]
        mean = statistics.mean(logs)
        radius = 2.228139 * statistics.stdev(logs) / math.sqrt(len(logs))
        triple = [math.exp(mean), math.exp(mean - radius), math.exp(mean + radius)]
        error = max(abs(a - b) for a, b in zip(triple, observed[offset : offset + 3]))
        errors.append(error)
        # Archived sample timers round to 0.0001 ms: tiny onebyte timers lose
        # substantial relative precision. Primary timers are >1 ms.
        if key[2] in ("keyed_r08", "keyed_r13", "text"):
            assert error < 0.0002, (key, arm, error)
            primary.append(
                {
                    "cell": list(key),
                    "arm": arm,
                    "ratio": triple[0],
                    "hi": triple[2],
                    "clears_0_95_upper": triple[2] <= 0.95,
                }
            )
        else:
            assert error < 0.01, (key, arm, error)

summary["sm_audit"] = {
    "raw_rows": sum(map(len, groups.values())),
    "ratio_triples": len(errors),
    "primary_triples": len(primary),
    "max_absolute_rounding_difference": max(errors),
    "primary": primary,
}
summary["parallel_summary_rows_only"] = parallel
summary["v3_scanner_bound_summary"] = [
    row for row in parallel if row["corpus"] in ("records", "random", "text")
]
assert len(parallel) == 16
assert any(row["corpus"] == "text" and row["ship_ratio"] >= 1 for row in parallel)

# Pin the source that determines each comparison's actual semantics and clocks.
for path in (
    "research/fused-scan-mtf/INVESTIGATION.md",
    "research/fused-scan-mtf/src/main.rs",
    "research/fused-scan-mtf/src/parallel_pool.rs",
    "research/parallel-bitstream-scan/INVESTIGATION.md",
    "research/parallel-bitstream-scan/src/main.rs",
    "research/parallel-bitstream-scan/src/scanner.rs",
    "research/parallel-bitstream-scan/results/round2_default.txt",
    "research/parallel-bitstream-scan/results/round2_jcc32b.txt",
    "research/decoder-composition/LOG.md",
    "research/decoder-composition/results/2026-12-02-v5-equal-cores-gen4.txt",
    "research/decoder-composition/results/2026-12-02-v6-knee-n31.txt",
):
    blob(path)
summary["sources_sha256"] = sources
payload = json.dumps(summary, indent=2, sort_keys=True) + "\n"
if "--check" in sys.argv:
    assert (HERE / "summary.json").read_text() == payload
    print("PASS: 352 archived samples, 128 ratio triples, 16 parallel summary rows; hashes match")
else:
    (HERE / "summary.json").write_text(payload)
