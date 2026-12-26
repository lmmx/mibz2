"""F27e. Exact page and source charges, without implementing an alternative decoder."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from band_budget import RULES, keep, order, original
from decline_census import ROOT
from lab import FLAGS, HOME, digest
from ordered_groups import plain
from page_screen import cost, get
from spill_base import inputs
from spill_census import positions, records
from spill_replay import layout

BASE = ("spill", "stay", "empty", "tiny")
RULE_MAP = {k.name: k for k in RULES if k.reserve}
ALL = (*BASE, *RULE_MAP)


def literals(t, out):
    # One edited byte becomes the existing literal. Use the independent
    # output only for measuring the exact packed address distribution.
    c = t.codes
    live = (c >= t.original) & (t.lengths == 1)
    pos = t.ends[live] - 1
    assert np.all((pos >= 0) & (pos < t.row["program_bytes"]))
    return c[live], out[t.row["start"] + pos].astype(np.int64)


def assign(t, z, mode, mass, letters, caps):
    addr = z.index.copy()
    # Only edits in the ordinary suffix bypass allocation. The
    # post-seal edit redirection remains in the first policy alone.
    if mode in RULE_MAP:
        loose, starts = keep(caps, mass, RULE_MAP[mode], True)
        core = z.raw & z.short & (t.widths > 1)
        addr[core] = -1
        ok = starts >= 0
        addr[ok] = (t.widths[ok] << 9) + starts[ok]
        assert np.array_equal(loose, core & (addr < 0))
    if mode != "spill":
        addr[z.edited] = -1
        if mode in ("empty", "tiny"):
            addr[t.widths == 0] = 256
            if mode == "tiny":
                ids, byte = letters
                addr[ids] = 512 + byte
    moved = z.short & (addr < 0)
    assert (addr[~z.short] < 0).all()
    used = addr >= 0
    assert np.all((addr[used] >> 9) == t.widths[used])
    assert np.all(addr[used] % 512 <= 508)
    assert np.all((addr[used] * 4 + 16) <= 17 * 512 * 4)
    raw = moved & z.raw
    inserts = used & z.raw
    assert np.all((inserts | raw | ~z.short)[z.raw])
    assert raw.sum() + (z.raw & ~z.short).sum() + z.edited.sum() + 17 * 512 <= z.stop
    alive = used & (z.count > 0)
    first = addr[alive] * 4
    lines = np.unique(first // 64)
    seen = np.bincount(lines % 64, minlength=64)
    freq = z.count[alive]
    split = sum(freq[(first + off) % 64 > 48].sum() for off in (0, 16, 32, 48))
    return moved, plain(
        dict(
            crowded=freq[seen[first // 64 % 64] > 8].sum(),
            split4=split,
            raw_spill=raw.sum(),
            at_seal=mass[raw].sum(),
            raw_visits=z.count[raw].sum(),
            edits=z.edited.sum(),
            old_holes=(z.edited & z.short).sum(),
            on_head=moved.sum(),
            head_visits=z.count[moved].sum(),
            short_seal=inserts.sum() - 256,
            prefix_edit=(used & z.edited).sum(),
            aliases=0 if mode == "spill" else (used & z.edited).sum(),
            heads=raw.sum() + z.edited.sum() + (~z.short & z.raw).sum(),
            old_heads=z.tail.sum(),
            declines=(raw & ~z.overflow).sum(),
            promotions=(z.raw & z.overflow & used).sum(),
            affected=raw.any(),
            high=z.count[raw].max(initial=0),
        )
    )


def exposure(mix, reference):
    a = Counter()
    for l in FLAGS:
        v = get("f21/routes-train.json")[l]["paths"]
        old = cost(v, reference["paths"])["stat"]
        new = cost(v, mix["paths"])["stat"]
        for k in ("total", "stack", "branches", "calls"):
            a[l + k] += new[k] - old[k]
    for k in (
        "fast_overstore",
        "fast_bytes",
        "exact_calls",
        "exact_long",
        "exact_short",
        "groups",
        "head_read",
        "views",
        "group_short",
        "exit_first",
        "clamp",
        "group_actions",
    ):
        a[k] = mix["fast"][k] - reference["fast"][k]
    assert a["Dcalls"] == a["Jcalls"] == a["exact_calls"]
    assert mix["fast"]["group_actions"] <= reference["fast"]["long_codes"]
    return a


def reduce(split, l, prior, modes):
    trials = inputs(split)
    out = np.memmap(HOME / "wikidata.raw", dtype="uint8", mode="r")
    path = HOME / f"f27-placement-{split}-{l}.jsonl"
    totals = {k: Counter() for k in modes}
    peak = {k: Counter() for k in modes}
    with path.open("w") as fd:
        for (t, r), (q, raw, maps) in zip(records(split, l), trials, strict=True):
            assert q["open"] == t.row["open"]
            z = positions(t)
            mass = original(t, z, r, split, l, prior)
            caps = list(order(t, z))
            letters = literals(t, out)
            cache = {}
            paths = {}
            result = {}
            for mode in modes:
                routed, bill = assign(t, z, mode, mass, letters, caps)
                key = np.packbits(routed).tobytes()
                if key not in cache:
                    ref = maps["ideal"]
                    if mode in ("spill", "stay"):
                        mix = maps[mode]
                    elif not routed.any():
                        mix = ref
                    else:
                        mix = layout(t, z, routed)
                    assert mix["fast"]["promoted_all"] == bill["head_visits"]
                    token = str(len(paths))
                    paths[token] = mix
                    d = exposure(mix, ref)
                    cache[key] = (token, plain(d))
                token, delta = cache[key]
                fast = paths[token]["fast"]
                assert bill["head_visits"] == fast["promoted"] + fast["promoted_at_end"]
                if mode in ("spill", "stay"):
                    assert paths[token] == maps[mode]
                changes = {
                    **delta,
                    **bill,
                    "fast_heads": fast["promoted"],
                    "cold": fast["promoted_at_end"],
                    "zero_actions": fast["forwarded_zero"],
                    "walked": r["edited"],
                    "returned": r["returned"],
                    "zero_returns": r["returned_zero"],
                    "old_spill": raw["raw_spill"],
                    "old_seen": raw["raw_visits"],
                    "old_crowded": q["crowded4"],
                    "old_split": q["split4x4"],
                }
                result[mode] = dict(data=changes, paths=token)
                totals[mode].update(changes)
                for prop in ("heads", "on_head", "high", "raw_spill", "head_visits"):
                    peak[mode][prop] = max(peak[mode][prop], changes[prop])
            assert paths
            print(
                json.dumps(dict(open=q["open"], bill=result, mixes=paths), sort_keys=True), file=fd
            )
    for name, d in totals.items():
        if name in ("spill", "stay"):
            assert d["raw_spill"] == d["old_spill"]
        if name in RULE_MAP:
            doc = "original" if prior else split
            check = json.loads((ROOT / f"band-{doc}.json").read_bytes())["rules"][name]
            assert d["raw_visits"] == check["visits"] and d["raw_spill"] == check["spilled"]
            assert peak[name]["heads"] == check["peak"]
    return dict(sha=digest(path), totals=totals, peak=peak)


def study(split, prior=False, modes=ALL):
    pair = [reduce(split, l, prior, modes) for l in FLAGS]
    assert all(x == pair[0] for x in pair)
    target = ROOT / f"placements-{split}.json"
    if target.exists() and not prior:
        assert pair[0] == json.loads(target.read_bytes())
    target.write_text(json.dumps(pair[0], sort_keys=True, indent=1) + "\n")
    for name, t in pair[0]["totals"].items():
        print(
            name,
            t["raw_spill"],
            t["head_visits"],
            t["fast_heads"],
            t["cold"],
            t["Dtotal"],
            t["Jtotal"],
            t["fast_overstore"],
            t["exact_calls"],
        )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--prior", action="store_true")
    p.add_argument("--split", choices=("train", "held"), default="train")
    p.add_argument("--mode", nargs="+", choices=ALL, default=ALL)
    a = p.parse_args()
    study(a.split, a.prior, a.mode)
