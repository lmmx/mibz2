#!/usr/bin/env python3
"""Read back the returned physical bundle with the pinned analyser.

The frozen gate (A/A within [0.97, 1.03] in every cell) is applied first and its
result is the verdict. If it fails, the attempt is VOID; the same analyser is then
run with ``enforce_aa=False`` purely to describe the rows. That description is
diagnostic, never a verdict, and never adoption permission (PHYSICAL.md).

Usage: readback.py ROWS.jsonl OUT.json   (run from a checkout at the frozen pin)
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import physical  # noqa: E402


def main(rows_path, out_path):
    rows = [json.loads(line) for line in open(rows_path)]
    try:
        frozen = physical.analyse(rows)
        status = frozen["verdict"]
    except ValueError as err:
        status = f"VOID: {err}"
    diag = physical.analyse(rows, enforce_aa=False)
    out = {"frozen_verdict": status, "diagnostic_not_verdict": diag}
    Path(out_path).write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    print(f"frozen verdict: {status}")
    print(f"diagnostic only (A/A not enforced): matched {diag['matched']}, shipped {diag['shipped']}")
    print("cell          workers ship/orig-a/orig-b/bounded  A/A wall [95% CI]     "
          "bounded/orig-a wall    bounded/ship wall      RSS b/oa  b/ship  median wall s (orig-a, bounded, ship)")
    fmt = lambda v: "%.3f [%.3f,%.3f]" % tuple(v[:3])  # noqa: E731
    for k, aa in diag["comparisons"]["aa"].items():
        m, s = diag["comparisons"]["matched"][k], diag["comparisons"]["shipped"][k]
        p = diag["worker_plans"][k]
        bad = "  A/A FAIL" if not 0.97 <= aa["wall"][0] <= 1.03 else ""
        print(f"{k:13s} {p['ship']:2d}/{p['orig-a']:2d}/{p['orig-b']:2d}/{p['bounded']:2d}"
              f"                      {fmt(aa['wall'])}  {fmt(m['wall'])}  {fmt(s['wall'])}  "
              f"{m['rss_ratio']:.3f}    {s['rss_ratio']:.3f}   "
              f"{m['base_wall_s']:.4f} {m['candidate_wall_s']:.4f} {s['base_wall_s']:.4f}{bad}")


if __name__ == "__main__":
    main(*sys.argv[1:3])
