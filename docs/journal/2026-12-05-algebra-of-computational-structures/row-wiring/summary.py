"""Validate both ledgers by identity; print registered sums and rejection counts."""

import csv
import sys
from pathlib import Path

here = Path(__file__).resolve().parent


def ledger(path):
    with path.open() as source:
        return list(csv.DictReader(source, delimiter="\t"))


def require(condition, message):
    if not condition:
        raise ValueError(message)


rows = ledger(Path(sys.argv[1]) if len(sys.argv) > 1 else here / "by-block.tsv")
prior = ledger(here.parent / "wiring-order" / "by-block.tsv")
require(len(rows) == len(prior) == 233, "incomplete census")
require(len({r["block"] for r in rows}) == len(rows), "repeated block")
for r, p in zip(rows, prior):
    for key, old in [
        ("block", "block"),
        ("n", "pre_rle1_bytes"),
        ("m", "native_terminals"),
        ("words", "words"),
        ("compulsory", "forced_terminals"),
        ("bucket_old_windows", "forced_witnesses16"),
        ("arrival_old_windows", "forced_witnesses16"),
    ]:
        require(r[key] == p[old], f"{r['block']}: {key} differs from prior census")
    require(
        int(r["arrival_old_windows_fit"])
        <= int(r["arrival_old_chains_fit"])
        <= int(r["arrival_old_windows"]),
        "impossible embedding counts",
    )
    require(
        int(r["oriented_bad_windows"]) <= int(r["stable_bad_windows"]),
        "orientation relaxation increased disjoint failures",
    )
    require(int(r["first_begin"]) <= int(r["first_end"]) <= int(r["m"]), "invalid witness")


def emit(label, fn):
    left = sum(fn(r) for r in rows[:117])
    right = sum(fn(r) for r in rows[117:])
    print(label, left, right, left + right, 4 * (left + right), sep="\t")


print("quantity", "first_117", "remaining_116", "x1", "x4_occurrences", sep="\t")
emit("block_visits", lambda r: 1)
emit("anchor_segments", lambda r: 16)
for k in rows[0]:
    if k not in {"block", "first_begin", "first_end", "first_byte", "max_single_bucket_windows"}:
        emit(k, lambda r: int(r[k]))
for k in ["arrival_bad_windows", "stable_bad_windows", "oriented_bad_windows"]:
    emit(f"{k}_blocks_gt16", lambda r: int(r[k]) > 16)
    emit(f"{k}_after_16_cuts", lambda r: max(0, int(r[k]) - 16))

# The exploratory follow-up changes only its two preselected inputs.
followup = ledger(here / "propagation.tsv")
selected = {r["block"] for r in rows if int(r["oriented_bad_windows"]) <= 16}
require({r["block"] for r in followup} == selected, "follow-up selection differs")
lookup = {r["block"]: r for r in followup}
merged = [lookup.get(r["block"], r) for r in rows]
for key in ["stable_bad_windows", "oriented_bad_windows"]:
    for suffix, evaluate in [
        ("windows", lambda r: int(r[key])),
        ("blocks_gt16", lambda r: int(r[key]) > 16),
        ("after_16_cuts", lambda r: max(0, int(r[key]) - 16)),
    ]:
        left = sum(evaluate(r) for r in merged[:117])
        right = sum(evaluate(r) for r in merged[117:])
        print(
            "after_followup_" + key + "_" + suffix,
            left,
            right,
            left + right,
            4 * (left + right),
            sep="\t",
        )
