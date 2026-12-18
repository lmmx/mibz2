"""Scorer tests for the public in-memory reader against the shipped reader (synthetic rows; no
decoding)."""

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import physical as ph  # noqa: E402

HASH = {"x4": "a" * 64, "x1": "b" * 64, "text": "c" * 64}
BLOCKS = {"x4": 6896, "x1": 1724, "text": 9}
PROV = {
    "rounds": 12,
    "cells": [list(c) for c in ph.CELLS],
    "references": {k: {"sha256": HASH[k], "out": ph.DECODED_BYTES[k]} for k in HASH},
    "binaries": {"pin_features": ["default", "out-scratch-flat"]},
}


def path(arm, threads):
    if arm == "PL":
        w = ph.POOL_WORKERS if threads >= ph.POOL_FROM else threads - 1
        return f"pool({w} workers + delivering thread)"
    return "in-memory pool" if arm in ph.IN_MEMORY and threads >= ph.POOL_FROM else "stream"


def child(arm, corpus, threads, wall, timed_path=None):
    out = ph.DECODED_BYTES[corpus]
    p = timed_path or path(arm, threads)
    return {
        "termination": "success", "hash": HASH[corpus], "out": out, "wall": wall,
        "threads": threads, "window": 32, "lazy": True, "service": False, "pipelined": False,
        "blocks": BLOCKS[corpus], "candidates": BLOCKS[corpus] if p != "stream" else 0,
        "copied_bytes": out if arm in ph.COPY_OUT else 0,
        "timed_path": p, "layout": "...", "build": ph.ARM_SPEC[arm][2],
    }


# x4 at 10T: SH 4.69-ish, SHL 5.4, the candidate 6.36 lent
BASE = {"SH": 0.170, "SHL": 0.155, "IM": 0.140, "IML": 0.132, "PL": 0.131}


def rows(walls=None, per_cell=None, rss=None, paths=None):
    out = []
    for r in range(12):
        for pos, (corpus, threads) in enumerate(ph.CELLS):
            key = ph.cell_key((corpus, threads))
            for i, arm in enumerate(ph.ARMS):
                base = dict(BASE, **(walls or {}))
                if threads < ph.POOL_FROM:  # the control: the candidate is the shipped reader
                    base = dict(base, IM=base["SH"], IML=base["SHL"])
                w = dict(base, **((per_cell or {}).get(key, {})))[arm]
                scale = {"x4": 1.0, "x1": 0.25, "text": 0.01}[corpus]
                k = 1 + 0.002 * ((r * 7 + pos * 3 + i) % 5 - 2)
                out.append({
                    "round": r, "position": i, "cell": key, "corpus": corpus, "threads": threads,
                    "arm": arm, "temp_c_before": 60.0, "rc": 0, "timed_out": False,
                    "user_s": 1.0, "sys_s": 0.1,
                    "maxrss_kib": (rss or {}).get(arm, 1000),
                    "child": child(arm, corpus, threads, w * k * scale, (paths or {}).get((key, arm))),
                    "imc": None, "imc_idle": None, "clock": None,
                })
    return out


def summary(rs):
    return ph.score(rs, PROV, smoke=False)


def test_advance_and_six():
    res = summary(rows())
    assert res["outcome"].startswith("VALID: IM/SH ADVANCE; IML/SHL ADVANCE"), res["outcome"]
    assert "x4/10T IML" in res["summary"]["six_gb_s"]["crossed"]
    assert "x1/10T IML" in res["summary"]["six_gb_s"]["crossed"]
    assert "CONTROL-DIFFERS" not in res["summary"]["flags"]


def test_no_advance_when_primary_not_faster():
    res = summary(rows(walls={"IM": 0.171, "IML": 0.156}))
    assert "IM/SH NO-ADVANCE" in res["summary"]["route"]
    assert "IML/SHL NO-ADVANCE" in res["summary"]["route"]


def test_wikidata_loss_is_owner_reserved():
    res = summary(rows(per_cell={"x1/20T": {"IM": 0.200, "IML": 0.190}}))
    assert res["summary"]["route"] == "IM/SH OWNER-RESERVED; IML/SHL OWNER-RESERVED", res["outcome"]


def test_text_loss_inside_envelope_is_delegated():
    res = summary(rows(per_cell={"text/10T": {"IM": 0.170 * 1.03, "IML": 0.155 * 1.03}}))
    assert "IML/SHL ADVANCE" in res["summary"]["route"], res["outcome"]
    assert any("text" in x for x in res["summary"]["policy"])


def test_text_loss_outside_envelope_is_owner_reserved():
    res = summary(rows(per_cell={"text/20T": {"IM": 0.170 * 1.15, "IML": 0.155 * 1.15}}))
    assert "IML/SHL OWNER-RESERVED" in res["summary"]["route"], res["outcome"]


def test_rss_weigh_flag():
    res = summary(rows(rss={"IM": 1200, "IML": 1200}))
    assert "RSS-WEIGH" in res["summary"]["flags"]


def test_void_when_the_dispatch_did_not_run():
    res = summary(rows(paths={("x4/10T", "IML"): "stream"}))
    assert res["outcome"].startswith("VOID") and "expected in-memory pool" in res["outcome"]


def test_void_on_research_feature():
    prov = dict(PROV, binaries={"pin_features": ["default", "out-scratch-flat", "pooled-division"]})
    res = ph.score(rows(), prov, smoke=False)
    assert res["outcome"].startswith("VOID") and "production build" in res["outcome"]


def test_void_on_wrong_output():
    rs = rows()
    rs[5]["child"]["hash"] = "d" * 64
    assert summary(rs)["outcome"].startswith("VOID")


if __name__ == "__main__":
    for name, fn in list(globals().items()):
        if name.startswith("test_"):
            fn()
            print("ok", name)
