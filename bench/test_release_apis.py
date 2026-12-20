#!/usr/bin/env python3
"""bench/release_apis.py: PASS, an x4-only loss, an incomplete cell and a parity break."""

import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_apis  # noqa: E402

CORPORA = {"wikidata": 209700196, "wikidata-x4": 838800784, "text": 16 << 20,
           "records": 16 << 20, "random": 16 << 20}
BASE = "/w/base/target/release/examples/ab"


def rows(ratio=None, rounds=12, seed=1):
    ratio = ratio or {}
    rnd = random.Random(seed)
    out = []
    for corpus, n in CORPORA.items():
        for _, arm in release_apis.APIS:
            for rd in range(rounds):
                base_wall = 0.1 * (1 + 0.01 * rnd.random())
                for name, f in ((arm, ratio.get((arm, corpus), 0.97)), (f"{arm}@{BASE}", 1.0)):
                    out.append({"arm": name, "corpus": corpus, "threads": 10, "round": rd,
                                "wall": base_wall * f * (1 + 0.002 * rnd.random()), "cpu": 1.0,
                                "rss_kb": 100000, "out": n, "hash": f"h-{corpus}", "err": ""})
    return out


def verdict(rs):
    return release_apis.judge(rs, threads=10, rounds=12, unreadable=[])


def test_pass():
    res = verdict(rows())
    assert res["verdict"] == "PASS", release_apis.report(res)
    assert all(a["passed"] for a in res["apis"])


def test_x4_loss_is_primary():
    res = verdict(rows({("mibz2-whole", "wikidata-x4"): 1.03}))
    assert res["verdict"] == "FAIL", release_apis.report(res)
    whole = next(a for a in res["apis"] if a["arm"] == "mibz2-whole")
    assert not whole["passed"] and whole["x4"]["regressions"]
    assert all(a["passed"] for a in res["apis"] if a["arm"] != "mibz2-whole")


def test_secondary_small_loss_needs_primary_gain():
    # records 7% slower with Wikidata 3% faster: not 2x the loss, so a secondary failure
    res = verdict(rows({("mibz2", "records"): 1.07}))
    assert res["verdict"] == "FAIL"


def test_incomplete_is_void():
    rs = [r for r in rows() if not (r["arm"] == "mibz2-file" and r["round"] == 11 and r["corpus"] == "text")]
    assert verdict(rs)["verdict"] == "VOID"


def test_parity_break_is_void():
    rs = rows()
    rs[5] = dict(rs[5], hash="other")
    assert verdict(rs)["verdict"] == "VOID"


def test_missing_api_is_void():
    rs = [r for r in rows() if not r["arm"].startswith("mibz2-inmem-lent")]
    assert verdict(rs)["verdict"] == "VOID"


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
    print("release_apis: all checks pass")
