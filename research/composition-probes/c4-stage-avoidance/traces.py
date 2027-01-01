"""Verify complete family records without the corpus, git history or rustc."""

import hashlib
import lzma
import struct
from collections import Counter

from record import WIKI, D, read


def family(trace, r):
    """Verify one block’s family boundaries, counts and address footprints."""
    n, m = r["n"], r["m"]
    assert 0 < m <= n <= 900000
    assert 0 <= r["primary"] < n
    total = Counter()
    widths = []
    ranges = []
    edge = 0
    adjacent = False
    pairs = []
    for j, (idx, e, z, d, h, w, a, runs, end, added) in enumerate(
        struct.iter_unpack("<10I", trace)
    ):
        assert j == idx and edge <= e and e + d <= n and z + d <= n and d > 0 and h > 0
        if j:
            assert (e == edge) == adjacent
        edge = e + d
        adjacent = end > 0
        assert added <= a <= min(256, runs) and 0 < a <= runs <= d
        assert w <= len(widths)
        if w == len(widths):
            widths.append(h)
            pairs.append(0)
            assert added == a
        assert h == widths[w]
        pairs[w] += added
        assert a <= pairs[w] <= r["sigma"]
        ranges.extend(((e, e + d), (z, z + d)))
        total["groups"] += 1
        total["steps"] += h
        total["reached"] += d
        total["area"] += d * h
        total["distinct"] += a
        total["runs"] += runs
        total["single_letter_groups"] += a == 1
        total["single_letter_width"] += (a == 1) * d
        total["singleton_width_groups"] += d == 1
        total["singleton_steps"] += (d == 1) * h
        total["max_depth"] = max(h, total["max_depth"])
        total["max_width"] = max(d, total["max_width"])
        total["long_visits"] += (h >= 16) * d
        total["long_mass"] += (h >= 16) * h * d
        total["batches"] += (d + 7) // 8
        total["primary_moved"] += z <= r["primary"] < z + d
        total[("boundary_end", "boundary_inside", "boundary_exit")[end]] += 1
    assert not adjacent
    last = 0
    for x, y in sorted(ranges):
        assert last <= x < y
        last = y
    total.update(
        words=len(widths),
        word_bytes=sum(widths),
        pairs=sum(pairs),
        pair_bytes=sum((h + 1) * a for h, a in zip(widths, pairs)),
    )
    for k in "groups steps reached area distinct runs single_letter_groups single_letter_width singleton_width_groups singleton_steps max_depth max_width long_visits long_mass batches primary_moved boundary_end boundary_inside boundary_exit words word_bytes pairs pair_bytes".split():
        assert total[k] == r[k], (k, total[k], r[k])
    assert total["reached"] == r["crossings"] <= min(m, n - m)
    assert total["area"] == n - m
    assert total["word_bytes"] <= total["steps"] <= n - m
    assert total["pair_bytes"] <= n - m + r["crossings"]
    assert total["primary_moved"] <= 1
    for k, size in (("lines4", 16), ("lines8", 8), ("pages4", 1024), ("pages8", 512)):
        u = k.replace("lines", "union").replace("pages", "upages")
        assert (m + size - 1) // size <= r[k] <= r[u] <= (n + size - 1) // size
        assert (m + r["crossings"] + size - 1) // size <= r[u]


def check():
    """Verify the trace archive against every output position in both layouts."""
    raw = read(D / "geometry.tsv")
    heads = read(D / "columns.tsv")
    assert len(heads) == len(raw) == 2592

    def key(r):
        return r["case"], r["layout"], int(r["place"])

    source = {key(r): r for r in heads}
    rows = {key(r): r for r in raw}
    assert len(source) == len(rows) == len(raw) and source.keys() == rows.keys()
    count = Counter()
    for (name, l, i), row in rows.items():
        header = source[name, l, i]
        count[name, l] += 1
        assert {**row, "layout": "D"} == rows[name, "D", i]
        assert {**header, "layout": "D"} == source[name, "D", i]
        r = {k: int(v) for k, v in row.items() if k not in ("case", "layout", "family_sha256")}
        assert all(row[k] == header[k] for k in ("n", "m", "strips"))
        assert int(header["literals"]) + r["crossings"] == r["m"]
        assert int(header["long_count"]) == r["long_visits"]
        assert int(header["long_bytes"]) == r["long_mass"] + r["long_visits"]
        assert (
            r["zero"] <= r["edits"]
            and r["n"] - r["edits"] <= r["output"] <= r["n"] + 254 * r["edits"]
        )
        if name == "wikidata-x4":
            assert {**row, "case": "wikidata", "place": str(i % 431)} == rows[
                "wikidata", l, i % 431
            ]
            assert header["data_sha256"] == source["wikidata", l, i % 431]["data_sha256"]
    assert count == Counter({(name, l): n for name, n in zip(WIKI, (928, 232, 136)) for l in "DJ"})
    for name in WIKI[1:]:
        q = read(D / (name + "-questions.tsv"))
        assert len(q) == count[name, "D"]
        assert len((D / (name + "-questions.sha256")).read_text().splitlines()) == sum(
            int(r["eligible"]) for r in q
        )
        total = coverage = 0
        last = -1
        with lzma.open(D / (name + ".xz"), "rb") as stream:
            for t in q:
                i = int(t["place"])
                assert last < i
                last = i
                r = rows[name, "D", i]
                assert all(t[k] == r[k] for k in ("m", "pairs", "max_occ"))
                assert t["K"] == r["crossings"] and int(t["eligible"]) == (
                    int(r["max_occ"]) <= 524288 and int(r["pairs"]) <= 7935
                )
                g = int(r["groups"])
                trace = stream.read(40 * g)
                assert (
                    len(trace) == 40 * g and hashlib.sha256(trace).hexdigest() == r["family_sha256"]
                )
                family(
                    trace,
                    {
                        k: int(v)
                        for k, v in r.items()
                        if k not in ("case", "layout", "family_sha256")
                    },
                )
                total += g
                coverage += int(r["crossings"])
            assert not stream.read(1)
        print(
            name,
            len(q),
            "blocks",
            total,
            "families",
            coverage,
            "crossings verified in archived records",
        )
    print("All 2592 headers and trace digests agree by position, layout and copy.")


if __name__ == "__main__":
    check()
