"""Summarise logical retention and necessary indexing, not processor time."""

import csv
from pathlib import Path

ROOT = Path(__file__).resolve().parent
LIMIT = 256 * 1024


def rows(name):
    """Load every original block, with one exact row per input."""
    with (ROOT / name).open() as f:
        data = [{k: int(v) for k, v in row.items()} for row in csv.DictReader(f, delimiter="\t")]
    assert [r["block"] for r in data] == list(range(431))
    assert sum(r["n"] for r in data) == 209706557
    return data


def report():
    """Compare the new layouts to the original dense-count rule."""
    dense = rows("lines.tsv")
    layouts = [rows(f"slots{w}.tsv") for w in (16, 32, 64)]

    def updates(data):
        return sum(r["debits"] + r["credits"] for r in data)

    for label, w, data in zip(
        ("dense", "16", "32", "64"), (64, 16, 32, 64), (dense, *layouts), strict=True
    ):
        for a, b in zip(dense, data, strict=True):
            assert all(a[k] == b[k] for k in ("n", "writes", "copies"))
            slots = b["peak_lines"]

            def rounded(x):
                return (x + 63) // 64 * 64

            tiles = (b["n"] + w - 1) // w
            expected = (
                slots * 64 + tiles * 4
                if label == "dense"
                else rounded(w * slots) + rounded(slots * 4) + rounded(tiles * 2)
            )
            assert b["bytes_with_counts"] == expected
        peak = max(r["bytes_with_counts"] for r in data)
        excess = sum(r["bytes_with_counts"] > LIMIT for r in data)
        print(
            label,
            "peak",
            peak,
            "over",
            excess,
            "updates",
            updates(data),
            "ratio",
            round(updates(data) / updates(dense), 4),
            "area",
            round(sum(r["line_area"] for r in data) / sum(r["retain_area"] for r in data), 5),
            "meets",
            not excess and 2 * updates(data) <= 3 * updates(dense),
        )
    envelope = [min(r["bytes_with_counts"] for r in block) for block in zip(*layouts, strict=True)]
    print("best per block peak", max(envelope), "over", sum(x > LIMIT for x in envelope))


if __name__ == "__main__":
    report()
