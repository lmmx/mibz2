"""Audit the checked-in evidence locally. This runs no decoder or hardware job."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
from statistics import mean, median

from receipts import RES, ROOT
import score


def read(name):
    with (RES / name).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def total(rows, key):
    return sum(int(r[key]) for r in rows)


def census():
    rows = read("blocks.tsv")
    for name, n, decoded in [("wikidata", 431, 209700196), ("text", 8, 7937675)]:
        items = [r for r in rows if r["corpus"] == name]
        assert sorted(int(r["block"]) for r in items) == list(range(n))
        assert total(items, "result") == decoded
        print(name, Counter(r["route"] for r in items))
    for s in read("objects.tsv"):
        key = s["field"]
        seq = [int(r[key]) for r in rows if r[key] != "-" and
               (r["corpus"], r["route"]) == (s["corpus"], s["route"])]
        assert (len(seq), sum(seq), min(seq), median(seq), sorted(seq)[(95*len(seq)-1)//100],
                max(seq)) == tuple(float(s[k]) for k in "blocks total min median p95 max".split())
    prior = ROOT / "docs/journal/2026-12-29-evacuation-census/blocks.tsv"
    with prior.open() as f:
        old = {r["block"]: r for r in csv.DictReader(f, delimiter="\t")}
    tour = [r for r in rows if r["m"] != "-"]
    assert len(tour) == len(old) == 233
    for r in tour:
        p = old.pop(r["block"])
        assert (p["settled"], p["pages"]) == (r["evac"], r["pages"])
    assert total(tour, "long") == 1708133 and total(tour, "evac") == 8143013
    assert total(tour, "m") == 26567581
    rank = [{k: int(v) for k, v in r.items() if v.isdigit()} for r in rows if r["route"] == "rank"]
    assert len(rank) == 232
    assert total(rank, "slot_union") == total(rank, "queue_lines") * 64
    assert total(rank, "issued") == 32*(total(rank, "thin_runs")+total(rank, "split"))
    assert total(rank, "payload") == total(rank, "codes_bytes") == 2*total(rank, "m")
    room = 900000 + 16 + 524288
    for r in rank:
        assert r["max_page_bytes"] == 512*(r["m"]//256 + 98)
        assert r["max_page_bytes"] <= min(r["n"], r["queued_bytes"], room-r["n"]-16)
    fit = [r for r in rank if r["max_page_bytes"] <= min(r["n"], r["table"])
           and r["table"] <= r["n"] + 16]
    assert [r["block"] for r in rank if r not in fit] == [41, 56]
    print("By size only, output shared with queues",
          sum(r["table"]+r["queued_bytes"] <= room for r in rank), "of", len(rank))
    print("Overlay reservation reduction in bytes", sum(
        max(r["table"], 68*r["strips"]+48) - max(r["max_page_bytes"], 68*r["strips"]+48)
        for r in fit))
    for name, part, recovery, count in [("q", rank, "intact_retry", 3), ("overlay", fit, "rewire_retry", 4)]:
        witness = read(name+"-witness.tsv")
        a = witness[0]
        assert a["input"] == "wikidata" and int(a["queued"]) == len(rank)
        assert len(part) == int(a["attempted"]) == int(a["chased"]) == int(a["finished"])
        assert total(part, "max_page_bytes") == int(a["reserved_bytes"])
        assert total(tour, "evac")-total(part, "evac") == int(a["evacuated"])
        assert total(witness, recovery) == count
        print(name, "covered links", total(part, "m"), "copies removed", total(part, "evac"))
    spans = read("span.tsv")
    lookup = {(r["corpus"], r["block"]): r for r in rows}
    for r in spans:
        b = lookup[r["corpus"], r["block"]]
        assert r["rows"] == (b["m"] if r["corpus"] == "wikidata" else b["n"])
        if r["issued"] != "-":
            assert int(r["issued"]) == sum(int(r[k]) for k in ("rows", "overrun", "idle"))
            assert int(r["issued"]) == int(r["lanes"]) * 32 * int(r["quanta_rounds"])
    for route in ("rank", "runs"):
        part = [r for r in spans if r["route"] == route]
        fields = ["rows", "span_lower"] + (["issued", "overrun", "idle"] if route == "rank" else [])
        print(route, len(part), "max path", max(int(r["max_path"]) for r in part),
              {k: total(part, k) for k in fields})
    v = sorted(r["core_objects"] for r in rank)
    sample = [sorted(rank, key=lambda r: r["m"])[(2*i+1)*len(rank)//20] for i in range(10)]
    print("rank inventory MiB, ten mean, largest ten, ten deciles",
          *(round(t / 2**20, 3) for t in (10*mean(v), sum(v[-10:]), total(sample, "core_objects"))))
    print("sample blocks", [r["block"] for r in sample])


def projections():
    for prefix in ("", "overlay-"):
        sums = defaultdict(Counter)
        for r in read(prefix+"cache.tsv"):
            group = sums[r["case"], r["cores"], r["mapping"]]
            numbers = {k: int(v) for k, v in list(r.items())[4:]}
            assert sum(numbers[k] for k in ("L1", "L2", "L3", "DRAM")) == numbers["line_acc"]
            if r["stage"] == "ALL":
                assert numbers == group
            else:
                group.update(numbers)
        for r in read(prefix+"transfers.tsv"):
            entry = sums.pop((r["case"], r["cores"], r["mapping"]))
            if r["mapping"] != "stream":
                assert int(r["fills"]) == entry["DRAM"]
        assert not sums
    groups = defaultdict(dict)
    for row in read("callgrind.tsv"):
        groups[row["arm"], row["corpus"]][row["scope"]] = row
    assert len(groups) == 12
    for (_, key), group in groups.items():
        exclusive = [v for k, v in group.items() if k != "ALL" and not k.startswith("entry_")]
        for k in list(group["ALL"])[4:]:
            assert total(exclusive, k) == int(group["ALL"][k])
        if key == "wikidata":
            assert group["entry_ranks"]["calls"] == group["entry_front"]["calls"] == "232"
        else:
            assert group["entry_lf"]["calls"] == "8"
    print("Cache stage totals and 12 whole-process simulated counter ledgers agree")


def decisions():
    assert read("overlay-exact.tsv") == read("q-exact.tsv")
    exact = read("q-exact.tsv")
    assert len(exact) == 79 and sum(r["result"] != "ok" for r in exact) == 54
    inputs = {r[0]: (r[2], r[3]) for r in csv.reader((RES/"inputs.tsv").read_text().splitlines(),
                                                      delimiter="\t")}
    assert len(inputs) == 9
    assert all(inputs[r["input"]] == (r["bytes"], r["sha256"]) for r in exact[:9])
    hashes = {}
    for r in read("physical.tsv"):
        assert r["hash"] == hashes.setdefault(r["corpus"], r["hash"])
    builds = {}
    for name in ("q", "overlay"):
        for b in read(name+"-builds.tsv"):
            assert b == builds.setdefault(b["arm"], b)
        raw = read(name+"-runs.tsv")
        assert len(raw) == 652 and sum(r["round"] == "-1" for r in raw) == 44
        for r in raw:
            assert (r["out"], r["hash"]) == (inputs[r["corpus"]][0], hashes[r["corpus"]])
        groups = score.load(RES / (name+"-runs.tsv"), name)
        expected = score.summary(groups)
        actual = read(name+"-summary.tsv")
        assert [[str(v) for v in row] for row in expected] == [list(r.values()) for r in actual]
        for metric in ("wall", "cpu"):
            def passes(r):
                ratio = float(r["ratio"])
                return ratio < 1 if r["threads"] == "4" else ratio <= .95 and float(r["hi"]) < 1
            cells = [r for r in actual if r["metric"] == metric and r["corpus"] == "wikidata"]
            assert len(cells) == 4 and not all(map(passes, cells))
        print(name, "304 measured pairs, 22 warmup pairs, all intervals reproduced, gate missed")
    assert len(builds) == 6


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Audit needs assertions enabled")
    census()
    projections()
    decisions()
