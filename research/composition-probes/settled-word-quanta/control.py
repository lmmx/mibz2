"""Reproduce F0 counts. Do not use held rows to design or tune candidates."""
import csv
import hashlib
import json
from collections import Counter

from lab import FLAGS, HOME, digest

TRAIN = 117


def rows(corpus="wikidata", layout="D"):
    folder = HOME / f"trace-{corpus}-{layout}"
    with (folder / "rows.tsv").open() as f:
        return [dict(zip(row, map(int, row.values()))) for row in csv.DictReader(f, delimiter="\t")]


def total(rows):
    r = Counter()
    for row in rows:
        r.update(row)
    return r


def oracle():
    records = rows()
    assert all(records == rows(layout=k) for k in FLAGS)
    train = [r for r in records if 1 <= r["open"] <= TRAIN]
    all_open = [r for r in records if r["open"]]
    assert [r["open"] for r in all_open] == list(range(1, len(all_open) + 1))
    assert len(train) == TRAIN
    assert all(r["program_bytes"] == r["crc_bytes"] == r["crc_steps"] * 64 + r["crc_tail"]
               for r in all_open)
    assert all(r["start"] == q["start"] + q["bytes"] for q, r in zip(records, records[1:]))
    assert all(r["edit_visits"] == r["edit_words"] for r in all_open)
    a = total(all_open)
    x = total(train)
    fields = ("program_bytes crc_bytes visits long long_bytes hits edit_words front_accepts").split()
    print(json.dumps({
        "control": dict(blocks=len(records), programs=len(all_open), bytes=total(records)["bytes"],
                        **{k: a[k] for k in fields}),
        "training_counts": {k: x[k] for k in x if k not in
                            "i crc start bit bits end_bit open".split()},
        "training_ratios": dict(over64=x["over64"] / x["long"],
                                checked_long=x["checked_long"] / x["long"],
                                grouped_crc=x["crc_groups"] * 64 / x["crc_bytes"],
                                scan=x["scan_bytes"] / x["program_bytes"]),
        "traces": {
            layout: dict(rows=digest(path / "rows.tsv"),
                         ordered_dictionary_and_pages=hashlib.sha256(
                             b"".join(bytes.fromhex(digest(path / f"{r['open']:04}.bin"))
                                      for r in all_open)).hexdigest())
            for layout in FLAGS for path in [HOME / f"trace-wikidata-{layout}"]
        }
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    oracle()
