"""CPU time beside wall time for PERFORMANCE-POLICY.md section 2d: cpu.py EVIDENCE_DIR.

The frozen scorer's own pairing and intervals, applied to the samples' `cpu` field. Written after
the verdict was read; it decides nothing in it."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "i9"))
import score as s

d = Path(sys.argv[1])
plan = json.loads((d / "plan.json").read_text())
plan = plan.get("plan", plan)
cells = s.table(plan, [json.loads((d / f"batch-000{i}.json").read_text()) for i in (0, 1)])
for stem in s.OUTPUT:
    for t in s.THREADS:
        w, c = (s.compare(cells, stem, t, field=f)["pooled"] for f in ("wall", "cpu"))
        print(
            f"| {stem} | {t} | {w[0]:.3f} [{w[1]:.3f}, {w[2]:.3f}] | {c[0]:.3f} [{c[1]:.3f}, {c[2]:.3f}] "
            f"| {100 * (1 - w[2]):.1f}% | {100 * (c[2] - 1):+.1f}% |"
        )
