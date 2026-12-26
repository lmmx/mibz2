"""F21. Which existing post-edit bounds survive a LONG inside a Program page?"""

from __future__ import annotations

import argparse
import json
from collections import Counter
from dataclasses import dataclass

import batch
import numpy as np
from geometry import traces
from group_work import table
from handoff import REF
from lab import FLAGS, HERE, HOME, digest
from ordered_groups import plain

from runs import split_runs

ROOT = HERE / "results"
SIZES = (16, 32, 64, 128, 256, 512)
HEAD = 128
PAGE = 256
SHORT = 16
TAIL = PAGE * SHORT


@dataclass
class Starts:
    d: np.ndarray
    stop: np.ndarray
    ids: np.ndarray
    left: np.ndarray
    physical: np.ndarray
    longs: np.ndarray
    extra: np.ndarray
    groups: np.ndarray
    heads: np.ndarray
    anchors: np.ndarray
    total: int
    high: int


def partition(t, r):
    w = t.lengths
    high = (max(HEAD, int(t.widths.max())) + 63) & ~63
    assert high == r["high"] and 128 <= high <= 16384
    page = t.sizes.cumsum()
    pos = np.r_[0, t.ends]
    total = int(pos[-1])
    start, stop, short, lng = split_runs(t, w > 16)
    ids = np.searchsorted(page, stop)
    until = page[ids] - start
    enabled = (total >= 65536 + HEAD) & (total - pos[start] >= TAIL + high) & (until >= 8)
    s, b, small, long, ids, left = [x[enabled] for x in (start, stop, short, lng, ids, until)]
    full = small // 8
    escape = long & (left >= 8 * (full + 1))
    advanced = np.where(escape, small + 1, 8 * full)
    shorts = advanced - escape
    long_size = np.where(escape, w[b - 1], 0)
    first = np.r_[True, ids[1:] != ids[:-1]] if len(ids) else np.array([], bool)
    last = np.r_[ids[1:] != ids[:-1], True] if len(ids) else np.array([], bool)
    d = pos[s]
    end = pos[s + advanced]
    assert (advanced > 0).all()
    assert np.array_equal(d[~first], end[~last])
    assert np.all(escape[~last]) and np.all(advanced <= left)
    assert np.array_equal(s[first], (page - t.sizes)[ids[first]])
    # The suffix starts exactly at the first unconsumed tape cell.
    consumption = np.zeros_like(page)
    np.add.at(consumption, ids, advanced)
    rest = t.sizes - consumption
    assert (rest >= 0).all() and np.count_nonzero(rest) == r["exact_calls"]
    assert r["pages"] == len(page)
    assert r["exact_short"] + shorts.sum() == r["short_visits"] == (w <= 16).sum()
    assert r["exact_long"] + escape.sum() == r["long_visits"] == (w > 16).sum()
    assert r["views"] == len(s) and r["clamp"] == np.sum(d > total - 65536 - HEAD)
    assert r["groups"] == full.sum() and r["head_read"] == escape.sum()
    assert r["group_short"] == shorts.sum()
    assert r["group_actions"] == np.sum(long_size > HEAD)
    assert r["actions"] == np.sum(w > HEAD)
    assert all(np.sum(escape & (shorts % 8 == j)) == r[f"exit{j}"] for j in range(8))
    # At a marked entrance, start relative to the CRC tile can be
    # pre-biased by the view origin even when the latter precedes tile.
    tile = np.array(list(t.tiles()))
    anchor = pos[np.r_[0, tile[:-1]][np.searchsorted(tile, s, side="right")]]
    from_word = pos[s + shorts]
    assert (from_word >= d).all() and (from_word - d <= shorts * SHORT).all()
    padded = np.maximum(HEAD, (long_size + 63) & ~63)
    edge = np.where(escape, from_word + padded, end + 15)
    assert (edge <= d + TAIL + high).all()
    assert np.all(end <= edge)
    return Starts(
        d, end, ids, left, edge, escape, long_size > HEAD, full, from_word, anchor, total, high
    )


