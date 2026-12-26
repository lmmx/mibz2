"""F32. Predict each changed column from original command lists, before reading trial TSVs."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import batch
from control import TRAIN
from decline_census import contract, paired
from geometry import Trace
from group_work import table
from lab import FLAGS, HOME, digest
from reuse_trial import MODES, REF, ROOT, label
from tail_counts import ALL
from value_counts import changes


def delta(t, a, active, full):
    diff = Counter()
    prev = None
    for cmd in a:
        n = len(cmd.spelling)
        diff.update(reuse_rows=1, reuse_hits=len(cmd.steps))
        share = False
        if prev is not None and cmd.old == prev.old:
            if len(cmd.steps) == len(prev.steps) == 1:
                ((j, b),) = cmd.steps
                ((p, q),) = prev.steps
                if p == j and (b == q or not cmd.word[j]):
                    share = True
                    diff["reuse_ignored"] += b != q
            elif full and cmd.steps == prev.steps:
                share = True
        if share:
            assert cmd.spelling == prev.spelling
            diff.update(
                reuse_saved=1,
                reuse_single=len(cmd.steps) == 1,
                reuse_multiple=len(cmd.steps) > 1,
                reuse_payload=n,
                reuse_short=n <= 16,
                reuse_empty=n == 0,
                reuse_extra=len(cmd.steps) - 1,
            )
            if n > 16:
                diff["reuse_cut_tape"] += n
            if n > 128:
                diff.update(reuse_large_bytes=n, reuse_wide=1)
            if active:
                diff["unused_heads"] -= int(n <= 16)
                diff["made_heads"] -= int(n > 16)
                if n > 128:
                    v = (n + 15) // 16
                    diff.update(
                        seed_words=-1,
                        seed_bytes=-n,
                        weighted_partial=-int(n % 16 != 0),
                        weighted_vectors=-v,
                        poly_mul=-(2 * v + 1),
                        final_bytes=-n,
                        final_words=-1,
                    )
        else:
            diff.update(reuse_new=1, reuse_tape=n if n > 16 else 0)
        prev = cmd
    assert diff["reuse_new"] + diff["reuse_saved"] == diff["reuse_rows"] == t.row["edit_words"]
    assert diff["reuse_cut_tape"] + diff["reuse_tape"] == t.row["edit_tape_bytes"]
    assert diff["reuse_ignored"] <= diff["reuse_single"]
    assert not diff["reuse_multiple"] or full
    assert diff["unused_heads"] + diff["made_heads"] == -active * diff["reuse_saved"]
    return diff


def audit(q, split, arm):
    ledger = json.loads((ROOT.parent / f"f31/{split}.json").read_bytes())
    for rates in ledger.values():
        control = rates[arm]
        d = Counter(control["counts"])
        assert d["rows"] == q["reuse_rows"] and d["hits"] == q["reuse_hits"]
        assert d["pairs"] == q["reuse_saved"]
        assert d["heads"] == -q["unused_heads"] - q["made_heads"]
        assert d["holes"] == -q["unused_heads"]
        assert d["edit_bytes"] == q["reuse_payload"]
        assert d["tape"] == q["reuse_cut_tape"]
        assert d["seed_bytes"] == -q["seed_bytes"]
        assert d["seed_vectors"] == -q["weighted_vectors"]
        assert d["products"] == -q["poly_mul"]
        assert d["active"] == q["active"] and d["programs"] == q["programs"]
        assert d["output"] == q["output"] and d["stock"] == q["stock"]
        assert control["products"] == 1 - (q["before"] + q["poly_mul"]) / q["stock"]
        assert control["read"] == 1 - q["charged"] / q["output"]


def predict(corpus, l):
    path = HOME / f"f32-delta-{corpus}-{l}.jsonl"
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
            t = Trace.read(a, corpus, l)
            split = partitions[0] if seen <= TRAIN else partitions[-1]
            commands = changes(t, r, split, l)[-1]
            one = delta(t, commands, active, False)
            multi = delta(t, commands, active, True)
            assert multi["reuse_saved"] >= one["reuse_saved"]
            assert multi["poly_mul"] <= one["poly_mul"] <= 0
            prediction = {}
            for arm in MODES:
                d = multi if arm == "OneElseFull" else one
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
            if arm != "PriorZero":
                print(
                    corpus,
                    l,
                    s,
                    arm,
                    q["reuse_rows"],
                    q["reuse_saved"],
                    q["reuse_cut_tape"],
                    -q["poly_mul"],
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
    paths = [HOME / f"f32-delta-{corpus}-{l}.jsonl" for l in FLAGS]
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
