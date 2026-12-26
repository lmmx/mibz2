"""F27d. Compare original and edited occupancy. Priceable online choices only."""

from __future__ import annotations

import argparse
import hashlib
import json
from collections import Counter
from dataclasses import dataclass

import numpy as np
from decline_census import DEV, ROOT
from lab import FLAGS, HOME
from ordered_groups import plain
from spill_census import positions, records

# Bytes here are slot class coordinates. A full store can start at 508.
# Reserving 64 coordinates leaves 64, 32, 21 or 16 extra starts, according
# to the step. Literal addresses and the zero code do not take this path.
RESERVES = (32, 64, 96, 128, 192, 256)
SPANS = (1, 2, 4, 8)


@dataclass(frozen=True)
class Rule:
    reserve: int
    span: int

    @property
    def name(self):
        return f"B{self.reserve}x{self.span}" if self.reserve else "Full"


RULES = [Rule(0, 0)] + [Rule(r, n) for r in RESERVES for n in SPANS]


def original(t, z, r, split, l, prior, sha=None):
    op = t.row["open"]
    corpus = "wikidata" if split in ("train", "held") else split
    if prior:
        assert split == "train"
        file = HOME / f"preedit-{l}/{op:04}.ids"
        before = np.fromfile(file, dtype="<u4")
        assert int(before[0]) == r["band_count"]
        before = before[1:]
    else:
        file = HOME / f"mass-{corpus}-{l}/{op:04}.mass"
        v = np.fromfile(file, dtype="<u4")
        n = int(v[1])
        assert n == t.original and v[0] == r["band_count"] and len(v) == 2 + len(t.widths)
        before = v[2 + n :]
    if sha is not None:
        sha.update(hashlib.sha256(file.read_bytes()).digest())
    assert len(before) == t.row["edit_words"] and (before < t.original).all()
    counts = z.count.copy()
    counts[t.original :] = 0
    np.add.at(counts, before, 1)
    assert counts.sum() == len(t.codes) and (counts[256 : t.original] > 0).all()
    if not prior:
        assert np.array_equal(counts[:n], v[2 : 2 + n])
    counts[t.original :] = 1
    return counts


def order(t, z):
    # Only nonliteral raw short entries compete for a class before edits.
    for width in range(2, 17):
        ids = np.flatnonzero((t.widths == width) & z.raw)
        if len(ids):
            yield ids, (width + 3) // 4


def keep(caps, prior, rule, detail=False):
    # A rare band crosses its lower threshold once. After that, only
    # larger bands can consume further addresses. Prefix occupation
    # depends exclusively on earlier accepted codes.
    loose = np.zeros(len(prior), dtype=bool)
    if detail:
        starts = np.full(len(prior), -1, dtype=np.int64)
    for ids, step in caps:
        all0 = 508 // step + 1
        cold = (508 - rule.reserve) // step + 1
        if len(ids) <= cold:
            if detail:
                starts[ids] = np.arange(len(ids)) * step
            continue
        rest = ids[cold:]
        loose[rest] = True
        use = rest[prior[rest] > rule.span][: all0 - cold]
        loose[use] = False
        if detail:
            accepted = ids[~loose[ids]]
            starts[accepted] = np.arange(len(accepted)) * step
    return (loose, starts) if detail else loose


def check_step(t, z, span, rule, caps):
    loose, starts = keep(caps, span, rule, True)
    at = [0] * 17
    for i in range(256, t.original):
        w = int(t.widths[i])
        if w > 16:
            continue
        low = rule.reserve if span[i] <= rule.span else 0
        assert loose[i] == (at[w] > 508 - low)
        if not loose[i]:
            assert starts[i] == at[w] and at[w] <= 508
            at[w] += (w + 3) // 4


def facts(t, z, mass):
    base = z.raw & z.overflow
    pair = base & (t.widths == 2)
    high = pair & (mass >= 8)
    single = (t.widths == 2) & (mass == 1) & z.raw
    return Counter(
        programs=1,
        total_spilled=base.sum(),
        sealed_visits=mass[base].sum(),
        final_visits=z.count[base].sum(),
        spilled_pair=pair.sum(),
        big_pair=high.sum(),
        pair_visits=z.count[pair].sum(),
        big_visits=z.count[high].sum(),
        overflow_programs=int(base.any()),
        pair_programs=int(pair.any()),
        singles=single.sum() * int(base.any()),
        singles_pair=single.sum() * int(pair.any()),
        zeros=(t.widths == 0).sum(),
        aliases=(z.edited & (t.widths <= 1)).sum(),
    )


def evaluate(split, l, prior):
    sha = hashlib.sha256()
    observed = Counter()
    results = {rule.name: Counter() for rule in RULES}
    for t, r in records(split, l):
        z = positions(t)
        mass = original(t, z, r, split, l, prior, sha)
        caps = list(order(t, z))
        observed.update(facts(t, z, mass))
        for rule in RULES:
            spill = keep(caps, mass, rule)
            if rule.reserve == 0:
                assert np.array_equal(spill, z.raw & z.overflow)
            if t.row["open"] <= 3 or (split == "train" and z.overflow.any()):
                check_step(t, z, mass, rule, caps)
            peaks = spill.sum() + z.tail.sum() - (z.raw & z.overflow).sum()
            assert peaks + 17 * 512 <= z.stop
            c = results[rule.name]
            c.update(
                affected=int(spill.any()),
                spilled=spill.sum(),
                visits=z.count[spill].sum(),
                sealed=mass[spill].sum(),
                exits=(mass[spill] <= rule.span).sum(),
                edits=z.edited.sum(),
                wide=t.row["long"],
                raw=z.raw.sum(),
            )
            c["peak"] = max(c["peak"], peaks)
            c["most_visits"] = max(c["most_visits"], z.count[spill].sum())
    if prior:
        doc = json.loads((ROOT.parent / "capacity.json").read_bytes())
        assert sha.hexdigest() == doc["ids_digest"]
    return dict(
        sha=sha.hexdigest(), counts=plain(observed), rules={k: plain(v) for k, v in results.items()}
    )


def census(split, prior):
    first = None
    for l in FLAGS:
        data = evaluate(split, l, prior)
        if first is not None:
            assert data == first
        first = data
    if not prior and split == "train":
        f2 = json.loads((ROOT / "band-original.json").read_bytes())
        assert {k: v for k, v in data.items() if k != "sha"} == {
            k: v for k, v in f2.items() if k != "sha"
        }
    target = "original" if prior else split
    (ROOT / f"band-{target}.json").write_text(json.dumps(data, sort_keys=True, indent=1) + "\n")
    print(split, target, data["counts"], flush=True)
    print(sorted((v["visits"], v["spilled"], k) for k, v in data["rules"].items())[:4], flush=True)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--prior", action="store_true")
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    a = p.parse_args()
    for split in ["train"] if a.prior else a.split:
        census(split, a.prior)
