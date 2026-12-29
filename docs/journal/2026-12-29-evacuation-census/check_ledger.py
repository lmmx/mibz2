"""Audit the committed arithmetic and joins without corpus files or NumPy."""
from pathlib import Path
import csv

HERE = Path(__file__).resolve().parent
RESEARCH = HERE.parents[2] / "research"


def rows(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def audit():
    ledger = rows(HERE / "blocks.tsv")
    cost = {int(x["block"]): int(x["evac_codes"])
            for x in rows(RESEARCH/"cost-map/results/block-costs.tsv") if x["is_open"] == "1"}
    dst = {int(x["block"]): tuple(int(x[k]) for k in ("loads", "stores", "bytes"))
           for x in rows(RESEARCH/"distillate/results/footprint-233.tsv") if x["stage"] == "evac"}
    assert len(ledger) == 233 and {int(x["block"]) for x in ledger} == cost.keys() == dst.keys()
    page_deltas, route_deltas = {}, {}
    for record in ledger:
        x = {k: int(v) for k, v in record.items() if v and not k.endswith("_trigger")}
        b, plain, page, settled = (x[k] for k in ("block", "plain", "page_only", "settled"))
        assert plain == cost[b]
        assert plain-page == x["plain_minus_page"] and plain-settled == x["plain_minus_settled"]
        if plain != page:
            assert record["plain_trigger"] == "long" and x["long_margin"] < 0
            assert x["page_at"] == x["plain_at"]+1
            assert plain-page == x["count"]-x["long_index1"] > 0
            page_deltas[b] = plain-page
        if plain != settled:
            assert x["shift"] != 0
            margin = x["entry_margin"]
            if x["plain_at"] < x["settled_at"]:
                assert margin < 0 <= margin-x["shift"]
                assert x["settled_at"] == x["plain_at"]+1
                assert plain-settled == x["count"]
            elif x["plain_at"] > x["settled_at"]:
                assert 0 <= x["long_margin"] < x["shift"] <= margin
                assert x["plain_at"] == x["settled_at"]+1
                assert settled-plain == x["count"]-x["long_index1"]
            else:
                assert margin < 0 <= margin-x["shift"] and x["long_margin"] < x["shift"]
                assert plain-settled == x["long_index1"]
            route_deltas[b] = plain-settled
        loads, stores, volume = dst[b]
        assert (loads, stores, volume) == (x["loads"], x["stores"], x["bytes"])
        h, odd = divmod(loads-stores, 2)
        assert not odd

        def possible(e):
            later, remainder = divmod(volume-4*e-4*h, 6)
            return remainder == 0 and 0 <= later < 96 and later <= h-later

        assert possible(settled)
        assert possible(plain) == (x["prev_flag"] == 0) == (plain == settled)

    totals = [sum(int(x[k]) for x in ledger) for k in ("page_only", "plain", "settled")]
    assert totals == [8_139_476, 8_143_545, 8_143_013]
    assert len(page_deltas) == 20 and sum(page_deltas.values()) == 4069
    assert route_deltas == {41: 256, 165: -253, 166: 17, 301: 256, 425: 256}
    assert page_deltas.keys().isdisjoint(route_deltas)
    print("Matched 233 ledger rows to the cost map and EVAC footprints.")
    print("Page-only / plain / settled:", *totals)
    for label, d in (("plain - page-only", page_deltas), ("plain - settled", route_deltas)):
        print(label, "=", sum(d.values()), "on", len(d), "blocks")
        print(" ".join(f"{b}={n:+}" for b, n in d.items()))
    print("Common changed blocks: 0. All three counts agree on 208 blocks.")


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    audit()
