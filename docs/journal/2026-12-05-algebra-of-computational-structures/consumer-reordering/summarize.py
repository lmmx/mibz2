"""Summarize the two registered block ledgers; x4 repeats each row four times."""

import csv
from pathlib import Path
from statistics import median

HERE = Path(__file__).resolve().parent


def ledger(name):
    with (HERE / name).open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    ids = [r["block"] for r in rows]
    assert len(set(ids)) == 233 and ids == sorted(set(ids))
    return rows


def summarize(rows, fields):
    for field in fields:
        values = [int(r[field]) for r in rows]
        first, second = sum(values[:117]), sum(values[117:])
        print(
            field,
            first,
            second,
            first + second,
            4 * (first + second),
            min(values),
            int(median(values)),
            max(values),
            sep="\t",
        )


def main():
    patches = ledger("patches.tsv")
    native = ledger("native.tsv")
    for p, n in zip(patches, native):
        assert p["block"] == n["block"]
        assert int(p["pending_f16"]) == int(p["arrived_at_witness"]) - int(p["covered_by_16"])
        assert int(n["direct"]) + int(n["stored"]) == int(n["tokens"])
        assert int(n["stored"]) == int(n["occupied_probes"])
        assert int(n["direct"]) - 16 == int(n["empty_probes"])
        assert int(n["peak_pending"]) >= int(p["pending_f16"])
    print("field\tfirst117\tlast116\tdistinct_sum\tx4_sum\tmin\tmedian\tmax")
    summarize(patches, [k for k in patches[0] if k.startswith(("forced", "pending_", "pieces_"))])
    summarize(native, [k for k in native[0] if k not in {"block", "crc32_bzip2"}])


if __name__ == "__main__":
    main()