def cost_block(z, size):
    width = size * 1024
    window = width + HEAD
    guard = TAIL + z.high
    n = len(z.d)
    c = Counter(
        views=n,
        groups=z.groups.sum(),
        exits=z.longs.sum(),
        actions=z.extra.sum(),
        programs=1,
        output=z.total,
        active_pages=len(np.unique(z.ids)),
    )
    if not n or window < guard or window > z.total:
        c.update(
            fallback=1,
            lost_views=n,
            lost_groups=z.groups.sum(),
            lost_exits=z.longs.sum(),
            lost_actions=z.extra.sum(),
        )
        return c
    # Derive greedy rebasing, one release after the last group on a
    # page. A source comparison against budget never grants a load
    # based solely on what an earlier file happened to contain.
    launch = np.r_[True, z.ids[1:] != z.ids[:-1]]
    initial = launch.copy()
    last = z.total - window
    cursor = np.arange(n)
    while True:
        index = np.maximum.accumulate(np.where(launch, cursor, 0))
        base = np.minimum(z.d[index], last)
        misses = z.d - base + guard > window
        if not misses.any():
            break
        again = misses & np.r_[True, ~misses[:-1]]
        assert (again & launch).sum() == 0 and np.any(again)
        launch |= again
    off = z.d - base
    front = z.heads - base
    assert np.all(off >= 0) and np.all(off <= width - TAIL)
    assert (base + window <= z.total).all()
    assert (z.physical - base <= window).all()
    assert (front[z.longs] < width).all()
    assert (front[z.longs] == (front[z.longs] & (width - 1))).all()
    # Every grouped visit before the last store starts at most
    # 255 * 16 bytes after the proved entry. Check both source-
    # independent and actually occupied bounds here.
    assert (off + 255 * 16 < width).all()
    signed = base - z.anchors
    assert np.all(front[z.extra] + signed[z.extra] == z.heads[z.extra] - z.anchors[z.extra])
    assert np.all((front + signed >= 0) & (front + signed < 2**32))
    assert np.all(((front + (signed & 0xFFFFFFFF)) & 0xFFFFFFFF) == z.heads - z.anchors)
    # Whole-suffix proof for the worst possible remaining words. It
    # is sufficient for every complete write including the last pad.
    whole = off + z.high * z.left <= window
    fresh = np.minimum(z.d, last)
    alone = z.d - fresh + z.high * z.left <= window
    assert np.all(whole <= alone)
    proven = np.maximum.accumulate(np.where(whole, cursor, -1)) >= index
    assert np.array_equal(whole, proven)
    assert np.all(whole[initial] == alone[initial])
    # At least one page can never be skipped merely because all
    # following groups happen to be short. Charge all new dispatch.
    c.update(
        launched=launch.sum(),
        reused=(~launch).sum(),
        clamp=np.sum(launch & (off > 0)),
        restarts=(launch & ~initial).sum(),
        restart_pages=len(np.unique(z.ids[launch & ~initial])),
        continuation_same=np.sum(z.extra[:-1] & ~launch[1:]),
        restarted_actions=z.extra[launch].sum(),
        relative_negative=np.sum(signed < 0),
        action_negative=np.sum((signed < 0) & z.extra),
        all_proved=whole.sum(),
        fresh_proved=alone.sum(),
        free_pages=whole[initial].sum(),
        later_proof=np.sum(whole & ~np.r_[False, whole[:-1]] & ~initial),
        never_proved=np.sum(~whole),
        proved_actions=np.sum(whole & z.extra),
        start_actions=np.sum(whole & z.extra & launch),
        start_covered=np.sum(whole[index]),
        start_longs=np.sum(whole[index] & z.longs),
        start_groups=z.groups[whole[index]].sum(),
        endpoint_exits=np.sum(z.longs & np.r_[launch[1:], True]),
        same_page_ends=np.sum(z.longs & np.r_[initial[1:], True]),
    )
    assert c["launched"] + c["reused"] == n
    assert c["active_pages"] + c["restarts"] == c["launched"]
    assert c["reused"] + c["endpoint_exits"] == c["exits"]
    return c


def records(split, layout):
    path = HOME / batch.label(REF, "aot", layout) / "wikidata.tsv"
    signed = json.loads((ROOT / "f17/exact.json").read_bytes())[REF]["streams"]["wikidata"]
    assert digest(path) == signed["sha"]
    rows = {r["open"]: r for r in table(path) if r["emit"]}
    for t in traces(split, layout):
        r = rows.get(t.row["open"])
        if r:
            assert r["crc"] == t.row["crc"] and r["i"] == t.row["i"]
            yield t, r


def census(split, layout):
    out = {s: Counter() for s in SIZES}
    old = Counter()
    for t, r in records(split, layout):
        z = partition(t, r)
        for s, acc in out.items():
            acc.update(cost_block(z, s))
        old.update(r)
    for c in out.values():
        assert c["views"] == old["views"] and c["groups"] == old["groups"]
        assert c["exits"] == old["head_read"] and c["actions"] == old["group_actions"]
        assert c["reused"] + c["launched"] + c["lost_views"] == old["views"]
        assert c["reused"] + c["endpoint_exits"] + c["lost_exits"] == old["head_read"]
    assert not out[64]["fallback"]
    return dict(split=split, old=plain(old), windows={s: plain(c) for s, c in out.items()})


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    a = p.parse_args()
    both = [census(a.split, l) for l in FLAGS]
    assert both[0] == both[1]
    print(json.dumps(both[0], indent=2, sort_keys=True))
