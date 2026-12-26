"""F35. Project all changes before using counts from the test driver."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import batch
import numpy as np
from control import TRAIN
from decline_census import contract, paired
from follow_control import sample
from follow_mass import work
from follow_options import rules
from follow_patch import REF
from follow_rates import choose
from follow_reference import slow
from follow_trial import MODES, ROOT, label
from follow_walk import Page
from geometry import Trace
from group_work import table
from lab import FLAGS, HOME, digest
from tail_counts import ALL

NEW = "tested sample_rows first_probe_long candidate_count candidate_bytes long_pieces probes provisions boundary".split()
SETS = {f.key: f for f in rules() if f.key in MODES}


def audit(q, split, arm):
    events = json.loads((ROOT.parent / f"f34/events-{split}.json").read_bytes())
    row = events["options"][arm]
    for key, n in row["stats"].items():
        assert q[key] == n - events["parent"]["stats"][key], (arm, key, n, q[key])
    for key in NEW:
        assert q[key] == row["meta"][key]
    assert (
        q["programs"] == events["source"]["programs"] and q["active"] == events["source"]["active"]
    )
    assert q["output"] == events["source"]["output"]
    prices = json.loads((ROOT.parent / f"f34/prices-{split}.json").read_bytes())
    for l in FLAGS:
        v = prices[l][arm]
        assert v["products"] == 1 - q["before"] / q["stock"]
        assert v["read"] == 1 - q["charged"] / q["output"]


def project(t, r, z):
    p = Page(t, r)
    control = p.control()
    order = np.cumsum((p.w > 16) | (np.arange(p.w.size) >= p.raw)) - 1
    indices = choose(z, len(p.w))
    result = {}
    for arm, f in SETS.items():
        meta, v = work(p, z, indices, f, control, order)
        # The scalar traversal ignores all samples from thin spans,
        # including any later duplicate of the first such proposal.
        ix = z.copy()
        ix[ix[:, 2] < f.cut, 7] = p.w.size
        slow(p, ix, 1, v)
        d = v.stats.copy()
        d.subtract(control.stats)
        for key in NEW:
            assert r[key] == 0
            d[key] = int(meta[key])
        assert d["fused"] == d["fused_long"] + d["fused_short"]
        assert d["stores_long"] == -128 * d["fused_long"]
        assert d["long_visits"] + d["short_visits"] == -d["fused"]
        assert d["candidate_count"] <= d["sample_rows"] <= d["tested"]
        result[arm] = d
    return result


def predict(corpus, l):
    path = HOME / f"f35-delta-{corpus}-{l}.jsonl"
    partitions = ("train", "held") if corpus == "wikidata" else (corpus,)
    totals = {s: {k: Counter() for k in MODES} for s in partitions}
    seen = 0
    with path.open("w") as out:
        for a, r in zip(*paired(corpus), strict=True):
            if not a["open"]:
                continue
            seen += 1
            assert (
                a["open"] == r["open"] == seen
                and r["direct_seal"]
                and not (r["late_dense"] or r["retry"])
            )
            active = r["emit"]
            assert r["prepare"] == active
            split = partitions[0] if seen <= TRAIN else partitions[-1]
            predicted = {arm: Counter() for arm in MODES}
            if active:
                t = Trace.read(a, corpus, l)
                z = sample(corpus, l, seen).astype(np.int64)
                predicted = project(t, r, z)
            prediction = {}
            for arm, d in predicted.items():
                total = totals[split][arm]
                total.update(d)
                total.update(
                    programs=1,
                    active=active,
                    before=r["poly_mul"] + 8 * (1 - active) * a["crc_steps"],
                    stock=8 * a["crc_steps"],
                    output=a["crc_bytes"],
                    charged=r["output_read"] + (1 - active) * a["crc_bytes"],
                )
                assert all(r[k] + v >= 0 for k, v in d.items())
                prediction[arm] = dict(d)
            out.write(json.dumps(prediction, sort_keys=True) + "\n")
    assert seen > 0
    for s, arms in totals.items():
        for arm, q in arms.items():
            if s in ("train", "held", "c07", "c06"):
                audit(q, s, arm)
            print(
                corpus,
                l,
                s,
                arm,
                q["sample_rows"],
                q["fused_long"],
                q["fused_short"],
                q["fused_bytes"],
                flush=True,
            )
    return dict(programs=seen, reference=contract()[corpus], total=totals, sha=digest(path))


def forecast(corpus):
    reports = [predict(corpus, l) for l in FLAGS]
    assert reports[0] == reports[1]
    (ROOT / f"expected-{corpus}.json").write_text(
        json.dumps(reports[0], indent=1, sort_keys=True) + "\n"
    )


@cache
def stored(corpus):
    proof = json.loads((ROOT / f"expected-{corpus}.json").read_bytes())
    paths = [HOME / f"f35-delta-{corpus}-{l}.jsonl" for l in FLAGS]
    assert {digest(path) for path in paths} == {proof["sha"]}
    data = [json.loads(s) for s in paths[0].read_text().splitlines()]
    assert len(data) == proof["programs"] and proof["reference"] == contract()[corpus]
    return data


def compare(arm, pair, l, names):
    root = HOME / label(arm, pair, l)
    old = HOME / batch.label(REF, pair, l)
    cases = root / "cases.tsv"
    log = root / "exact.txt"
    full = set(names) == set(ALL)
    if full:
        assert cases.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    reports = {}
    for name in names:
        corpus = "wikidata" if name == "wikidata-x4" else name
        changes = stored(corpus)
        actual = root / f"{name}.tsv"
        reference = old / actual.name
        assert digest(reference) == contract()[name]
        if full or log.is_file():
            assert digest(actual) in log.read_text()
        source = table(reference)
        target = table(actual)
        counter = Counter()
        checked = 0
        for i, (a, b) in enumerate(zip(source, target, strict=True)):
            expected = a.copy()
            assert a["i"] == b["i"] == i
            if a["open"]:
                assert a["open"] == checked + 1
                d = changes[checked % len(changes)][arm]
                expected.update(d)
                checked += 1
                counter.update(d)
                counter.update(
                    programs=1,
                    active=a["emit"],
                    read=a["output_read"],
                    actual_products=b["poly_mul"],
                    actions=b["actions"],
                )
            for k in b.keys() | expected.keys():
                assert b[k] == expected[k], (arm, l, pair, name, i, k, b[k], expected[k])
        assert checked == len(changes) * (1 if name == corpus else 4)
        reports[name] = dict(
            rows=len(source), ref=digest(reference), sha=digest(actual), extra=counter
        )
    if full:
        assert reports["wikidata-x4"]["extra"] == {
            k: 4 * v for k, v in reports["wikidata"]["extra"].items()
        }
    return dict(
        streams=reports, cases=digest(cases) if full else None, exact=digest(log) if full else None
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--verify", action="store_true")
    p.add_argument("--corpus", nargs="+", choices=ALL)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--pair", nargs="+", choices=("aot", "portable"), default=("aot", "portable"))
    a = p.parse_args()
    if a.verify:
        out = {}
        for arm in a.arm:
            checks = [compare(arm, pair, l, a.corpus or ALL) for pair in a.pair for l in a.layout]
            assert all(x == checks[0] for x in checks)
            out[arm] = checks[0]
        print(json.dumps(out, sort_keys=True, indent=1))
    else:
        for corpus in a.corpus or ALL[:-1]:
            assert corpus != "wikidata-x4"
            forecast(corpus)
