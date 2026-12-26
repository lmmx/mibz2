"""F30. Exact adjacent RLE1 transformations, independent of the generated variants."""

from __future__ import annotations

import argparse
import json
from collections import Counter

from decline_census import DEV
from hit_control import script
from lab import FLAGS, HOME, digest
from ordered_groups import plain
from repeated import ROOT, keys
from spill_census import records


def matched(t, r, split, l):
    corpus = "wikidata" if split in ("train", "held") else split
    z, mass, changes = keys(t, r, split, l)
    degree, first, events = script(corpus, l, r["open"])
    assert len(degree) == t.original and len(changes) == len(events)
    assert (first <= mass[: t.original]).all()
    data = []
    for (old, k, value), (row, code, steps) in zip(changes, events, strict=True):
        assert old == code
        data.append((old, k, value, row, steps))
    return z, mass, degree, first, data


def inspect(t, r, split, l):
    z, mass, degree, first, data = matched(t, r, split, l)
    assert len(data) == t.row["edit_words"] == len(t.widths) - t.original
    q = Counter(programs=1, active=int(r["emit"]), edits=len(data), outputs=t.row["crc_bytes"])
    seen = {}
    recent = {}
    last = None
    run = 0
    longest = 0
    for old, k, value, row, steps in data:
        n = len(value)
        w = int(t.widths[old])
        assert k >= t.original and z.count[k] == 1 and w > steps[-1][0] and mass[old] > 0
        key = old, steps
        assert key not in seen or seen[key] == value
        previous = last is not None and last[0] == old
        same = previous and last[-1] == steps
        close = same and row == last[-2] + 1
        result = previous and last[2] == value
        position = previous and tuple(j for j, _ in steps) == tuple(j for j, _ in last[-1])
        assert not same or result
        # Every interior count is determined by four preceding copies.
        if position and steps[0][0] >= 4:
            assert same
        run = run + 1 if same else 1
        longest = max(longest, run)
        tags = {
            "actual": True,
            "once": len(steps) == 1,
            "incoming": steps[0][0] < 4,
            "seen": key in seen,
            "latest": recent.get(old) == steps,
            "adjacent": same,
            "adjacent_source": previous,
            "adjacent_value": result,
            "adjacent_pos": position,
            "adjacent_other": previous and not result,
            "pos_other": position and not result,
            "adjacent_once": same and len(steps) == 1,
            "adjacent_several": same and len(steps) > 1,
            "interior": same and steps[0][0] >= 4,
            "interior_once": same and steps[0][0] >= 4 and len(steps) == 1,
            "consecutive": close,
            "consecutive_once": close and len(steps) == 1,
            "first_repeat": same and run == 2,
            "one_band": same and degree[old] == 1,
            "first_many": same and first[old] > 1,
            "suppressed": same and z.count[old] == 0,
        }
        for label, ok in (
            ("any", True),
            ("wide", n > 128),
            ("middle", 16 < n <= 128),
            ("short", n <= 16),
        ):
            if not ok:
                continue
            for tag, on in tags.items():
                if not on:
                    continue
                p = label + "_" + tag
                q[p] += 1
                q[p + "_hits"] += len(steps)
                q[p + "_bytes"] += n
                q[p + "_origin"] += w
                q[p + "_copy"] += w - len(steps)
                q[p + "_repeat"] += n - w + len(steps)
                q[p + "_vectors"] += (n + 15) // 16
                q[p + "_seed_bytes"] += n * (n > 128)
                q[p + "_seed_vectors"] += ((n + 15) // 16) * (n > 128)
                q[p + "_tape"] += n * (n > 16)
                q[p + "_byte"] += n == 1
                q[p + "_zero"] += n == 0
                q[p + "_short_source"] += w <= 16
        seen[key] = value
        recent[old] = steps
        last = old, k, value, row, steps
    assert q["any_adjacent"] <= q["any_latest"] <= q["any_seen"]
    assert q["any_adjacent"] + q["any_adjacent_other"] <= q["any_adjacent_source"]
    assert q["any_actual_copy"] + q["any_actual_repeat"] == q["any_actual_bytes"]
    assert q["any_actual"] == len(data)
    return plain(q), longest


def census(split):
    combined = {}
    reference = json.loads((ROOT / f"repeated-{split}.json").read_bytes())
    for l in FLAGS:
        all_rows = Counter()
        accepted = Counter()
        blocks = []
        peak = 0
        for t, r in records(split, l):
            q, longest = inspect(t, r, split, l)
            peak = max(peak, longest)
            all_rows.update(q)
            if r["emit"]:
                accepted.update(q)
            blocks.append(dict(open=r["open"], longest=longest, **q))
        for tag, a in (("all", all_rows), ("accepted", accepted)):
            ref = reference[tag]
            for kind in ("any", "wide"):
                for stat, key in (
                    ("actual", "actual"),
                    ("adjacent_value", "adjacent"),
                    ("adjacent_source", "same_previous"),
                ):
                    for suffix in ("", "_bytes", "_origin", "_vectors"):
                        assert a[f"{kind}_{stat}{suffix}"] == ref.get(f"{kind}_{key}{suffix}", 0)
        path = HOME / f"f30-hits-{split}-{l}.jsonl"
        path.write_text("".join(json.dumps(v, sort_keys=True) + "\n" for v in blocks))
        combined[l] = dict(all=all_rows, accepted=accepted, peak=peak, sha=digest(path))
        print(
            l,
            split,
            peak,
            [
                all_rows[key]
                for key in [
                    "any_actual_hits",
                    "any_adjacent",
                    "any_adjacent_source",
                    "any_adjacent_other",
                    "any_pos_other",
                    "wide_adjacent_value_bytes",
                    "wide_adjacent_bytes",
                    "wide_adjacent_once_bytes",
                    "wide_interior_once_bytes",
                    "wide_consecutive_bytes",
                    "wide_seen_bytes",
                ]
            ],
            flush=True,
        )
    assert combined["D"] == combined["J"]
    (ROOT / f"scripts-{split}.json").write_text(
        json.dumps(combined["D"], sort_keys=True, indent=1) + "\n"
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    for split in p.parse_args().split:
        census(split)
