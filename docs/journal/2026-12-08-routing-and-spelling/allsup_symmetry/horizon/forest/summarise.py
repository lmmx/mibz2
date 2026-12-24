"""Separate lookups, dependency depth, traffic and storage in the two-ended check."""

import csv, sys
from pathlib import Path


def rows(file):
    with open(file) as f:
        return [{k: int(v) for k, v in r.items()} for r in csv.DictReader(f)]


here = Path(__file__).resolve().parent
results = rows(sys.argv[1])
before = rows(here.parents[1] / "leap/forest/forest.csv")
runs = 15141602
assert len(results) == len(before) == 466
for row, base in zip(results, before):
    assert all(row[k] == base[k] for k in ("block", "crc", "m", "ones"))
    assert row["marker"] == base["sep"] and row["build"] == base["build_bytes"]
    assert row["singletons"] == base["singleton_edges"]
    assert row["front"] + row["back"] == base["decoded"] and row["pairs"] == row["m"] // 2
    assert (
        row["all12"]
        == row["build"] - 20 * row["ones"]
        <= row["leaf12"]
        == row["build"] - 20 * row["leaves"]
    )
    row.update({k: base[k] for k in ("steps", "lookups", "maxjump", "maxdepth", "unary")})

summary = []
for sep in (58, 44):
    rr = [r for r in results if r["marker"] == sep]
    assert [r["block"] for r in rr] == list(range(233))

    def total(key):
        return sum(r[key] for r in rr)

    out = {"marker": sep}
    out.update(
        {
            k: total(k)
            for k in (
                "unary",
                "ones",
                "leaves",
                "m",
                "singletons",
                "steps",
                "lookups",
                "maxjump",
                "maxdepth",
                "front",
                "back",
                "pairs",
            )
        }
    )
    out["reads"] = total("m") - len(rr)
    out["proxy"] = out["reads"] + out["steps"] + out["lookups"]
    for k in ("proxy", "reads", "pairs"):
        out[k + "_per_run"] = f"{out[k] / runs:.6f}"
    peak = max(rr, key=lambda b: b["build"])
    for k in ("block", "build", "ones", "leaves", "leaf12", "all12"):
        out["peak_" + k] = peak[k]
    for k in ("leaf12", "all12"):
        b = max(rr, key=lambda b: b[k])
        out[k + "_peak_block"] = b["block"]
        out[k + "_peak"] = b[k]
    for arm in ("old", "xor"):
        for c in ("256", "2M"):
            k = arm + "_" + c
            out[k] = sum(total(k + "_" + s) for s in ("store", "edge", "word", "output"))
    summary.append(out)
write = csv.DictWriter(sys.stdout, fieldnames=summary[0].keys(), lineterminator="\n")
write.writeheader()
write.writerows(summary)
