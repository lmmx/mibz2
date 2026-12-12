"""All decode arms checked before accounting."""

import csv
import sys
from statistics import median
from collections import defaultdict


def letters(path):
    with open(path) as f:
        a = list(csv.DictReader(f))
    rows = defaultdict(list)
    for r in a:
        rows[r["mode"]].append({k: int(v) for k, v in r.items() if k != "mode"})
    nr = len(next(iter(rows.values())))
    assert all(len(v) == nr for v in rows.values())
    assert (
        len(
            set(
                (r["bytes"], r["fold"], r["workers"], r["ring"], r["copies"]) for r in a
            )
        )
        == 1
    )
    print(
        path,
        "rounds",
        nr,
        "workers",
        a[0]["workers"],
        "ring",
        a[0]["ring"],
        "bytes",
        a[0]["bytes"],
        "fold",
        a[0]["fold"],
    )
    print(
        "mode wall min max layout summed_offset summed_ring summed_window deferred highMB previews previewB calls"
    )
    for c, v in rows.items():

        def get(k):
            return median(y[k] for y in v)

        print(
            c,
            *(
                f"{x / 1e6:.3f}"
                for x in (
                    get("wall_ns"),
                    min(y["wall_ns"] for y in v),
                    max(y["wall_ns"] for y in v),
                    get("layout_ns"),
                    get("offset_wait_ns"),
                    get("ring_wait_ns"),
                    get("window_wait_ns"),
                )
            ),
            get("deferred"),
            round(get("high") / 1e6, 3),
            get("previews"),
            get("preview_len"),
            get("calls"),
        )

    def wait(r):
        return r["offset_wait_ns"] + r["ring_wait_ns"]

    if "0" in rows and "P" in rows:
        print(
            "0 minus P paired median offset+ring wait",
            round(
                median((wait(a) - wait(b)) / 1e6 for a, b in zip(rows["0"], rows["P"])),
                3,
            ),
        )
    for c in "AP4":
        for b in "04OA":
            if c == b or c not in rows or b not in rows:
                continue
            d = [(v["wall_ns"] - u["wall_ns"]) / 1e6 for u, v in zip(rows[c], rows[b])]
            print(
                b,
                "minus",
                c,
                "paired median",
                round(median(d), 3),
                "positive",
                sum(x > 0 for x in d),
                "of",
                nr,
            )


for arg in sys.argv[1:]:
    letters(arg)
