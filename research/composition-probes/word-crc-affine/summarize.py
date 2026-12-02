#!/usr/bin/env python3
"""Apply the frozen screen rule without discarding any round."""

import csv
from collections import defaultdict
from pathlib import Path
from statistics import median

ROOT = Path(__file__).parent
rows = []
for profile in ("portable", "native-jcc"):
    groups = defaultdict(lambda: defaultdict(list))
    path = ROOT / "results" / f"{profile}-clock.tsv"
    with path.open() as handle:
        for row in csv.DictReader(
            (line for line in handle if not line.startswith("#")), delimiter="\t"
        ):
            groups[row["case"]][row["arm"]].append(int(row["cpu_ns"]))
    for case, arms in groups.items():
        control = arms["control"]
        assert len(control) == 9 and min(control) > 0
        for arm in ("paid_tables", "cached_tables"):
            candidate = arms[arm]
            assert len(candidate) == 9 and min(candidate) > 0
            ratio = median(candidate) / median(control)
            control_spread = max(control) / min(control)
            candidate_spread = max(candidate) / min(candidate)
            if max(control_spread, candidate_spread) > 1.25:
                verdict = "INVALID_SPREAD"
            elif ratio <= 0.95 and max(candidate) < min(control):
                verdict = "SCREEN_WIN"
            elif min(candidate) > max(control):
                verdict = "DISJOINT_SLOWER"
            else:
                verdict = "INCONCLUSIVE"
            rows.append((profile, case, arm, ratio, control_spread, candidate_spread, verdict))
print("profile\tcase\tarm\tmedian_ratio\tcontrol_spread\tcandidate_spread\tverdict")
for profile, case, arm, ratio, cs, vs, verdict in rows:
    print(f"{profile}\t{case}\t{arm}\t{ratio:.6f}\t{cs:.6f}\t{vs:.6f}\t{verdict}")
