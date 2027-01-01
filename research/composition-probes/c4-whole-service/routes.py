"""Descriptive comparison at fixed block indices. No independence of blocks assumed."""

from collections import defaultdict
from statistics import median

from evidence import TARGET, D, read, tsv
from timeline import REF, parse


def report():
    for phase in ("main", "over"):
        for layout in "DJ":
            rows = read(D / (phase + ".tsv"))
            by_index = defaultdict(lambda: defaultdict(list))
            for row in rows:
                if row["layout"] != layout or row["build"] == "stock" or row["extra"] != "0":
                    continue
                _, jobs = parse(D / row["trace"], TARGET, 0, int(row["prep"]))
                for x in jobs:
                    if not x["rank_path"]:
                        continue
                    cell = ("prepaid" if int(row["prep"]) else "fresh") + (
                        "_direct" if x["direct"] else "_queued"
                    )
                    by_index[x["i"]][cell].append(x)
            assert len(by_index) == 928
            cells = ["fresh_direct", "fresh_queued", "prepaid_direct", "prepaid_queued"]
            for left, right in [(0, 2), (1, 3), (0, 1), (2, 3)]:
                a, b = cells[left], cells[right]
                ids = [i for i, c in by_index.items() if c[a] and c[b]]
                assert len(ids) > 0
                out = dict(
                    phase=phase,
                    layout=layout,
                    A=a,
                    B=b,
                    matched=len(ids),
                    observations_a=sum(len(by_index[i][a]) for i in ids),
                    observations_b=sum(len(by_index[i][b]) for i in ids),
                )
                # Median per block per cell, then normalize the sum on common support.
                for name, fields, unit in (
                    ("front_ns_per_visit", ["front", "rank"], "m"),
                    ("chase_ns_per_visit", ["chase"], "m"),
                    ("spell_ns_per_byte", ["spell"], "bytes"),
                    ("crc_ns_per_byte", ["crc"], "bytes"),
                    ("post_ns_per_byte", ["chase", "spell", "crc"], "bytes"),
                ):
                    units = sum(
                        REF[TARGET][i]["m"] if unit == "m" else by_index[i][a][0]["size"]
                        for i in ids
                    )

                    def value(cell):
                        return (
                            sum(
                                median(sum(x[k] for k in fields) for x in by_index[i][cell])
                                for i in ids
                            )
                            / units
                        )

                    x, y = value(a), value(b)
                    out[name + "_a"] = round(x, 7)
                    out[name + "_b"] = round(y, 7)
                    out[name + "_diff"] = round(x - y, 7)
                yield out


if __name__ == "__main__":
    tsv(D / "routes.tsv", report())
