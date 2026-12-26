"""F27. Work before a refusal, by the earliest independent observable reason."""

from __future__ import annotations

import argparse
import csv
import io
import json
from functools import cache

import batch
from control import TRAIN, rows, total
from direct_checks import SAME
from group_work import table
from lab import FLAGS, HERE, HOME, digest
from tail_counts import ALL
from tail_trial import REF

ROOT = HERE / "results/f27"
DEV = ("train", "c07", "c06")
TEST = ("held", *ALL[3:-1])
SLOTS = 17 * 512


@cache
def contract():
    path = ROOT.parent / "f26"
    prev = json.loads((path.parent / "f23/w64-exact.json").read_bytes())["W64"]["streams"]
    c00 = [json.loads(s) for s in (path / "control-c00.jsonl").read_text().splitlines()]
    assert len(c00) == 4 and len({k["rows"] for k in c00}) == 1
    return {**{k: r["ref"] for k, r in prev.items()}, "c00": c00[0]["rows"]}


@cache
def paired(corpus):
    orig = rows(corpus)
    assert all(rows(corpus, l) == orig for l in FLAGS)
    files = [
        HOME / batch.label(REF, pair, l) / (corpus + ".tsv")
        for pair in ("aot", "portable")
        for l in FLAGS
    ]
    assert {digest(f) for f in files} == {contract()[corpus]}
    other = table(files[0])
    for i, (a, b) in enumerate(zip(orig, other, strict=True)):
        assert a["i"] == b["i"] == i and all(a[k] == b[k] for k in SAME)
        assert bool(a["open"]) == bool(b["preflight"])
        if not a["open"]:
            assert not b["direct_seal"] and not b["poly_mul"]
    return orig, other


def facts(a, r):
    stop = (1 << min(16, 32 - a["bits"])) - 1
    assert a["retained"] == a["visits"]
    assert (a["retained"] - 1).bit_length() == a["bits"]
    assert r["preflight"] == 1 and r["direct_seal"] + r["early_dense"] == 1
    assert r["emit"] == r["ready"] <= r["certified"] <= r["direct_seal"]
    assert r["prepare"] == r["certified"]
    if r["direct_seal"]:
        assert r["raw_words"] == a["raw_words"]
        assert r["preflight_nodes"] + 256 + SLOTS <= 65535
        assert r["band_count"] <= r["preflight_nodes"] + 256
    else:
        assert r["preflight_nodes"] == r["short_writes"] == r["poly_mul"] == 0
    assert r["seed_bytes"] >= r["joined_bytes"]
    why = (
        "active"
        if r["emit"]
        else "dense"
        if r["early_dense"]
        else "stop"
        if stop < SLOTS
        else "raw"
        if r["seal_overflow"]
        else "late"
        if r["late_dense"]
        else "retry"
        if r["retry"]
        else "edit"
        if r["edit_overflow"]
        else "limit"
        if r["prepare"]
        else "other"
    )
    if why == "active":
        assert not (r["seal_overflow"] or r["edit_overflow"] or r["late_dense"] or r["retry"])
        assert stop >= SLOTS
    assert why != "other", (why, a["open"], r)
    p = not r["emit"]
    raw = why in ("raw", "stop", "late")
    wasted = p * r["poly_mul"]
    assert r["short_writes"] >= r["direct_short"]
    return dict(
        programs=1,
        op=a["open"],
        active=r["emit"],
        direct=r["direct_seal"],
        nodes=r["preflight_nodes"],
        retained=a["retained"],
        stop=stop,
        why=why,
        bands=r["band_count"],
        inserts=r["direct_short"],
        overflows=r["seal_overflow"],
        edited=r["edited"],
        placed=r["short_writes"],
        zero=r["returned_zero"],
        double_bytes=16 * r["short_writes"],
        double_lit=1024 * r["direct_seal"],
        literal_slot=4096 * r["direct_seal"],
        cleared=r["packed_zero"] + r["spare_zero"],
        lens=SLOTS * r["direct_seal"],
        crc=a["crc_bytes"],
        stock=8 * a["crc_steps"],
        out=r["output_read"] + p * a["crc_bytes"],
        mul=r["poly_mul"] + 8 * p * a["crc_steps"],
        spec=wasted,
        raw_spec=raw * wasted,
        raw_mul=r["poly_mul"],
        joined=r["joined_bytes"],
        seeds=r["joined_words"],
        waste_bytes=p * r["joined_bytes"],
        waste_writes=p * r["short_writes"],
        redundant=r["poly_mul"] * bool(r["seal_overflow"]),
        long_words=a["scan_long"],
        tape=a["scan_bytes"],
        new_heads=r["made_heads"],
        holes=r["unused_heads"],
    )


def subset(split):
    corpus = "wikidata" if split in ("train", "held") else split
    return [
        facts(a, r)
        for a, r in zip(*paired(corpus), strict=True)
        if a["open"] and (corpus != "wikidata" or (a["open"] <= TRAIN) == (split == "train"))
    ]


def totals(entries):
    return total({k: v for k, v in a.items() if k != "why"} for a in entries)


def summary(split, x):
    t = totals(x)
    prev = json.loads((ROOT.parent / "f26/expected.json").read_bytes())["D32Q"][split]["work"]
    for k, z in [
        ("programs", "programs"),
        ("active", "active"),
        ("mul", "mul"),
        ("spec", "speculative"),
        ("out", "read"),
        ("crc", "baseline"),
        ("stock", "baseline_mul"),
    ]:
        assert t[k] == prev[z]
    by = {k: totals(r for r in x if r["why"] == k) for k in sorted({r["why"] for r in x})}
    ceilings = {}
    # Capacity guards fixed by the representations. The live-node bound
    # includes the sentinel and dead allocations. No credit for equality.
    for name, guard in [
        ("u16", lambda q: True),
        ("possible", lambda q: q["stop"] >= SLOTS),
        ("native", lambda q: q["stop"] >= q["nodes"] + 256 + SLOTS),
        ("fit", lambda q: q["nodes"] + 256 <= SLOTS),
        ("half", lambda q: q["nodes"] + 256 <= SLOTS // 2),
        ("double", lambda q: q["nodes"] + 256 <= 2 * SLOTS),
        ("guard16", lambda q: q["retained"] <= 16 * SLOTS),
        ("guard32", lambda q: q["retained"] <= 32 * SLOTS),
        ("one_class", lambda q: q["nodes"] <= 16 * 512),
        ("oracle", lambda q: q["active"]),
    ]:
        drop = totals(q for q in x if q["direct"] and not guard(q))
        ceilings[name] = {
            k: drop[k] for k in ("programs", "active", "spec", "waste_bytes", "waste_writes")
        }
    return dict(totals=t, by=by, early=ceilings)


def render(x):
    buf = io.StringIO()
    w = csv.DictWriter(buf, fieldnames=list(x[0]), delimiter="\t", lineterminator="\n")
    w.writeheader()
    w.writerows(x)
    return buf.getvalue()


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--held", action="store_true")
    a = p.parse_args()
    ROOT.mkdir(exist_ok=True)
    for split in TEST if a.held else DEV:
        q = subset(split)
        state = summary(split, q)
        (ROOT / f"{split}.tsv").write_text(render(q))
        (ROOT / f"{split}.json").write_text(json.dumps(state, indent=1, sort_keys=True) + "\n")
        t = state["totals"]
        print(
            split,
            {k: r["programs"] for k, r in state["by"].items()},
            t["raw_spec"],
            t["spec"],
            t["double_bytes"],
        )
        print({k: (v["active"], v["spec"]) for k, v in state["early"].items()})
