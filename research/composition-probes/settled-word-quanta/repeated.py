"""F30. True edit-reuse ceilings and the population of singleton seed words."""

from __future__ import annotations

import argparse
import json
from collections import Counter, defaultdict
from functools import cache

import numpy as np
from band_budget import original
from decline_census import DEV
from extended_corpora import CORPORA
from lab import FLAGS, HERE, HOME, digest
from ordered_groups import plain
from spill_census import positions, records

ROOT = HERE / "results/f30"


@cache
def oracle(corpus):
    path = HOME / f"{corpus}.raw"
    assert digest(path) == CORPORA[corpus][1]
    return np.memmap(path, mode="r", dtype="u1")


def keys(t, r, split, l):
    z = positions(t)
    corpus = "wikidata" if split in ("train", "held") else split
    image = oracle(corpus)
    counts = original(t, z, r, split, l, False)
    op = t.row["open"]
    n = t.original
    v = np.fromfile(HOME / f"mass-{corpus}-{l}/{op:04}.mass", dtype="<u4")
    sources = v[n + 2 :].astype(np.int64)
    indices = np.flatnonzero(t.codes >= n)
    indices = indices[np.argsort(t.codes[indices])]
    assert np.array_equal(t.codes[indices], np.arange(n, len(t.widths)))
    last = t.ends[indices]
    base = t.row["start"]
    assert np.all(last >= t.widths[n:]) and np.all(last <= t.row["program_bytes"])
    assert len(indices) == len(sources)
    data = []
    for a, i, b in zip(sources, indices, last, strict=True):
        end = base + int(b)
        k = int(t.codes[i])
        payload = bytes(image[end - int(t.widths[k]) : end])
        assert len(payload) == t.widths[k]
        data.append((int(a), k, payload))
    return z, counts, data


def measure(t, r, split, l):
    z, mass, changes = keys(t, r, split, l)
    q = Counter(programs=1, active=r["emit"], edits=len(changes))
    cut = {128: "wide", 16: "long", 0: "nonempty", -1: "any"}
    seen = set()
    results = set()
    previous = None
    final = {}
    origins = defaultdict(set)
    for old, k, value in changes:
        key = old, value
        width = len(value)
        assert k >= t.original and z.count[k] == 1
        for bound, label in cut.items():
            if width <= bound:
                continue
            for name, hit in [
                ("actual", True),
                ("seen_source", old in final),
                ("prior_value", value in results),
                ("source_value", key in seen),
                ("latest", final.get(old) == value),
                ("adjacent", key == previous),
                ("same_previous", previous is not None and previous[0] == old),
                (
                    "same_length",
                    previous is not None and previous[0] == old and len(previous[1]) == width,
                ),
            ]:
                if hit:
                    pre = label + "_" + name
                    q[pre] += 1
                    q[pre + "_bytes"] += width
                    q[pre + "_origin"] += int(t.widths[old])
                    q[pre + "_vectors"] += (width + 15) // 16
                    q[pre + "_lines"] += (width + 63) // 64
        origins[old].add(value)
        final[old] = value
        results.add(value)
        seen.add(key)
        previous = key
    assert q["edits"] == q["any_actual"]
    for old, s in origins.items():
        cat = "wide" if t.widths[old] > 128 else "other"
        q[cat + "_sources"] += 1
        q[cat + "_different"] += int(len(s) > 1)
        q[cat + "_some_live"] += int(z.count[old] > 0)
    w = t.widths
    for label, selected in [
        ("all", w > 128),
        ("raw", (w > 128) & z.raw),
        ("edited", (w > 128) & z.edited),
    ]:
        for name, visits in [("before", mass), ("after", z.count)]:
            for threshold in (-1, 0, 1, 2, 4, 8):
                pick = selected if threshold < 0 else selected & (visits <= threshold)
                token = f"{label}_{name}_{threshold}"
                q[token + "_codes"] = pick.sum()
                q[token + "_visits"] = visits[pick].sum()
                q[token + "_bytes"] = w[pick].sum()
                q[token + "_vectors"] = ((w[pick] + 15) // 16).sum()
                q[token + "_output"] = (w[pick] * visits[pick]).sum()
    assert q["wide_actual"] == q["edited_after_1_codes"]
    assert q["raw_after_-1_codes"] == r["joined_words"]
    assert q["raw_before_-1_visits"] == q["raw_after_-1_visits"] + sum(
        t.widths[i] > 128 for i, _, _ in changes
    )
    assert all(
        q[label + "_adjacent"]
        <= q[label + "_latest"]
        <= q[label + "_source_value"]
        <= q[label + "_seen_source"]
        for label in cut.values()
    )
    return plain(q)


def census(split):
    totals = {}
    for l in FLAGS:
        a = Counter()
        accepted = Counter()
        blocks = []
        for t, r in records(split, l):
            z = measure(t, r, split, l)
            a.update(z)
            if z["active"]:
                accepted.update(z)
            blocks.append(dict(open=r["open"], **z))
        path = HOME / f"f30-{split}-{l}.jsonl"
        path.write_text("".join(json.dumps(v, sort_keys=True) + "\n" for v in blocks))
        totals[l] = dict(sha=digest(path), all=a, accepted=accepted)
        print(
            split,
            l,
            [
                (n, a[n])
                for n in (
                    "wide_actual",
                    "wide_sources",
                    "wide_different",
                    "wide_some_live",
                    "wide_actual_bytes",
                    "wide_source_value_bytes",
                    "wide_adjacent_bytes",
                    "wide_latest_bytes",
                    "any_adjacent",
                    "any_same_previous",
                    "all_after_-1_codes",
                    "all_after_1_codes",
                    "all_after_-1_visits",
                    "all_after_1_visits",
                )
            ],
            flush=True,
        )
    assert totals["D"] == totals["J"]
    t = totals["D"]
    if split == "train":
        q = t["all"]
        assert q["edits"] == 6370 and q["wide_actual"] == 1624 and q["raw_before_-1_codes"] == 8006
        assert q["wide_actual_bytes"] == 649729
    (ROOT / f"repeated-{split}.json").write_text(json.dumps(t, sort_keys=True, indent=1) + "\n")


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    args = p.parse_args()
    ROOT.mkdir(exist_ok=True)
    for split in args.split:
        census(split)
