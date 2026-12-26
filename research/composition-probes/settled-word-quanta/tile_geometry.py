"""F18. Exact post-edit jumps and their address ranges at CRC tile completion."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from batch import REF
from direct import check_name
from geometry import LIMIT, traces
from group_work import table
from lab import FLAGS, HERE, HOME, digest
from ordered_groups import plain

ROOT = HERE / "results"
COUNTS = json.loads((ROOT / "f13/FI-D-work.json").read_bytes())[REF]
READ = json.loads((ROOT / "f17/read.json").read_bytes())


def transitions(bits):
    return np.count_nonzero(bits != np.r_[False, bits[:-1]])


def book_block(t, r, c, peak):
    v = t.lengths
    ends = t.ends
    start = ends - v
    stop = np.array(list(t.tiles()))
    last = ends[stop - 1]
    first = np.r_[0, last[:-1]]
    size = last - first
    whole = int(last[-1])
    empty_final = int(size[-1] >= LIMIT)
    assert whole == t.row["program_bytes"] and len(size) + empty_final == r["tile_calls"]
    assert np.all(size[:-1] >= LIMIT)
    p = np.flatnonzero(v > 128)
    assert len(p) == r["jump64"] == r["actions"]
    assert v[p].sum() == r["omitted"]
    tile = np.searchsorted(stop, p, side="right")
    end_tile = np.r_[tile[:-1] != tile[1:], True] if len(p) else np.array([], bool)
    new_tile = np.r_[True, end_tile[:-1]] if len(p) else np.array([], bool)
    prev = np.r_[0, np.flatnonzero(end_tile) + 1]
    counts = np.bincount(tile, minlength=len(size))
    marked = counts > 0
    initial = start[p[new_tile]] - first[marked]
    assert (counts <= 510).all()
    m = np.count_nonzero(marked)
    assert m == r["initial64"] and len(size) - m + empty_final == r["empty_tiles"]
    assert np.array_equal(np.diff(prev), counts[marked])
    assert (initial >= 0).all()
    # Stop just before the next marked word, using no output-order
    # assumption about the lengths of visits between marks.
    end = ends[p]
    limit = np.roll(start[p], -1)
    limit[end_tile] = last[marked]
    gap = limit - end
    assert (gap >= 0).all()
    rem = gap % 64
    head = end + rem - 64
    chunks = gap // 64
    power = v[p] + rem
    assert np.all(power <= 16447)
    assert np.all(head >= start[p]) and np.all(head + 64 <= limit)
    assert np.array_equal(head + 64 + chunks * 64, limit)
    assert int(chunks.sum() + (initial // 64).sum()) == r["full64"]
    masked = (64 - rem).sum()
    assert int(whole + masked - v[p].sum()) == r["output_read"]
    assert whole == size[~marked].sum() + initial.sum() + gap.sum() + v[p].sum()
    c.update(
        programs=1,
        output=whole,
        calls=r["tile_calls"],
        empty=r["empty_tiles"],
        omitted=v[p].sum(),
        marked=m,
        initial=initial.sum(),
        initial_groups=(initial // 64).sum(),
        empty_bytes=size[~marked].sum(),
        masked=masked,
        actions=len(p),
        page_visits=len(v),
        pages=len(t.sizes),
        post_groups=chunks.sum(),
        zero_gap=np.sum(gap == 0),
        first_bytes=(initial % 64).sum(),
        tails=gap.sum(),
        remainder=rem.sum(),
        interior_gap=gap[~end_tile].sum(),
        gap0_full_mask=np.sum(rem == 0) * 64,
        gap_positive_mask=(64 - rem[rem > 0]).sum(),
        all_read=r["output_read"],
        regular=r["full64"],
        power_sum=power.sum(),
        ordinary64_before=np.sum(initial >= 64),
    )
    for k, a in dict(
        marked_tile=size[marked],
        all_tile=size,
        power=power,
        gap=gap,
        regular=chunks,
        marked_per_tile=counts,
        prefix=initial,
        word=v[p],
        action_end=end - first[tile],
    ).items():
        peak[k] = max(peak[k], int(a.max(initial=0)))
    if not len(p):
        return
    valid = first[marked] + initial % 64 >= 64
    c.update(
        prefix_frame=valid.sum(),
        first_marked_ok=valid[0].item(),
        prefix_masked=(64 - initial[valid] % 64).sum(),
        terminal_post_groups=chunks[end_tile].sum(),
        terminal_runs=(chunks[end_tile] > 0).sum(),
        zero_merge=np.count_nonzero((rem == 0) & (chunks > 0)),
        zero_changes=transitions((rem == 0) & (chunks > 0)),
    )
    assert np.all(first[marked][valid] + initial[valid] % 64 <= start[p[new_tile]][valid])
    for upto in (16, 32, 48):
        # Delaying one or more independent 16-byte lanes to the next
        # group is possible only if such a group remains in THIS gap.
        short = (rem > 0) & (rem <= upto) & (chunks > 0)
        c.update(
            {
                f"merge_{upto}_{k}": q
                for k, q in dict(
                    hits=short.sum(),
                    transitions=transitions(short),
                    last_group=np.sum(short & (chunks == 1)),
                    hidden=(64 - rem[short]).sum(),
                    interior=(short & ~end_tile).sum(),
                    overflow=np.sum(short & (power + 64 > 16447)),
                    surplus=np.sum(short & (rem + 16 <= upto)),
                ).items()
            }
        )
    # A 65599-byte borrowed slice permits a 64-byte load starting
    # at any u16. A <65536 tile can sit at its left edge or be
    # rebased to any preceding byte as long as the slice fits.
    for view in (32768, 40960, 49152, 57344, 65535):
        frame = view + 64
        base = np.minimum(first, max(0, whole - frame))
        eligible = (size <= view) & (whole >= frame)
        fit = eligible[tile]
        direct = (size <= view) & (whole - first >= view + 1)
        assert (base <= first).all()
        assert np.all(base[eligible] + frame <= whole)
        assert np.all(last[eligible] <= base[eligible] + frame)
        assert np.all(first[eligible] >= base[eligible])
        begin = base[tile[fit]]
        for offset in (head[fit] - begin, limit[fit] - 64 - begin):
            assert np.all((offset >= 0) & (offset <= view))
            assert np.array_equal(offset, offset.astype(np.uint16))
        c.update(
            {
                f"bound_{view}_{k}": a
                for k, a in dict(
                    marked=np.sum(marked & (size <= view)),
                    tiles=np.sum(eligible & marked),
                    marks=fit.sum(),
                    direct=direct[tile].sum(),
                    bytes=size[eligible & marked].sum(),
                    groups=chunks[fit].sum() + ((initial // 64)[eligible[marked]]).sum(),
                    fallback_words=v[p[~fit]].sum(),
                    fallback_mask=(64 - rem[~fit]).sum(),
                    fallback_groups=chunks[~fit].sum(),
                    fallback_tiles=np.sum(~eligible & marked),
                ).items()
            }
        )
    for k in (255, 511, 1023, 2047, 4095, 8191, 16383):
        c[f"power_{k}"] += np.sum(power <= k)
        # Require one decision per tile or Program, never silently divert
        # the odd mark that would need an extended factor.
        ok = np.bincount(tile[power > k], minlength=len(size)) == 0
        c[f"power_{k}_tile"] += np.sum(ok[tile])
        c[f"power_{k}_block"] += len(p) * int(ok.all())
    for k in (1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 64):
        fits = chunks >= k
        c.update(
            {
                f"chunks_{k}_{key}": z
                for key, z in dict(
                    spans=fits.sum(),
                    groups=chunks[fits].sum(),
                    changes=transitions(fits),
                    unrolled=(chunks // k).sum(),
                    residual=(chunks % k).sum(),
                ).items()
            }
        )
    for k in (1, 4, 8, 16, 24, 32, 48, 64):
        hit = rem < k
        c.update(
            {
                f"rem_{k}_{key}": z
                for key, z in dict(
                    hits=hit.sum(),
                    masked=(64 - rem[hit]).sum(),
                    changes=transitions(hit),
                    zero_followed=np.count_nonzero(hit & (chunks == 0)),
                ).items()
            }
        )
    for i, num in enumerate(np.bincount(rem, minlength=64)):
        c[f"residue_{i:02d}"] += num
    c.update(
        fixed_start=np.sum(whole - first[tile] >= 65536),
        absolute_short=np.sum(limit <= 65535),
        contain_next=np.count_nonzero(~end_tile),
        seam_within_line=np.sum(head % 64 == 0),
        full_group_step=np.sum(chunks > 0),
        pair_groups=(chunks // 2).sum(),
        repeat_single=(chunks % 2).sum(),
        reduced_lanes=sum(int(np.sum(rem <= k)) for k in (0, 16, 32, 48)),
        end_gaps=gap[end_tile].sum(),
    )


def census(split, layout):
    path = HOME / check_name(REF, "aot", layout) / "wikidata.tsv"
    (ref,) = [a for a in COUNTS if a["split"] == split]
    assert ref["digest"] == digest(path)
    records = {r["open"]: r for r in table(path) if r["emit"]}
    c = Counter()
    peak = Counter()
    for t in traces(split, layout):
        r = records.get(t.row["open"])
        if r:
            assert r["crc"] == t.row["crc"] and r["i"] == t.row["i"]
            book_block(t, r, c, peak)
    w = ref["counts"]
    for a, b in dict(
        programs="emit",
        marked="initial64",
        actions="jump64",
        regular="full64",
        calls="tile_calls",
        empty="empty_tiles",
        all_read="output_read",
        omitted="omitted",
        pages="pages",
    ).items():
        assert c[a] == w[b], (a, c[a], w[b])
    assert c["masked"] == READ[split]["masked"] == c["gap0_full_mask"] + c["gap_positive_mask"]
    assert (
        c["regular"] * 64 + c["actions"] * 64 + c["first_bytes"] + c["empty_bytes"] == c["all_read"]
    )
    assert c["omitted"] + c["all_read"] == c["output"] + c["masked"]
    assert c["post_groups"] + c["initial_groups"] == c["regular"]
    assert c["remainder"] + c["omitted"] == c["power_sum"]
    assert c["remainder"] + 64 * c["post_groups"] == c["tails"]
    assert c["rem_64_hits"] == c["actions"]
    assert c["masked"] == c["rem_64_masked"]
    assert sum(c[f"residue_{j:02d}"] for j in range(64)) == c["actions"]
    return dict(split=split, counts=plain(c), maxima=plain(peak))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    a = p.parse_args()
    results = [census(a.split, layout) for layout in FLAGS]
    assert results[0] == results[1]
    print(json.dumps(results[0], sort_keys=True, indent=2))
