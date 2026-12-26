"""F20. Count page-level dispatch, with a complete partition of final calls."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import batch
import numpy as np
from geometry import LIMIT, traces
from group_work import table
from handoff import REF, ROOT
from handoff_emit import ANCHORS
from lab import FLAGS, HOME, digest
from ordered_groups import plain


def census(split, layout):
    folder = HOME / f"segments-{layout}"
    old = HOME / batch.label(REF, "aot", layout) / "wikidata.tsv"
    expected = json.loads((ROOT.parent / "f17/exact.json").read_bytes())
    assert digest(old) == expected[REF]["streams"]["wikidata"]["sha"]
    rows = {r["open"]: r for r in table(old) if r["emit"]}
    stat = Counter()
    calls = Counter()
    for t in traces(split, layout):
        i = t.row["open"]
        if i not in rows:
            continue
        r = rows[i]
        boundaries = np.fromfile(folder / f"{i:04}.ends", dtype=np.uint8)
        segment = boundaries.astype(bool)
        pages = t.sizes
        assert len(segment) == len(pages) == r["pages"]
        assert np.all(segment[pages != 256]) and segment[-1] and boundaries.sum() == ANCHORS
        schedule = np.array(list(t.tiles()))
        d = t.ends[schedule - 1]
        size = np.diff(np.r_[0, d])
        marks = np.bincount(
            np.searchsorted(schedule, np.flatnonzero(t.lengths > 128), side="right"),
            minlength=len(d),
        )
        flush = size >= LIMIT
        nonzero = size > 0
        assert np.all(flush[:-1])
        assert len(schedule) + int(flush[-1]) == r["tile_calls"]
        assert marks.sum() == r["actions"] and np.count_nonzero(marks) == r["initial64"]
        # All emitted data here fits the new treatment. Include missing
        # tiles explicitly or fail before deriving any instruction price.
        assert d[-1] >= 65599 and (size <= 65535).all()
        assert np.all(nonzero | (marks == 0))
        x = pages.cumsum()
        finishes = np.searchsorted(x, schedule)
        assert np.array_equal(x[finishes], schedule) and finishes[-1] == len(pages) - 1
        epochs = dict(zip(finishes.tolist(), range(len(size)), strict=True))
        full = (pages == 256) & segment
        rare = (marks == 0) & nonzero
        groups = size[rare] // 64
        stat.update(
            programs=1,
            pages=len(pages),
            segments=segment.sum(),
            full_segments=full.sum(),
            full_flushes=full[finishes[flush]].sum(),
            final_flush=int(flush[-1]),
            final_zero=int(size[-1] == 0),
            marked=np.count_nonzero(marks),
            unmarked=rare.sum(),
            unmarked_groups=groups.sum(),
            unmarked_runs=(groups > 0).sum(),
            retired_steps=np.maximum(groups - 1, 0).sum(),
            unmarked_bytes=size[rare].sum(),
            unmarked_prefix=(size[rare] % 64).sum(),
            calls=r["tile_calls"],
        )
        calls["start"] += 1
        for page in range(len(pages)):
            tile = epochs.get(page)
            if page == len(pages) - 1:
                kind = "flush" if flush[-1] else "tail"
            else:
                kind = "segment" if segment[page] else "next"
            if tile is None:
                mode = "none"
            else:
                mode = "marked" if marks[tile] else "unmarked" if nonzero[tile] else "zero"
            calls[f"{kind}/{mode}"] += 1
    assert calls["start"] == stat["programs"]
    assert (
        sum(n for k, n in calls.items() if k.startswith("segment/"))
        == (ANCHORS - 1) * stat["programs"]
    )
    assert (
        sum(n for k, n in calls.items() if k.startswith("next/"))
        == stat["pages"] - stat["segments"]
    )
    assert sum(n for k, n in calls.items() if k.startswith(("tail/", "flush/"))) == stat["programs"]
    assert sum(calls.values()) == stat["pages"] + stat["programs"]
    fn = "runs" if split == "train" else "held"
    c = json.loads((ROOT.parent / f"f18/{fn}.json").read_bytes())["counts"]
    for key in ("programs", "marked", "pages", "calls"):
        assert stat[key] == c[key]
    assert stat["final_flush"] + stat["final_zero"] + stat["unmarked"] == c["empty"]
    assert stat["unmarked_bytes"] == c["empty_bytes"]
    assert 64 * stat["unmarked_groups"] + stat["unmarked_prefix"] == c["empty_bytes"]
    ext = json.loads((ROOT / "expected.json").read_bytes())["Carry"][split]["changes"]
    assert stat["unmarked"] == ext["frame_unmarked"]
    assert stat["unmarked_groups"] == ext["full64"]
    return dict(stat=plain(stat), paths=plain(calls))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    out = {}
    for split in ("train", "held"):
        v = [census(split, l) for l in a.layout]
        assert all(k == v[0] for k in v)
        out[split] = v[0]
    print(json.dumps(out, sort_keys=True, indent=2))
