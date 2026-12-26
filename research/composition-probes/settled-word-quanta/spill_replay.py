"""F27c. Derive mixed pages and the exact CRC and seed bill from ordinary traces."""

from __future__ import annotations

import argparse
import json
from collections import Counter

import numpy as np
from decline_census import DEV, ROOT, TEST
from geometry import LIMIT
from lab import FLAGS, HOME
from ordered_groups import plain
from page_mix import MODES
from spill_census import positions, records

from runs import split_runs


def checksum(t, z):
    v = t.lengths
    p = np.flatnonzero(v > 128)
    ends = t.ends
    out = int(ends[-1])
    stop = np.array(list(t.tiles()))
    finish = ends[stop - 1]
    start = np.r_[0, finish[:-1]]
    sizes = finish - start
    empty = sizes[-1] >= LIMIT
    # Empty action set uses original update_with, including all
    # multiples but the last 64 B group. The final empty flush can
    # never contribute a carryless multiply.
    page = np.searchsorted(stop, p, side="right")
    n = np.bincount(page, minlength=len(stop))
    no = n == 0
    assert n.max() <= 510
    base_mul = np.maximum(0, sizes[no] // 64 - 1).sum() * 8
    first = np.r_[True, page[1:] != page[:-1]] if len(p) else np.array([], bool)
    last = np.r_[page[1:] != page[:-1], True] if len(p) else np.array([], bool)
    begin = ends[p] - v[p]
    init = begin[first] - start[page[first]]
    gap = np.roll(begin, -1)
    gap[last] = finish[page[last]]
    gap -= ends[p]
    assert np.all(gap >= 0) and np.all(init >= 0)
    assert out == v[p].sum() + gap.sum() + init.sum() + sizes[no].sum()
    assert len(init) == (~no).sum()
    post = gap // 64
    full = post.sum() + (init // 64).sum()
    wanted = sizes[no].sum() + init.sum() + 64 * (len(p) + post.sum())
    assert wanted == out - v[p].sum() + (64 - gap % 64).sum()
    # ONE preconditioner per marked tile, one independent word
    # contribution per distinct wide descriptor, and eight per step.
    raw = t.widths[z.raw & (t.widths > 128)]
    edit = t.widths[z.edited & (t.widths > 128)]
    assert t.widths.max() <= 16384

    def vectors(vals):
        return ((vals + 15) // 16).sum()

    spec = vectors(raw) * 2 + len(raw)
    tail = vectors(edit) * 2 + len(edit)
    work = spec + tail + base_mul + len(init) + 8 * (len(init) + len(p) + full)
    return Counter(
        initial64=len(init),
        full64=full,
        tile_calls=len(stop) + int(empty),
        empty_tiles=no.sum() + int(empty),
        weighted_vectors=vectors(raw) + vectors(edit),
        weighted_partial=(raw % 16 != 0).sum() + (edit % 16 != 0).sum(),
        seed_words=len(raw) + len(edit),
        seed_bytes=raw.sum() + edit.sum(),
        joined_words=len(raw),
        joined_bytes=raw.sum(),
        output_read=wanted,
        poly_mul=work,
        actions=len(p),
        omitted=v[p].sum(),
        jump64=len(p),
        post_groups=post.sum(),
        chunks_1_spans=(post > 0).sum(),
        marked=len(init),
        terminal_runs=(post[last] > 0).sum(),
        terminal_post_groups=post[last].sum(),
        ordinary64_before=(init >= 64).sum(),
        initial_groups=(init // 64).sum(),
        raw_mul=spec,
        edited_mul=tail,
        stock_mul=t.row["crc_steps"] * 8,
        baseline=out,
        stock_steps=t.row["crc_steps"],
        programs=1,
    )


def layout(t, z, move):
    # move[code] is true for a fast short routed to a suffix head.
    assert not np.any(move & ~z.short)
    w = t.lengths
    promoted = move[t.codes]
    head = promoted | (w > 16)
    pos = np.r_[0, t.ends]
    endpage = t.sizes.cumsum()
    total = pos[-1]
    high = (max(128, int(t.widths.max())) + 63) & ~63
    starts, stop, short, exception = split_runs(t, head)
    pid = np.searchsorted(endpage, starts, side="right")
    pid[stop == starts] -= 1
    left = endpage[pid] - starts
    ok = (left >= 8) & (total >= 65664) & (total - pos[starts] >= 4096 + high)
    s, b, a, exc, part, rem = (v[ok] for v in (starts, stop, short, exception, pid, left))
    full = a // 8
    esc = exc & (rem >= 8 * (full + 1))
    width = 8 * full + np.where(esc, a % 8 + 1, 0)
    assert np.all((s + width <= b) & (width > 0))
    assert np.all(s[1:][part[1:] == part[:-1]] == (s + width)[:-1][part[1:] == part[:-1]])
    rest = rem - width
    again = np.r_[part[:-1] == part[1:], False] if len(part) else np.array([], bool)
    why = np.where(again, 0, np.where(rest == 0, 1, np.where(rest < 8, 2, 3)))
    assert not np.any((~again) & (rest >= 8) & (total - pos[s + width] >= 4096 + high))
    assert np.all(esc[again])
    # Exact suffix count, even on pages with no full group.
    p_begin = endpage - t.sizes
    early = t.sizes < 8
    room = (total - pos[p_begin] >= 4096 + high) & (total >= 65664)
    eligible = (~early) & room
    assert np.array_equal(np.flatnonzero(eligible), np.unique(part))
    seen = np.zeros(len(t.sizes), dtype=np.int64)
    np.add.at(seen, part, width)
    assert np.all(seen <= t.sizes)
    groups = full.sum()
    chosen = b[esc] - 1
    forwarded = promoted[chosen]
    copies = forwarded.sum()
    tails = w[chosen]
    extra = np.maximum(0, (tails - 65) // 64)
    assert np.array_equal(extra > 0, tails > 128)
    assert np.all(pos[chosen] + 128 <= total)
    assert np.all(pos[chosen] - pos[s[esc]] <= 255 * 16)
    short_n = (width - esc).sum()
    exact_short = (w <= 16).sum() - short_n - copies
    exact_long = (w > 16).sum() - esc.sum() + copies
    assert exact_short + exact_long + seen.sum() == len(w)
    # Each shifted status is counted separately from position.
    phase = a[esc] % 8
    fast = Counter(
        pages=len(endpage),
        groups=groups,
        views=len(s),
        clamp=(total - pos[s] < 65664).sum(),
        group_short=short_n,
        head_read=esc.sum(),
        continuation64=extra.sum(),
        exact_short=exact_short,
        exact_long=exact_long,
        exact_calls=(seen < t.sizes).sum(),
        group_actions=(tails > 128).sum(),
        high=high,
        promoted=copies,
        promoted_all=promoted.sum(),
        promoted_at_end=promoted.sum() - copies,
        forwarded_zero=(tails == 0).sum(),
        exit_first=(phase == 0).sum(),
        narrow=7 * groups + np.maximum(0, phase - 1).sum(),
        fast_overstore=16 * short_n + 128 * len(tails) + 64 * extra.sum(),
        fast_bytes=(pos[s + width] - pos[s]).sum(),
        raw_forwarded=(forwarded & z.raw[t.codes[chosen]]).sum(),
        fast_width=tails[forwarded].sum(),
        short_codes=(w <= 16).sum(),
        long_codes=(w > 16).sum(),
        starts=len(w),
        programs=1,
    )
    for i, x in enumerate(np.bincount(phase, minlength=8)):
        fast[f"exit{i}"] = x
    # Match F21 independently. At most seven trailing unconsumed
    # codes remain per eligible page unless the output guard fails.
    pc = Counter(
        {
            "enter/short": early.sum(),
            "enter/guard": (~early & ~room).sum(),
            "enter/again": eligible.sum(),
            "ordinary/again": groups - (~esc).sum(),
            "ordinary/short": ((~esc) & (why == 2)).sum(),
            "ordinary/empty": ((~esc) & (why == 1)).sum(),
        }
    )
    keys = np.bincount((extra * 8 + phase) * 4 + why[esc])
    for i in np.flatnonzero(keys):
        pc[f"exit{i // 4 % 8}/{i // 32}/{MODES[i % 4]}"] = keys[i]
    assert sum(pc.values()) == len(endpage) + groups + esc.sum()
    assert sum(n for k, n in pc.items() if k.endswith(("/guard", "/short"))) == fast["exact_calls"]
    assert sum(
        n for k, n in pc.items() if k.endswith("/again") and not k.startswith("ordinary")
    ) == len(s)
    # Same first/repeat convention as F17. Offset has no literal probe.
    hist = Counter(
        {"first/ordinary": (full != 0).sum(), "repeat/ordinary": np.maximum(0, full - 1).sum()}
    )
    keys = np.bincount(2 * (extra * 8 + phase) + (full[esc] > 0))
    for i in np.flatnonzero(keys):
        kind = "repeat" if i % 2 else "first"
        hist[f"{kind}/exit{i // 2 % 8}/{i // 16}"] = keys[i]
    assert sum(hist.values()) == groups + esc.sum()
    return dict(fast=plain(fast), paths=plain(pc), batch=plain(hist))


def check_old(ref, base, crc):
    for name, x in (("checksum", crc), ("group", base["fast"])):
        for k, v in x.items():
            if k in ref:
                assert ref[k] == v, (name, k, v, ref[k], ref["open"])


def event(t, r):
    z = positions(t)
    assert z.size <= z.stop
    crc = plain(checksum(t, z))
    old = layout(t, z, np.zeros(len(z.count), dtype=bool))
    if r["emit"]:
        check_old(r, old, crc)
    else:
        assert r["poly_mul"] == crc["raw_mul"] and r["joined_words"] == crc["joined_words"]
    stay = (z.edited & z.short) | (z.raw & z.overflow)
    keep = layout(t, z, z.overflow) if z.overflow.any() else old
    raw = layout(t, z, stay) if (stay != z.overflow).any() else keep
    return dict(open=r["open"], active=r["emit"], crc=crc, ideal=old, spill=keep, stay=raw)


def aggregate(rows, k):
    return {
        field: dict(sum((Counter(x[k][field]) for x in rows), Counter()))
        for field in ("fast", "paths", "batch")
    }


def run(split, layout_name):
    target = HOME / f"spill-{split}-{layout_name}.jsonl"
    x = []
    with target.open("w") as fd:
        for t, r in records(split, layout_name):
            entry = event(t, r)
            x.append(entry)
            print(json.dumps(entry, sort_keys=True), file=fd)
    c = Counter()
    for a in x:
        c.update(a["crc"])
    old = aggregate([row for row in x if row["active"]], "ideal")
    if split in ("train", "held"):
        prior = json.loads((ROOT.parent / f"f21/mix-{split}.json").read_bytes())["counts"]
        assert +Counter(prior) == Counter(old["paths"])
    out = {k: aggregate(x, k) for k in ("ideal", "spill", "stay")}
    return dict(crc=c, old=old, **out)


if __name__ == "__main__":
    from lab import digest

    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--held", action="store_true")
    p.add_argument("--split", nargs="+", choices=(*DEV, *TEST))
    p.add_argument("--layout", nargs="+", choices=list(FLAGS), default=list(FLAGS))
    a = p.parse_args()
    for split in a.split or (TEST if a.held else DEV):
        paths = []
        for l in a.layout:
            out = run(split, l)
            paths.append(digest(HOME / f"spill-{split}-{l}.jsonl"))
            assert len(set(paths)) == 1
            ref = out["ideal"]["fast"]
            z = out["crc"]
            print(
                split,
                l,
                *(
                    round(100 * (1 - z[num] / z[den]), 3)
                    for num, den in (("poly_mul", "stock_mul"), ("output_read", "baseline"))
                ),
                {
                    k: (
                        out[k]["fast"]["head_read"] - ref["head_read"],
                        out[k]["fast"]["groups"] - ref["groups"],
                    )
                    for k in ("spill", "stay")
                },
                flush=True,
            )
        if set(a.layout) == set(FLAGS):
            out.update(sha=paths[0])
            (ROOT / f"replay-{split}.json").write_text(
                json.dumps(out, indent=1, sort_keys=True) + "\n"
            )
