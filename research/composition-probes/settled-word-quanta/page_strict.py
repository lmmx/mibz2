"""F21c. Scalar proof of action headroom, entry guards and partial views."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from geometry import LIMIT
from lab import FLAGS
from ordered_groups import plain
from page_bounds import HEAD, PAGE, ROOT, SHORT, SIZES, TAIL, partition, records


def scalar(t, r):
    # No use of run splitting, vector cumsums or the assumed tile
    # boundaries for this independent proof.
    v = t.lengths.tolist()
    block = int(t.row["crc_bytes"])
    high = int(r["high"])
    nextpos = cursor = begin = used = 0
    c = Counter()
    starts = []
    actions = []
    for p, n in enumerate(t.sizes.tolist()):
        i = nextpos
        nextpos += n
        assert cursor - begin < LIMIT and used <= (cursor - begin) // 129
        assert used + PAGE <= 510
        origin = used
        start_pos = cursor
        while nextpos - i >= 8 and block - cursor >= TAIL + high and block >= 65536 + HEAD:
            starts.append((p, cursor))
            c["views"] += 1
            leading = True
            while nextpos - i >= 8:
                for lane in range(8):
                    w = v[i]
                    i += 1
                    if w > SHORT:
                        assert HEAD <= high and cursor + max(HEAD, (w + 63) & ~63) <= block
                        c["head_read"] += 1
                        c[f"exit{lane}"] += 1
                        if w > HEAD:
                            rel = cursor - begin
                            assert 0 <= rel < 2**32 and 0 <= used - origin < 256
                            assert origin + (used - origin) % 256 == used
                            actions.append((rel, w))
                            c["group_actions"] += 1
                            used += 1
                        cursor += w
                        leading = False
                        break
                    assert 0 <= w <= SHORT and cursor + SHORT <= block
                    cursor += w
                    c["group_short"] += 1
                if not leading:
                    break
                c["groups"] += 1
        if i < nextpos:
            c["exact_calls"] += 1
        while i < nextpos:
            w = v[i]
            i += 1
            c["exact_long" if w > SHORT else "exact_short"] += 1
            if w > HEAD:
                assert used - origin < 256
                used += 1
            cursor += w
        assert 0 <= used - origin <= n and (used - origin) * 129 <= cursor - start_pos
        c["pages"] += 1
        c["marked_pages"] += int(used != origin)
        c["issued"] += used - origin
        c["full_pages"] += int(n == 256)
        c["with_previous"] += int(origin > 0)
        if cursor - begin >= LIMIT:
            c["flushes"] += 1
            begin = cursor
            used = 0
    assert nextpos == len(v) and block == cursor
    for k in (
        "views",
        "head_read",
        "group_actions",
        "group_short",
        "groups",
        "exact_calls",
        "exact_short",
        "exact_long",
        "pages",
        *(f"exit{i}" for i in range(8)),
    ):
        assert r[k] == c[k], (k, r[k], c[k])
    assert c["issued"] == r["actions"] and c["flushes"] + 1 == r["tile_calls"]
    return c, starts, actions


def capped(z, size, prior):
    span = 1024 * size + HEAD
    if not len(z.d) or z.high + TAIL > span or z.total < span:
        return Counter(lost=len(z.d)), prior
    initial = np.r_[True, z.ids[1:] != z.ids[:-1]]
    first = np.flatnonzero(initial)
    coord = z.d[first]
    pos = coord - np.minimum(coord, z.total - span)
    permit = pos + z.left[first] * z.high + TAIL <= span
    if len(permit) == 0:
        return Counter(), prior
    ix = np.cumsum(initial) - 1
    covers = permit[ix]
    # Every newly reached run must have the old 4,096+H guard even
    # after spending H for each of the earlier codes.
    edge = coord[ix] - pos[ix] + span
    static = z.d + z.left * z.high + TAIL <= edge
    assert np.all(covers <= static)
    assert (z.d[covers] + TAIL + z.high <= edge[covers]).all()
    assert np.all(z.physical[covers] <= edge[covers])
    nxt = np.r_[~initial[1:], False]
    n = Counter(
        probed=len(first),
        admit=permit.sum(),
        covered_views=covers.sum(),
        covered_groups=z.groups[covers].sum(),
        covered_long=z.longs[covers].sum(),
        possible=static.sum(),
        covered_actions=z.extra[covers].sum(),
        critical=np.sum(nxt & covers),
        uncovered=np.sum(~covers & nxt),
        transitions=np.sum(permit != np.r_[prior, permit[:-1]]),
        unchecked_after=np.sum(covers & z.longs & ~nxt),
        newly_provable=np.sum(~initial & static & ~np.r_[False, static[:-1]]),
    )
    return n, bool(permit[-1])


def census(split, l):
    c = Counter()
    widths = {s: Counter() for s in SIZES}
    prev = {s: False for s in SIZES}
    for t, r in records(split, l):
        z = partition(t, r)
        s, starts, actions = scalar(t, r)
        assert list(zip(z.ids, z.d, strict=True)) == starts
        assert (
            list(zip((z.heads - z.anchors)[z.extra], (z.stop - z.heads)[z.extra], strict=True))
            == actions
        )
        c.update(s)
        for k in SIZES:
            d, prev[k] = capped(z, k, prev[k])
            widths[k].update(d)
    earlier = json.loads((ROOT / f"f21/{split}.json").read_bytes())
    for k, v in widths.items():
        old = earlier["windows"][str(k)]
        assert v["critical"] + v["uncovered"] == old["reused"] + old["restarts"]
        assert v["lost"] == old.get("lost_views", 0)
        assert v["admit"] <= old["free_pages"]
    return dict(split=split, observed=plain(c), strict={k: plain(v) for k, v in widths.items()})


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    args = p.parse_args()
    both = [census(args.split, l) for l in FLAGS]
    assert both[0] == both[1]
    print(json.dumps(both[0], indent=2, sort_keys=True))
