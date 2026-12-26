"""F15. Work at actual group starts in the final, edited, ordered u16 Programs."""

import argparse
import json
from collections import Counter

import numpy as np
from direct import check_name
from geometry import LIMIT, traces
from group_work import table
from lab import FLAGS, HERE, HOME, digest

from runs import split_runs

K = (2, 4, 8, 16, 32)


def jumps(t, r):
    width = t.lengths
    ends = t.ends
    stop = np.array(list(t.tiles()))
    actions = np.flatnonzero(width > 128)
    # The speller calls tile again unconditionally after its page loop.
    # If the very last page just crossed LIMIT it is an empty call.
    begin = int(ends[stop[-2] - 1]) if len(stop) > 1 else 0
    empty_final = int(ends[-1] - begin >= LIMIT)
    assert len(actions) == r["actions"] and len(stop) + empty_final == r["tile_calls"]
    if not len(actions):
        assert r["tile_calls"] == r["empty_tiles"]
        return dict(extra_calls=empty_final)
    tile = np.searchsorted(stop, actions, side="right")
    nextmark = np.r_[actions[1:], 0]
    last = tile != np.r_[tile[1:], -1]
    assert last.sum() + r["empty_tiles"] == r["tile_calls"]
    after = ends[stop[tile] - 1]
    before = ends[nextmark] - width[nextmark]
    gap = np.where(last, after, before) - ends[actions]
    assert np.all(gap >= 0)
    u = gap[~last]
    adjacent = (gap == 0) & ~last
    return dict(
        extra_calls=empty_final,
        actions=len(actions),
        tile_last=last.sum(),
        all_zero=np.count_nonzero(gap == 0),
        all_under64=np.sum(gap < 64),
        interior=len(u),
        zero=np.sum(u == 0),
        under16=np.sum(u < 16),
        under32=np.sum(u < 32),
        under64=np.sum(u < 64),
        under128=np.sum(u < 128),
        interior_bytes=u.sum(),
        adjacency_runs=np.sum(adjacent & np.r_[True, ~adjacent[:-1]]),
    )


