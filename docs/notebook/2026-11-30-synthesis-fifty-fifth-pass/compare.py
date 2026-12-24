"""Compare table sizes at fixed anchors, payload and directory on the registered split."""

import csv
import hashlib
from pathlib import Path

PROBES = Path(__file__).resolve().parents[3] / "research/permutation-product-probes"
FAMILIES = ("fbucket_top1", "prefix_12pct", "top_2gram", "top_3gram")


def read_rows(probe, digest):
    path = PROBES / probe / "data/census.tsv"
    assert hashlib.sha256(path.read_bytes()).hexdigest() == digest
    with path.open() as stream:
        return {
            (int(row["block"]), row["family"]): row
            for row in csv.DictReader(stream, delimiter="\t")
            if row["primary"] == "1" and row["d"] == "2"
        }


def report(rows, family, split):
    totals = dict.fromkeys(("direct", "wide", "packed", "minimum"), 0)
    wide_wins = 0
    packed_wins = 0
    max_bands = 0
    max_words = 0
    for row in rows:
        bands = int(row["b_bal"])
        entries = int(row["distinct_words"])
        direct = 4 * int(row["m"])
        wide = 16 * bands
        packed = 12 * bands
        shared = int(row["dict_bytes"]) + 8 * entries
        assert 0 < bands < 65536 and 256 + entries <= 65536
        max_bands = max(max_bands, bands)
        max_words = max(max_words, entries)
        wide_wins += wide < direct
        packed_wins += packed < direct
        totals["direct"] += shared + direct
        totals["wide"] += shared + wide
        totals["packed"] += shared + packed
        totals["minimum"] += shared + min(packed, direct)
    sizes_mb = [f"{size / 1e6:.3f}" for size in totals.values()]
    print(family, split, len(rows), max_bands, max_words, wide_wins, packed_wins, *sizes_mb)


def main():
    prior = read_rows(
        "return-bands-balanced",
        "f95e5bcc355ed3a0c9bd2392819cf289b5768b974035c22168e97b986ce2af5c",
    )
    sparse = read_rows(
        "return-bands-sparse-limits",
        "b790817c7480c4d03df20bd05e3462a56ca952f04d880595858d74230b80c9ff",
    )
    common = prior.keys() & sparse.keys()
    assert len(common) == 466
    for key in common:
        assert all(value == sparse[key][field] for field, value in prior[key].items())

    print(
        "family split blocks max_B max_words wide_wins packed_wins "
        "direct_MB wide_MB packed_MB minimum_MB"
    )
    for family in FAMILIES:
        for held, split, count in (("0", "train", 117), ("1", "held", 116)):
            rows = [
                row
                for (_, name), row in sparse.items()
                if name == family and row["held_out"] == held
            ]
            assert len(rows) == count
            report(rows, family, split)


if __name__ == "__main__":
    main()
