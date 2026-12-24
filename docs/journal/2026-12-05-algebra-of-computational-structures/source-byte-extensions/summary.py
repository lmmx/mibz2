"""Check the new ledger against wiring-order/by-block.tsv and print the frozen split."""

import csv
import sys
from pathlib import Path

ARMS = ("native", "rules", "source", "bigrams", "union")
BASE_FIELDS = {
    "lap": "pre_rle1_bytes",
    "returns": "native_terminals",
    "old_ends": "forced_terminals",
    "old_windows": "forced_witnesses16",
}


def require(ok, explanation):
    if not ok:
        raise ValueError(explanation)


def read(path):
    with Path(path).open() as stream:
        return list(csv.DictReader(stream, delimiter="\t"))


def checked_by_arm(path, original):
    original_rows = read(original)
    ids = [row["block"] for row in original_rows]
    require(len(ids) == len(set(ids)) == 233 and ids == sorted(ids), "invalid baseline block IDs")
    prior = {row["block"]: row for row in original_rows}
    by_arm = {arm: {} for arm in ARMS}
    for record in read(path):
        block, arm = record.pop("block"), record.pop("arm")
        require(
            arm in by_arm and block in prior and block not in by_arm[arm],
            f"unexpected or duplicate {block}/{arm}",
        )
        row = {name: int(value) for name, value in record.items()}
        prefix = f"{block}/{arm}"
        require(all(value >= 0 for value in row.values()), f"{prefix} negative count")
        for field, old_field in BASE_FIELDS.items():
            require(
                row[field] == int(prior[block][old_field]), f"{prefix} {field} control mismatch"
            )
        require(row["bridged"] + row["ends"] == row["old_ends"], f"{prefix} gap accounting")
        require(
            row["old_windows_lost"] <= row["old_windows"]
            and row["old_windows_with_pair_witness"] <= row["old_windows"],
            f"{prefix} old intervals",
        )
        require(
            row["old_windows"] - row["old_windows_lost"] <= row["windows"] <= row["old_windows"],
            f"{prefix} repacked single-gap windows",
        )
        require(
            row["pair_windows_after_16_cuts"] == max(0, row["pair_windows"] - 16),
            f"{prefix} cut accounting",
        )
        require(
            row["added_offsets_B"] == 4 * row["added_words"]
            and row["added_payload_B"] >= 2 * row["added_words"],
            f"{prefix} dictionary layout",
        )
        require(row["ends"] <= row["returns"] <= row["lap"], f"{prefix} cyclic extents")
        by_arm[arm][block] = row
    require(all(set(group) == set(ids) for group in by_arm.values()), "incomplete ledger")
    for block in ids:
        native, rules, source, bigrams, union = (by_arm[arm][block] for arm in ARMS)
        require(
            native["bridged"]
            == native["old_windows_lost"]
            == native["added_words"]
            == native["added_payload_B"]
            == 0,
            f"{block} native baseline",
        )
        require(
            native["pair_windows"] == source["pair_windows"] == bigrams["pair_windows"]
            and rules["pair_windows"] == union["pair_windows"],
            f"{block} pair basis",
        )
        for field in ["added_words", "added_payload_B"]:
            parts = [r[field] for r in (rules, source, bigrams)]
            require(max(parts) <= union[field] <= sum(parts), f"{block} union {field}")
        require(
            union["ends"] <= min(r["ends"] for r in (rules, source, bigrams)), f"{block} union gaps"
        )
    return ids, by_arm


def summarize(rows, copies):
    totals = {field: copies * sum(row[field] for row in rows) for field in rows[0]}
    totals["dictionary_B"] = totals["added_payload_B"] + totals["added_offsets_B"]
    totals["visits"] = copies * len(rows)
    totals["visits_single_windows_gt16"] = copies * sum(r["windows"] > 16 for r in rows)
    totals["visits_pair_windows_gt16"] = copies * sum(r["pair_windows"] > 16 for r in rows)
    for field in ("ends", "windows", "pair_windows"):
        totals[field + "_min_per_visit"] = min(r[field] for r in rows)
        totals[field + "_max_per_visit"] = max(r[field] for r in rows)
    return totals


def main(ledger, original):
    ids, rows = checked_by_arm(ledger, original)
    split = [(ids[:117], 1), (ids[117:], 1), (ids, 1), (ids, 4)]
    print("arm", "quantity", "first_117_x1", "remaining_116_x1", "all_x1", "all_x4", sep="\t")
    for arm in ARMS:
        totals = [summarize([rows[arm][i] for i in selected], copies) for selected, copies in split]
        for field in totals[0]:
            print(arm, field, *(part[field] for part in totals), sep="\t")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: summary.py by-block.tsv ../wiring-order/by-block.tsv")
    main(sys.argv[1], sys.argv[2])