def groups(t, r):
    v = t.lengths
    idx, stops, shorts, exception = split_runs(t, v > 16)
    ends = np.r_[0, t.ends]
    remain = ends[-1] - ends[idx]
    page = t.sizes.cumsum()
    which = np.searchsorted(page, idx, side="right")
    which[shorts + exception.astype(int) == 0] -= 1
    limit = page[which]
    maxlen = (max(128, int(t.widths.max())) + 63) & ~63
    assert maxlen == r["high"]
    eligible = (remain >= 4096 + maxlen) & (ends[-1] >= 65664)
    literal = t.codes < 256
    assert np.all(v[literal] == 1)
    nonlit = np.r_[0, np.cumsum(~literal)]
    notone = np.r_[0, np.cumsum(v != 1)]
    high = np.r_[0, np.cumsum(v >= 16)]
    bysize = {}
    for k in K:
        full = np.where(eligible, shorts // k, 0)
        exits = eligible & exception & (idx + (full + 1) * k <= limit)
        calls = full + exits
        inside = np.where(exits, shorts, k * full)
        serial = np.repeat(np.arange(len(idx)), calls)
        first = np.r_[0, calls.cumsum()[:-1]]
        rank = np.arange(len(serial)) - first[serial]
        a = idx[serial] + rank * k
        b = a + k
        complete = rank < full[serial]
        assert np.all(b <= limit[serial]) and np.all(a < stops[serial])
        assert complete.sum() == full.sum() and np.sum(~complete) == exits.sum()
        lit = nonlit[a] == nonlit[b]
        one = notone[a] == notone[b]
        easy = high[a] == high[b]
        assert np.all(lit <= one) and np.all(one <= easy) and np.all(easy <= complete)
        repeat = rank > 0
        follows_hit = np.r_[False, lit[:-1]] & repeat
        # Within a short run the ordinary path starts at the same group
        # after every success and after every completed miss.
        prev = np.r_[False, lit[:-1]]
        changed = lit != prev
        exit_width = v[stops[exits] - 1]
        early = shorts[exits] % k
        covered = int(inside.sum())
        narrow = covered - int(full.sum() + np.count_nonzero(early))
        repeated = lit[repeat]
        first_lit = lit[~repeat]
        prefix = nonlit[a] == nonlit[a + k // 2]
        assert np.all(lit <= prefix)
        suffix = lit[prefix]
        after_lit = lit[follows_hit]

        def transitions(series):
            # In original order, restarting with a presumed false only at
            # block entry. Each count belongs to one hypothetical site.
            return np.count_nonzero(series != np.r_[False, series][:-1])

        initial_code = literal[a]
        starts = np.bincount(ends[a[lit]] % 64, minlength=64)
        assert starts.sum() == np.count_nonzero(lit)
        assert np.all(initial_code >= lit)
        q = dict(
            first_literal=initial_code.sum(),
            initial_changes=transitions(initial_code),
            initial_rest_changes=transitions(lit[initial_code]),
            all_short_changes=transitions(complete),
            small_changes=transitions(easy),
            width_one_changes=transitions(one),
            after_first_short=np.sum(complete & repeat),
            after_first_short_changes=transitions(complete[repeat]),
            prefix_only=np.sum(prefix & ~lit),
            prefix_only_full=np.sum(prefix & ~lit & complete),
            repeat_site_changes=transitions(repeated),
            first_site_changes=transitions(first_lit),
            prefix_hits=prefix.sum(),
            prefix_changes=transitions(prefix),
            suffix_changes=transitions(suffix),
            after_hit_changes=transitions(after_lit),
            first_hits=first_lit.sum(),
            exactly16=np.sum(complete & ~easy),
            tests=len(a),
            complete=complete.sum(),
            exits=exits.sum(),
            shorts=covered,
            selected=np.sum(exit_width > 128),
            exact_short=np.sum(shorts - inside),
            exact_long=np.sum(exception & ~exits),
            literal=lit.sum(),
            one=one.sum(),
            below16=easy.sum(),
            changed=changed.sum(),
            repeat=repeat.sum(),
            repeat_lit=np.sum(repeat & lit),
            repeat_changed=np.sum(changed & repeat),
            follows_lit=follows_hit.sum(),
            following_hits=np.sum(follows_hit & lit),
            narrow=narrow,
            exit_narrow=np.maximum(early - 1, 0).sum(),
            aligned8=np.sum(lit & (ends[a] % 8 == 0)),
            first=np.sum(~repeat),
            exit_first=np.sum(early == 0),
            exit_other=np.sum(early > 0),
        )
        q.update({f"offset_{i:02}": n for i, n in enumerate(starts)})
        assert q["narrow"] == q["complete"] * (k - 1) + q["exit_narrow"]
        if k == 8:
            for field, old in {
                "complete": "groups",
                "exits": "head_read",
                "shorts": "group_short",
                "selected": "group_actions",
                "exact_short": "exact_short",
                "exact_long": "exact_long",
                "exit_first": "exit0",
            }.items():
                assert q[field] == r[old], (r["i"], field, q[field], r[old])
        bysize[k] = q
    return bysize


def plain(d):
    return {k: int(v) for k, v in d.items()}


def census(layout, split):
    path = HOME / check_name("FIUW8", "aot", layout) / "wikidata.tsv"
    exact = json.loads((HERE / "results/f13/FI-D-work.json").read_bytes())["FIUW8"]
    assert digest(path) == next(x["digest"] for x in exact if x["split"] == split)
    source = {r["open"]: r for r in table(path) if r["emit"]}
    counts = {k: Counter() for k in K}
    gap = Counter()
    block = Counter()
    for t in traces(split, layout):
        r = source.get(t.row["open"])
        if not r:
            continue
        assert r["i"] == t.row["i"] and r["crc"] == t.row["crc"]
        block.update(
            blocks=1,
            visits=len(t.codes),
            raw_literal=np.sum(t.codes < 256),
            output=t.ends[-1],
            shorts=r["short_visits"],
            pages=r["pages"],
        )
        for k, q in groups(t, r).items():
            counts[k].update(q)
        gap.update(jumps(t, r))
    if split == "train":
        assert block["blocks"] == 113 and counts[8]["complete"] == 1198190
        assert counts[8]["shorts"] == 11250248 and counts[8]["exits"] == 776661
        assert counts[8]["exact_short"] == 253801 and counts[8]["exact_long"] == 21698
        assert gap["actions"] == 198622 and counts[8]["selected"] == 193751
    return dict(
        split=split,
        active=plain(block),
        gaps=plain(gap),
        groups={k: plain(x) for k, x in counts.items()},
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=["train", "held"], default="train")
    args = p.parse_args()
    output = [census(layout, args.split) for layout in FLAGS]
    assert output[0] == output[1]
    print(json.dumps(output[0], indent=2, sort_keys=True))
