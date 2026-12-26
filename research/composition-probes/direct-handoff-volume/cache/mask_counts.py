#!/usr/bin/env python3
"""Count masked lanes independently of Callgrind, retaining block correspondence."""

from pathlib import Path
import sys

from collect import P, inputs, local
import read_s as old


def counts(out):
    """One count per file after checking every recovered block in both builds."""
    manifest = (P / "results-S/blocks.txt").read_text().splitlines()
    enabled = {}
    print("lanes file layout blocks links bands fast sites[3] enabled[3] count sha256")
    for item in local.COUNTED:
        ident = next(row.split()[-1] for row in manifest if row.startswith(f"blocks {item} "))
        first = None
        for layout in local.LAYOUTS:
            d = out / f"mask-{layout}"
            assert inputs.digest(d / item) == ident
            rows = list(old.parse_blocks(d / item))
            assert len(rows) == old.SIZES[item]
            selected = [r for r in rows if r["recovered"]]
            lane_file = d / f"{item}.lanes"
            records = [list(map(int, line.split())) for line in lane_file.read_text().splitlines()]
            if first is not None:
                assert records == first
            else:
                first = records
            for row, record in zip(selected, records, strict=True):
                links, bands, fast, a, b, c, left, right, short = record
                assert (links, bands) == (row["links"], row["bands"])
                assert a == b and 0 <= a <= left <= 8 * a and 0 <= right <= left
                assert 0 <= c <= short <= 7 * c
                assert a + c <= fast <= bands <= links
                assert left + right + short <= links
            sums = [sum(column) for column in zip(*records, strict=True)]
            count = sum(sums[-3:])
            print("lanes", item, layout, len(records), *sums, count, inputs.digest(lane_file))
            enabled[item] = count
    print(
        "forecast ×1",
        enabled["wikidata"] == 2865004,
        "held",
        2000000 <= enabled["held-256"] <= 5000000,
    )
    return enabled


if __name__ == "__main__":
    assert __debug__
    counts(Path(sys.argv[1]) / "out")
