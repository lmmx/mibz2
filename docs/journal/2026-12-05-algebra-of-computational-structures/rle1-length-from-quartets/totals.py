"""Recompute the integer tables from the per-block census and prior Open admissions."""

import csv
from pathlib import Path

HERE = Path(__file__).resolve().parent


def rows(path):
    with path.open() as source:
        return [
            {k: int(v) for k, v in row.items()} for row in csv.DictReader(source, delimiter="\t")
        ]


def movement(blocks):
    def total(key):
        return 4 * sum(r[key] for r in blocks)

    shift = total("shipped_shift_source_B")
    legacy = shift + total("shipped_literal_move_B")
    print("schedule\tshift_source_B\tliteral_move_B\tsaved_source_B")
    print("shipped", shift, legacy - shift, 0, sep="\t")
    for label, field in (
        ("fixed256", "fixed256_literal_move_B"),
        ("U", "U_literal_move_B"),
        ("H / late origin", "H_literal_move_B"),
    ):
        assert all(r[field] >= 0 for r in blocks)
        print(label, 0, total(field), legacy - total(field), sep="\t")


def main():
    blocks = rows(HERE / "corpus.tsv")
    route_file = HERE.parent / "return-word-routing" / "open-word-counts.tsv"
    with route_file.open() as source:
        routes = csv.DictReader(source, delimiter="\t")
        admitted = {int(r["block"]): int(r["n"]) for r in routes if r["admitted"] == "1"}
    assert len(blocks) == 431 and len(admitted) == 233
    assert [r["block"] for r in blocks] == list(range(431))
    assert all(r["full_orbit"] and r["sparse_length"] == r["decoded"] for r in blocks)
    open_blocks = [r for r in blocks if r["block"] in admitted]
    assert all(r["pre_rle1"] == admitted[r["block"]] for r in open_blocks)

    for key in (
        "pre_rle1",
        "decoded",
        "runs",
        "run_payload_B",
        "cyclic_quartets",
        "wrapping",
        "accepted",
        "components",
        "singletons",
        "count0",
        "count255",
        "rank_queries",
        "select_queries",
        "bucket_queries",
        "run_fill_B",
    ):
        n = sum(r[key] for r in blocks)
        print(key, "x1", n, "x4", 4 * n)
    for key in ("ordered_peak_H", "headroom_U"):
        print(
            key, "max", max(r[key] for r in blocks), "zero_blocks", sum(r[key] == 0 for r in blocks)
        )
    print("U=H blocks", sum(r["headroom_U"] == r["ordered_peak_H"] for r in blocks))
    print("all blocks x4")
    movement(blocks)
    print("admitted Open blocks x4")
    movement(open_blocks)
    shifted = [r for r in blocks if r["ordered_peak_H"] > 0]
    assert all(
        r["shipped_shift_source_B"] + r["shipped_literal_move_B"] - r["H_literal_move_B"]
        == r["pre_rle1"] - 2 * r["first_accepted_offset"]
        for r in shifted
    )
    print(
        "shifted blocks",
        len(shifted),
        "prefix shorter than suffix",
        sum(2 * r["first_accepted_offset"] < r["pre_rle1"] for r in shifted),
    )
    print("remaining later Read bytes x4", 4 * sum(max(0, r["decoded"] - 262144) for r in blocks))


if __name__ == "__main__":
    main()
