"""Read the frozen single screen without treating invalid timing as evidence."""
import json
import statistics
from collections import defaultdict
from pathlib import Path

root = Path(__file__).parent
by_fixture = defaultdict(list)
for line in (root / "data/screen.jsonl").read_text().splitlines():
    row = json.loads(line)
    by_fixture[Path(row["fixture"]).stem].append(row)
for name, rows in by_fixture.items():
    exact = [r for r in rows if r["kind"] == "exact"]
    timed = [r for r in rows if r["kind"] == "time"]
    assert len(timed) == 7
    assert [r["repeat"] for r in timed] == list(range(7))
    a = [r["dense_ns"] for r in timed]
    b = [r["packed_ns"] for r in timed]
    spread = max(a) / min(a)
    ratio = statistics.median(b) / statistics.median(a)
    mem_ratio = max(r["packed_bytes"] / r["dense_bytes"] for r in exact)
    print(json.dumps({
        "fixture": name,
        "blocks": len(exact),
        "rows": sum(r["rows"] for r in exact),
        "dense_median_ms": statistics.median(a) / 1e6,
        "packed_median_ms": statistics.median(b) / 1e6,
        "median_ratio": ratio,
        "control_spread": spread,
        "timing_valid": spread <= 1.25,
        "timing_win": spread <= 1.25 and ratio < 0.95,
        "max_packed_dense_waiter_ratio": mem_ratio,
        "storage_pass": mem_ratio < 1,
        "dense_peak_bytes": max(r["dense_bytes"] for r in exact),
        "packed_peak_bytes": max(r["packed_bytes"] for r in exact),
    }, sort_keys=True))
