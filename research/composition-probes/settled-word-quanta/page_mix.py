"""F21b. Exact group exits and the reason the next group is or isn't reached."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from batch_screen import OBS
from lab import FLAGS
from ordered_groups import plain
from page_bounds import HEAD, ROOT, TAIL, partition, records

MODES = ("again", "empty", "short", "guard")


def counts(t, r):
    z = partition(t, r)
    c = Counter()
    end = t.sizes.cumsum()
    left = end - t.sizes
    n = len(z.d)
    assert z.total >= 65536 + HEAD
    s = end[z.ids] - z.left
    first = np.r_[True, z.ids[1:] != z.ids[:-1]] if n else np.array([], bool)
    last = np.r_[z.ids[1:] != z.ids[:-1], True] if n else np.array([], bool)
    # The three possible entries are a grouped body, short page and
    # sufficient codes with too few output bytes (complete page exact).
    cold = t.sizes < 8
    room = z.total - np.r_[0, t.ends][left] >= TAIL + z.high
    active = np.flatnonzero(~cold & room)
    assert np.array_equal(active, z.ids[first])
    c.update(
        {
            "enter/again": len(active),
            "enter/short": cold.sum(),
            "enter/guard": np.sum(~cold & ~room),
        }
    )
    # A continuing ordinary group consumes exactly eight. A short
    # terminal group and a LONG near the tail use the same callee.
    covered = 8 * z.groups
    loc = np.flatnonzero(t.lengths > 16)
    at = s[z.longs] + covered[z.longs]
    long = loc[np.searchsorted(loc, at)]
    phase = long - at
    assert np.all((phase >= 0) & (phase < 8))
    suffix = (t.lengths[long] - 65).clip(min=0) // 64
    assert np.array_equal(suffix > 0, z.extra[z.longs])
    covered[z.longs] += phase + 1
    assert np.array_equal(z.stop, np.r_[0, t.ends][s + covered])
    rest = z.left - covered
    assert (rest >= 0).all() and np.all(rest[~last] >= 8)
    reason = np.where(last, np.where(rest == 0, 1, np.where(rest < 8, 2, 3)), 0)
    assert np.all(z.total - z.stop[reason == 3] < z.high + TAIL)
    assert not np.any((reason == 3) & ~z.longs)
    fullend = ~z.longs
    c["ordinary/again"] = int(z.groups.sum() - fullend.sum())
    c["ordinary/short"] = int(np.sum(fullend & (reason == 2)))
    c["ordinary/empty"] = int(np.sum(fullend & (reason == 1)))
    bins = np.bincount((suffix * 8 + phase) * 4 + reason[z.longs])
    for i in np.flatnonzero(bins):
        c[f"exit{i // 4 % 8}/{i // 32}/{MODES[i % 4]}"] += int(bins[i])
    assert sum(c.values()) == r["groups"] + r["head_read"] + r["pages"]
    assert sum(v for k, v in c.items() if not k.endswith("/again")) == r["pages"]
    assert sum(v for k, v in c.items() if k.endswith(("/guard", "/short"))) == r["exact_calls"]
    assert (
        sum(v for k, v in c.items() if k.endswith("/again") and not k.startswith("ordinary/"))
        == r["views"]
    )
    assert not any(
        v and k.endswith("/empty") and k.startswith("exit") and not k.startswith("exit7/")
        for k, v in c.items()
    )
    return c


def census(split, layout):
    c = Counter()
    for t, r in records(split, layout):
        c.update(counts(t, r))
    new = Counter()
    old = Counter()
    for k, v in c.items():
        if not k.startswith("enter/"):
            new[k.rsplit("/", 1)[0]] += v
    for k, v in OBS[split]["histogram"].items():
        old[k.split("/", 1)[1].replace("packed", "ordinary")] += v
    assert new == old
    agg = Counter()
    for k, v in c.items():
        items = k.split("/")
        mode = items[-1]
        kind = (
            "enter"
            if k.startswith("enter/")
            else "full"
            if k.startswith("ordinary/")
            else "head"
            if items[1] == "0"
            else "extend"
        )
        agg[kind + "/" + mode] += v
    seen = json.loads((ROOT / f"f21/{split}.json").read_bytes())["windows"]["64"]
    assert agg["head/again"] + agg["extend/again"] == seen["reused"]
    assert agg["enter/again"] == seen["active_pages"]
    return dict(counts=plain(c), agg=plain(agg))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    a = p.parse_args()
    both = [census(a.split, l) for l in FLAGS]
    assert both[0] == both[1]
    print(json.dumps(both[0], sort_keys=True, indent=2))
