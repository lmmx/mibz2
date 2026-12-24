"""Print totals for the registered split and its four repetitions."""

import csv
import sys
from pathlib import Path


def summarize(rows, copies):
    result = {"distinct_blocks": len(rows), "block_visits": len(rows) * copies}
    for field in rows[0]:
        if field == "block":
            continue
        values = [int(row[field]) for row in rows]
        if field.endswith("_max"):
            result[field] = max(values)
        else:
            result[field] = copies * sum(values)
    for prefix in ("native", "forced"):
        for k in (4, 16):
            result[f"{prefix}_blocks_width_gt{k}"] = copies * sum(
                int(row[f"{prefix}_width_max"]) > k for row in rows
            )
            result[f"{prefix}_blocks_witnesses{k}_gt16"] = copies * sum(
                int(row[f"{prefix}_witnesses{k}"]) > 16 for row in rows
            )
    for prefix in ("A5", "A17"):
        groups = [int(row[f"{prefix}_witness_groups"]) for row in rows]
        result[f"{prefix}_blocks_with_group"] = copies * sum(n > 0 for n in groups)
        result[f"{prefix}_blocks_groups_gt16"] = copies * sum(n > 16 for n in groups)
    return result


if __name__ == "__main__":
    with Path(sys.argv[1]).open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    assert len(rows) == 233 and rows == sorted(rows, key=lambda r: r["block"])
    groups = [
        ("first_117_x1", rows[:117], 1),
        ("remaining_116_x1", rows[117:], 1),
        ("all_x1", rows, 1),
        ("all_x4", rows, 4),
    ]
    results = [summarize(r, copies) for _, r, copies in groups]
    print("quantity", *(name for name, _, _ in groups), sep="\t")
    for key in results[0]:
        print(key, *(r[key] for r in results), sep="\t")
