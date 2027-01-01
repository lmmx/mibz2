"""Verify the guard matrix, the hard-limit outcomes and bounded storage scenarios."""

from collections import Counter

from collect import SIZES
from evidence import TARGET, D, read
from pricing import census


def main():
    stock = read(D / "stock.tsv")
    checks = read(D / "checks.tsv")
    timings = [
        row
        for name in ("main", "over", "guards")
        for row in read(D / (name + ".tsv"))
        if row["build"] == "stock"
    ]
    assert len(stock) == 22
    for case in SIZES:
        for layout in "DJ":
            c = [
                row
                for row in checks + timings
                if row["file"] == case and row["layout"] == layout and row["build"] == "stock"
            ]
            exact = {int(r["workers"]) for r in c if r["exact"] == "1"}
            assert exact == {1, 2, 4, 10}
            assert any(r["mode"] == "public" and r["workers"] == "10" for r in c)
            assert any(r["mode"] == "public" and r["workers"] == "4" for r in c)
            for w in (4, 10) if case in ("wikidata", TARGET) else (4,):
                (row,) = [
                    r
                    for r in stock
                    if r["case"] == case and r["layout"] == layout and int(r["w"]) == w
                ]
                n = 12 if case == TARGET and w == 4 else 8
                assert int(row["n"]) == n
                assert int(row["major"]) == 0
                assert float(row["max_rss_kb"]) == max(
                    int(r["rss_kb"])
                    for r in timings
                    if r["file"] == case and r["layout"] == layout and int(r["workers"]) == w
                )
    print("Exact stock D/J at W1,2,4,10 and whole API W4,10 for", len(SIZES), "files")
    print(
        len(stock), "stock cells", len(timings), "calls, no major faults in the timed stock series"
    )
    pressure = Counter((r["mode"], int(r["fallback"])) for r in read(D / "verify.tsv"))
    assert pressure == {("grow", 0): 12, ("limited", 1): 12, ("refuse", 1): 12}
    print("Pressure counts", dict(pressure))
    for w in (4, 10):
        frames = min(1724, 5 * w) * (900000 * 27 // 100 // 1024 + 98)
        print(
            "W",
            w,
            "joined frame slab",
            frames * 2048,
            "other",
            (frames + w * (900016 // 2048 + 257)) * 2048,
            "bytes",
        )
    g = census()
    m = sum(x["m"] for x in g.values())
    print(
        "Rank logical tape bytes",
        2 * m,
        "largest current rank table",
        4 * max(x["m"] for x in g.values()),
    )
    for phase in ("main", "over"):
        sums = read(D / f"service-{phase}.tsv")
        assert {int(r["prep_limit"]) for r in sums} == {962315200}
        assert all(int(r["rank_bytes"]) == 835165292 for r in sums)
    print("All primary traced calls used the same measured 962315200-byte reservation")


if __name__ == "__main__":
    main()
