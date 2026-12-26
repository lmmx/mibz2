"""F30b. Replay each RLE1 expansion from raw source, including the zero-count identity."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from typing import NamedTuple

from decline_census import DEV
from hit_values import source
from lab import FLAGS, HOME, digest
from ordered_groups import plain
from repeated import ROOT
from script_counts import matched
from spill_census import records


class Change(NamedTuple):
    old: int
    k: int
    row: int
    steps: tuple
    word: bytes
    spelling: bytes

    @property
    def counts(self):
        return tuple(self.word[p] for p, _ in self.steps)

    @property
    def adjusted(self):
        return tuple((p, a if self.word[p] else 0) for p, a in self.steps)

    @property
    def local(self):
        return all(p + 4 <= len(self.word) for p, _ in self.steps)


def changes(t, r, split, l):
    z, mass, degree, first, data = matched(t, r, split, l)
    assert len(data) == t.row["edit_words"]
    corpus = "wikidata" if split in ("train", "held") else split
    src = source(corpus, l, r["open"])
    assert list(src) == list(dict.fromkeys(v[0] for v in data))
    actions = []
    for old, k, value, row, steps in data:
        word = src[old]
        assert len(word) == t.widths[old] and z.count[k] == 1
        assert old >= 256 or word == bytes([old])
        seen = 0
        expected = bytearray()
        for pos, letter in steps:
            assert seen <= pos < len(word)
            count = word[pos]
            assert count != letter and word[pos + 1 : pos + 4] != bytes([count]) * 3
            if pos >= 4:
                assert word[pos - 4 : pos] == bytes([letter]) * 4
            expected += word[seen:pos]
            expected += bytes([letter]) * count
            seen = pos + 1
        expected += word[seen:]
        assert expected == value
        q = Change(old, k, row, steps, word, value)
        assert len(value) == len(word) + sum(q.counts) - len(steps)
        actions.append(q)
    return z, mass, degree, first, actions


def volume(c, tag, a):
    p = tag + "_"
    n = len(a.spelling)
    w = len(a.word)
    h = len(a.steps)
    c[tag] += 1
    c[p + "bytes"] += n
    c[p + "hits"] += h
    c[p + "source"] += w
    c[p + "copies"] += w - h
    c[p + "repeat"] += sum(a.counts)
    c[p + "local"] += a.local
    c[p + "one"] += h == 1
    c[p + "from_short"] += w <= 16
    c[p + "zero"] += n == 0
    c[p + "byte"] += n == 1
    c[p + "short"] += n <= 16
    c[p + "long"] += n > 16
    c[p + "tape"] += n * (n > 16)
    c[p + "wide"] += n > 128
    if n > 128:
        c[p + "seed"] += n
        c[p + "vectors"] += (n + 15) // 16
        c[p + "partial"] += n % 16 != 0
        c[p + "products"] += 2 * ((n + 15) // 16) + 1
        c[p + "local_wide"] += a.local
        c[p + "local_seed"] += n * a.local
        c[p + "hits_wide"] += h
        c[p + "inside_wide"] += sum(j + 4 <= w for j, _ in a.steps)


def inspect(t, r, split, l):
    z, mass, degree, first, data = changes(t, r, split, l)
    counter = Counter(programs=1, emit=r["emit"], visits=len(t.codes), total=t.row["crc_bytes"])
    previous = None
    seen = {}
    for a in data:
        key = (a.old, a.adjusted)
        assert key not in seen or seen[key] == a.spelling
        seen[key] = a.spelling
        volume(counter, "all", a)
        if previous is not None and previous.old == a.old:
            volume(counter, "raw", a)
            equal = previous.spelling == a.spelling
            identical = previous.steps == a.steps
            canonical = previous.adjusted == a.adjusted
            assert not identical or canonical
            assert not canonical or equal
            for name, test in (
                ("equal", equal),
                ("same", identical),
                ("canonical", canonical),
                ("letters", canonical and not identical),
                ("residual", equal and not canonical),
                ("false", not equal),
                ("single", len(a.steps) == 1 and identical),
                ("literal", canonical and len(a.steps) == 1),
                ("incoming", canonical and a.steps[0][0] < 4),
                ("inside", canonical and a.steps[0][0] >= 4),
                ("adjacent", canonical and a.row == previous.row + 1),
                ("shared", canonical and a.local),
                ("internal", canonical and a.local and a.steps[0][0] >= 4),
                (
                    "guard",
                    canonical
                    and identical
                    and a.local
                    and a.steps[0][0] >= 4
                    and len(a.steps) == 1,
                ),
                ("all_used", canonical and z.count[a.old] == 0),
                ("oneband", canonical and degree[a.old] == 1),
                ("declared", canonical and first[a.old] > 1),
            ):
                if test:
                    volume(counter, name, a)
        previous = a
    assert counter["same"] + counter["letters"] + counter["residual"] == counter["equal"]
    assert counter["equal"] + counter["false"] == counter["raw"]
    assert counter["all"] == len(data)
    return plain(counter)


def census(split):
    report = {}
    old = json.loads((ROOT / f"scripts-{split}.json").read_bytes())
    for l in FLAGS:
        total = Counter()
        accepted = Counter()
        blocks = []
        for t, r in records(split, l):
            row = inspect(t, r, split, l)
            blocks.append(dict(open=r["open"], **row))
            total.update(row)
            if r["emit"]:
                accepted.update(row)
        for key, q in (("all", total), ("accepted", accepted)):
            for tag, orig in (
                ("all", "actual"),
                ("same", "adjacent"),
                ("equal", "adjacent_value"),
                ("single", "adjacent_once"),
            ):
                for k, bit in (
                    ("", ""),
                    ("_bytes", "_bytes"),
                    ("_source", "_origin"),
                    ("_hits", "_hits"),
                    ("_vectors", "_seed_vectors"),
                    ("_seed", "_seed_bytes"),
                ):
                    assert q[tag + k] == old[key].get("any_" + orig + bit, 0)
        path = HOME / f"f30-words-{split}-{l}.jsonl"
        path.write_text("".join(json.dumps(v, sort_keys=True) + "\n" for v in blocks))
        report[l] = dict(all=total, accepted=accepted, sha=digest(path))
        print(
            l,
            split,
            [
                total[k]
                for k in (
                    "equal",
                    "same",
                    "letters",
                    "residual",
                    "canonical",
                    "canonical_seed",
                    "canonical_tape",
                    "canonical_vectors",
                    "canonical_products",
                    "canonical_hits_wide",
                    "canonical_inside_wide",
                    "guard_seed",
                )
            ],
            flush=True,
        )
    assert report["D"] == report["J"]
    (ROOT / f"values-{split}.json").write_text(
        json.dumps(report["D"], sort_keys=True, indent=1) + "\n"
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    for split in p.parse_args().split:
        census(split)
