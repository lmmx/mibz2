"""Summarize assembly_open_census.cpp stdout (per-position confusion matrices)."""

import sys
from collections import defaultdict
from itertools import accumulate


def summarize(path):
    groups = defaultdict(dict)
    pairs = defaultdict(lambda: defaultdict(lambda: (0, 0)))
    for line in open(path):
        if line.startswith("# pair "):
            _, _, name, k, backward, forward = line.split()
            pairs[name][int(k)] = int(backward), int(forward)
        elif not line.startswith("#"):
            name, k, *cells = line.split()
            groups[name][int(k)] = [int(x) for x in cells]

    for name, depths in groups.items():
        for degree in ("choice", "repeat"):
            for direction, offset in [("LF", 0), ("forward", 8)]:
                offset += 4 * (degree == "repeat")
                total, visited = depths[0][offset : offset + 2]
                results = []
                for k in range(1, max(depths) + 2):
                    missed, hit = depths.get(k, [0] * 16)[offset : offset + 2]
                    jaccard = hit / (visited + missed) if visited + missed else 0.0
                    precision = hit / visited if visited else 0.0
                    recall = hit / (hit + missed) if hit + missed else 0.0
                    results.append((k, hit, visited - hit, missed, jaccard, precision, recall))
                best = max(results, key=lambda row: row[4])
                balanced = max(results, key=lambda row: min(row[5:7]))
                accepted = [r[0] for r in results if min(r[5:7]) >= 0.8]
                print(
                    name,
                    degree,
                    direction,
                    "best J",
                    best,
                    "best min(P,R)",
                    balanced,
                    "accepted",
                    accepted,
                )
                adj = list(
                    accumulate(
                        pairs[name][k][direction == "forward"] for k in range(max(depths) + 2)
                    )
                )
                for k in (1, 2, 3, 4, 5, 6, 8, 12, 16, 24, 32, 64):
                    if k <= len(results):
                        print(
                            "  k=%2d hit=%8d forced_visit=%8d missed=%8d J=%.4f P=%.4f R=%.4f"
                            % results[k - 1],
                            "adj",
                            adj[k],
                        )


if __name__ == "__main__":
    for path in sys.argv[1:]:
        summarize(path)
