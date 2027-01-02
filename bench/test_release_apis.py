#!/usr/bin/env python3
"""bench/release_apis.py: PASS, an x4-only loss, a secondary loss, incomplete or missing cells
(any API, any registered corpus) and a parity break."""

import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import release_apis  # noqa: E402

CORPORA = {"wikidata": 209700196, "wikidata-x4": 838800784, "text": 16 << 20,
           "records": 16 << 20, "random": 16 << 20, "pattern": 16 << 20, "onebyte": 16 << 20,
           "runs": 16 << 20}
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


def test_only_judges_the_named_arms():
    arms = ("mibz2-inmem", "mibz2-inmem-lent")
    timed = [x for x in rows() if x["arm"].split("@")[0] in arms]
    kw = dict(threads=10, rounds=12, unreadable=[], only=arms)
    res = release_apis.judge(timed, **kw)
    assert res["verdict"] == "PASS" and [a["arm"] for a in res["apis"]] == list(arms)
    assert verdict(timed)["verdict"] == "VOID"
    slow = [x for x in rows({(arms[1], "wikidata-x4"): 1.03}) if x["arm"].split("@")[0] in arms]
    assert release_apis.judge(slow, **kw)["verdict"] == "FAIL"
    short = [x for x in timed if not (x["arm"] == arms[0] and x["corpus"] == "text" and x["round"] == 3)]
    assert release_apis.judge(short, **kw)["verdict"] == "VOID"
    assert release_apis.judge(timed, **{**kw, "only": (*arms, "mibz2-typo")})["verdict"] == "VOID"


def test_incomplete_is_void():
    rs = [r for r in rows() if not (r["arm"] == "mibz2-file" and r["round"] == 11 and r["corpus"] == "text")]
    assert verdict(rs)["verdict"] == "VOID"


def test_api_missing_a_secondary_corpus_is_void():
    # owner amendment, 20 December 2026: every registered corpus for every API; the other
    # seven APIs complete and passing do not rescue it
    rs = [r for r in rows() if not (r["arm"].startswith("mibz2-mem-lent") and r["corpus"] == "onebyte")]
    res = verdict(rs)
    assert res["verdict"] == "VOID", release_apis.report(res)
    assert any("mibz2-mem-lent: onebyte at 10T has 0" in p for p in res["problems"])
    lent = next(a for a in res["apis"] if a["arm"] == "mibz2-mem-lent")
    assert not lent["valid"]


def test_candidate_only_secondary_cell_is_void():
    # the base build's half of a secondary cell missing: no paired round, so VOID
    rs = [r for r in rows() if not (r["arm"] == f"mibz2-file-whole@{BASE}" and r["corpus"] == "runs")]
    assert verdict(rs)["verdict"] == "VOID"


def test_short_secondary_cell_is_void():
    rs = [r for r in rows() if not (r["arm"] == "mibz2-inmem" and r["corpus"] == "pattern" and r["round"] == 0)]
    assert verdict(rs)["verdict"] == "VOID"


def test_every_registered_corpus_is_required():
    assert set(release_apis.REQUIRED_CORPORA) == set(CORPORA)


def test_parity_break_is_void():
    rs = rows()
    rs[5] = dict(rs[5], hash="other")
    assert verdict(rs)["verdict"] == "VOID"


def test_missing_api_is_void():
    rs = [r for r in rows() if not r["arm"].startswith("mibz2-inmem-lent")]
    assert verdict(rs)["verdict"] == "VOID"




GAIN = ("mibz2-whole", "mibz2-inmem-lent", "mibz2")


def test_required_gain_passes_when_shown():
    res = release_apis.judge(rows(), threads=10, rounds=12, unreadable=[], require_gain=GAIN)
    assert res["verdict"] == "PASS", release_apis.report(res)
    assert res["gain_failures"] == []


def test_required_gain_missing_is_fail_not_void():
    # x4 neutral on decode_parallel: no regression, so 0.5.34's rule passes, but no gain
    res = release_apis.judge(rows({("mibz2-whole", "wikidata-x4"): 1.0}), threads=10, rounds=12,
                             unreadable=[], require_gain=GAIN)
    assert res["verdict"] == "FAIL", release_apis.report(res)
    assert len(res["gain_failures"]) == 1 and res["gain_failures"][0].startswith("mibz2-whole:")
    assert all(a["passed"] for a in res["apis"])
    # the same rows without the requirement: the unchanged rule
    assert verdict(rows({("mibz2-whole", "wikidata-x4"): 1.0}))["verdict"] == "PASS"


def test_required_gain_unknown_arm_is_void():
    res = release_apis.judge(rows(), threads=10, rounds=12, unreadable=[], require_gain=("mibz2-nope",))
    assert res["verdict"] == "VOID"


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
    print("release_apis: all checks pass")
