"""F31. Sufficient event classes for the paper costs. Scratch only."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

from decline_census import DEV
from edit_paths import visits
from lab import FLAGS, HERE, HOME, digest
from repeated import ROOT as OLD
from spill_census import records
from value_counts import changes

ROOT = HERE / "results/f31"


@cache
def old_paths():
    return {l: p["paths"] for l, p in json.loads((OLD / "editor.json").read_bytes()).items()}


def row(t, r, split, l):
    z, mass, degree, first, actions = changes(t, r, split, l)
    assert not (r["late_dense"] or r["retry"]) and r["direct_seal"]
    assert z.stop >= z.size
    assert r["prepare"] == r["emit"]
    exact = {}
    canonical = {}
    values = {}
    data = []
    for i, a in enumerate(actions):
        steps = a.steps
        assert len(steps) >= 1
        same = exact.setdefault((a.old, steps), len(exact))
        zero = canonical.setdefault((a.old, a.adjusted), len(canonical))
        word = values.setdefault(a.spelling, len(values))
        path = visits(a, i + 1 == len(actions))
        slots = {k: sum(d[x]["ops"] * n for x, n in path.items()) for k, d in old_paths().items()}
        data.append(
            dict(
                old=a.old,
                w=len(a.word),
                n=len(a.spelling),
                j=steps[0][0],
                letter=steps[0][1],
                v=a.counts[0],
                grouped=len(steps),
                operations=[(j, x, a.word[j]) for j, x in steps],
                same=same,
                adjusted=zero,
                value=word,
                row=a.row,
                degree=int(degree[a.old]),
                first=int(first[a.old]),
                mass=int(mass[a.old]),
                live=int(z.count[a.old]),
                slots=slots,
            )
        )
    assert sum(v["n"] for v in data if v["n"] > 16) == t.row["edit_tape_bytes"]
    return dict(
        open=t.row["open"],
        active=int(r["emit"]),
        output=t.row["crc_bytes"],
        stock=8 * t.row["crc_steps"],
        raw_words=z.size - len(data),
        raw_tape=t.row["seal_long_bytes"],
        stop=z.stop,
        edits=data,
    )


def file(split, l):
    return HOME / f"f31-data-{split}-{l}.jsonl"


def generate(split):
    facts = {}
    paths = json.loads((OLD / f"body-{split}.json").read_bytes())
    for l in FLAGS:
        path = file(split, l)
        q = Counter()
        with path.open("w") as f:
            for t, r in records(split, l):
                token = row(t, r, split, l)
                edits = token["edits"]
                q.update(
                    programs=1,
                    active=token["active"],
                    output=token["output"],
                    stock=token["stock"],
                    edits=len(edits),
                    hits=sum(a["grouped"] for a in edits),
                )
                for k, d in old_paths().items():
                    q["body" + k] += (
                        sum(x["slots"][k] for x in edits) + int(bool(edits)) * d["start"]["ops"]
                    )
                f.write(json.dumps(token, sort_keys=True) + "\n")
        assert all(q["body" + k] == d["all"]["ops"] for k, d in paths.items())
        facts[l] = dict(**q, sha=digest(path))
        print(l, split, facts[l], flush=True)
    assert facts["D"] == facts["J"]
    (ROOT / f"events-{split}.json").write_text(
        json.dumps(facts["D"], sort_keys=True, indent=1) + "\n"
    )


@cache
def events(split):
    meta = json.loads((ROOT / f"events-{split}.json").read_bytes())
    assert {digest(file(split, l)) for l in FLAGS} == {meta["sha"]}
    return [json.loads(s) for s in file(split, "D").read_text().splitlines()]


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", nargs="+", choices=(*DEV, "held"), default=DEV)
    ROOT.mkdir(exist_ok=True)
    for split in p.parse_args().split:
        generate(split)
