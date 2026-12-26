"""F29. Project the two choices from control, then compare every candidate counter."""

from __future__ import annotations

import argparse
import json
from collections import Counter
from functools import cache

import batch
import numpy as np
from control import TRAIN
from decline_census import SLOTS, contract, paired
from geometry import Trace
from group_work import table
from lab import FLAGS, HOME, digest
from ordered_groups import plain
from spill_census import positions
from spill_replay import checksum, layout
from spill_trial import MODES, REF, ROOT, label
from tail_counts import ALL

COPY = """initial64 full64 tile_calls empty_tiles weighted_vectors weighted_partial
seed_words seed_bytes joined_words joined_bytes output_read poly_mul actions omitted jump64""".split()
PAGE = (
    """groups pages views clamp group_short head_read continuation64 exact_short
exact_long exact_calls group_actions high promoted""".split()
    + [f"exit{i}" for i in range(8)]
)


def distribution(t, z, hidden, fast):
    width = t.widths
    physical = z.tail & ~hidden
    q = Counter(entry=1)
    q["hole"] = np.count_nonzero(z.short & physical)
    q["retained"] = np.count_nonzero(z.raw & (width > 128))
    q["new"] = np.count_nonzero(z.edited & (width > 128))
    q["small"] = np.count_nonzero((width > 16) & (width <= 128))
    assert sum(q.values()) == 1 + physical.sum()
    if not physical.any():
        return dict(entry_empty=1)
    i = np.flatnonzero(physical)[-1]
    w = width[i]
    last = "hole" if w <= 16 else "small" if w <= 128 else "retained" if i < t.original else "new"
    q[last] -= 1
    q[last + "_end"] += 1
    assert min(q.values()) >= 0 and q["hole"] + q["hole_end"] == fast["short_heads"]
    return plain(q)


def forecast(t, r, z, crc, arm, move, stats):
    short = z.edited & z.short
    w = t.widths
    omit = arm == "OmitPair"
    hidden = (w <= 1) & z.edited & omit
    rawspill = z.raw & z.overflow
    assert w.max() <= 16384 and z.size <= z.stop and r["direct_seal"]
    admit = bool(omit or z.size - SLOTS <= 1024 or r["emit"])
    if not admit:
        # For classes larger than the new cap leave every old cost
        # alone. This includes partial edit scans up to the failure.
        assert arm == "Heads1024" and z.overflow.any() and not r["emit"]
        return dict(active=0, raw=plain(r), setup={}, paths={}, batch={})
    fast = stats["fast"]
    assert fast["promoted_all"] == z.count[move].sum()
    count = Counter(r)
    for src, keys in [(crc, COPY), (fast, PAGE)]:
        for k in keys:
            count[k] = src[k]
    count["emit"] = count["prepare"] = count["ready"] = count["certified"] = 1
    count["unused_heads"] = 0
    count["made_heads"] = np.count_nonzero(~z.short)
    count["short_heads"] = np.count_nonzero(z.tail & z.short & ~hidden)
    count["final_words"] = crc["seed_words"]
    count["final_bytes"] = crc["seed_bytes"]
    count["retained_seed"] = crc["joined_words"]
    count["short_visits"] = fast["short_codes"]
    count["long_visits"] = fast["long_codes"]
    count["promoted_zero"] = fast["forwarded_zero"]
    count["edited"] = 0 if omit else z.edited.sum()
    count["edit_overflow"] = 0 if omit else (z.edited & z.overflow).sum()
    count["returned"] = 0 if omit else (short & ~z.overflow).sum()
    count["returned_zero"] = 0 if omit else (w == 0).sum()
    count["short_writes"] = r["direct_short"] + count["returned"] - count["returned_zero"]
    count["alias_zero"] = (hidden & (w == 0)).sum()
    count["alias_byte"] = (hidden & (w == 1)).sum()
    # The padded end of a LONG may overrun the remaining exact suffix.
    # The page guard proves that every such visit is exact. The short
    # overstore always has 16 bytes of slack unless it too is exact.
    v = t.lengths
    left = t.ends[-1] - t.ends + v
    large = v > 16
    rounded = np.maximum(128, (v[large] + 63) & ~63)
    clipped = left[large] < rounded
    count["terminal_long"] = clipped.sum()
    count["terminal_short"] = ((~large) & (left < 16)).sum()
    count["stores_long"] = np.where(clipped, v[large], rounded).sum() + 128 * count["promoted"]
    assert (
        count["terminal_long"] <= count["exact_long"]
        and count["terminal_short"] <= count["exact_short"]
    )
    assert count["short_visits"] == count["group_short"] + count["promoted"] + count["exact_short"]
    assert count["long_visits"] == count["head_read"] - count["promoted"] + count["exact_long"]
    assert count["short_heads"] == (short & ~hidden).sum() + rawspill.sum()
    if arm == REF:
        assert not z.overflow.any()
        count["unused_heads"] = count.pop("short_heads")
        for k in count.keys() | r.keys():
            assert count[k] == r[k], (t.row["i"], k, count[k], r[k])
        return
    return dict(
        active=1,
        raw=plain(count),
        setup=distribution(t, z, hidden, count),
        paths=stats["paths"],
        batch=stats["batch"],
    )


def predict(t, r):
    z = positions(t)
    crc = plain(checksum(t, z))
    assert bool(r["emit"]) == bool(not z.overflow.any())
    moves = {
        "Heads1024": z.overflow,
        "OmitPair": (z.overflow & z.raw) | (z.edited & z.short & (t.widths > 1)),
    }
    both = {}
    for arm, move in moves.items():
        bill = layout(t, z, move)
        if arm == "Heads1024" and r["emit"]:
            forecast(t, r, z, crc, REF, move, bill)
        both[arm] = forecast(t, r, z, crc, arm, move, bill)
    return both


def reference(corpus, l):
    path = HOME / f"f29-predicted-{corpus}-{l}.jsonl"
    sets = ("train", "held") if corpus == "wikidata" else (corpus,)

    def slot():
        return {k: Counter() for k in ("raw", "setup", "paths", "batch", "volume")}

    totals = {s: {arm: slot() for arm in MODES} for s in sets}
    n = 0
    with path.open("w") as f:
        for a, r in zip(*paired(corpus), strict=True):
            if not r["open"]:
                continue
            split = sets[int(corpus == "wikidata" and r["open"] > TRAIN)]
            t = Trace.read(a, corpus, l)
            predicted = predict(t, r)
            n += 1
            f.write(json.dumps({k: v["raw"] for k, v in predicted.items()}, sort_keys=True) + "\n")
            for arm, entry in predicted.items():
                active = entry.pop("active")
                b = totals[split][arm]
                row = entry["raw"]
                assert row["emit"] == active
                for k, v in entry.items():
                    b[k].update(v)
                b["volume"].update(
                    programs=1,
                    active=active,
                    old=r["emit"],
                    bytes=a["crc_bytes"],
                    old_products=8 * a["crc_steps"],
                    read=row.get("output_read", 0) + (1 - active) * a["crc_bytes"],
                    products=row["poly_mul"] + 8 * (1 - active) * a["crc_steps"],
                )
    for s in sets:
        for arm, z in totals[s].items():
            v = z["volume"]
            z["read"] = 1 - v["read"] / v["bytes"]
            z["products"] = 1 - v["products"] / v["old_products"]
            if corpus == "wikidata":
                d = ROOT / "held.json" if s == "held" else ROOT.parent / "f28/prices.json"
                for layout_name, cells in json.loads(d.read_bytes()).items():
                    q = cells[arm]
                    assert (
                        v["active"] == q["count"]
                        and z["products"] == q["products"]
                        and z["read"] == q["reads"]
                    )
                    assert z["raw"]["promoted"] == q["raw"]["fast_heads"]
                    assert z["raw"]["short_heads"] == q["prepared_short"]
            print(
                l,
                s,
                arm,
                v["programs"],
                v["active"],
                z["raw"]["promoted"],
                round(z["read"], 6),
                round(z["products"], 6),
                flush=True,
            )
    return dict(total=totals, sha=digest(path), programs=n, reference=contract()[corpus])


def project(corpus):
    proof = [reference(corpus, l) for l in FLAGS]
    assert len(proof) == 2 and proof[0] == proof[1]
    (ROOT / f"expected-{corpus}.json").write_text(
        json.dumps(proof[0], sort_keys=True, indent=1) + "\n"
    )


@cache
def stored(corpus):
    paths = [HOME / f"f29-predicted-{corpus}-{l}.jsonl" for l in FLAGS]
    proof = json.loads((ROOT / f"expected-{corpus}.json").read_bytes())
    assert {digest(f) for f in paths} == {proof["sha"]}
    out = [json.loads(s) for s in paths[0].read_text().splitlines()]
    assert len(out) == proof["programs"]
    assert proof["reference"] == contract()[corpus]
    return out


def compare(arm, pair, l):
    root = HOME / label(arm, pair, l)
    other = HOME / batch.label(REF, pair, l)
    cases = root / "cases.tsv"
    receipt = root / "exact.txt"
    assert cases.read_bytes() == (ROOT.parent / "f4/cases.tsv").read_bytes()
    streams = {}
    for name in ALL:
        corpus = "wikidata" if name == "wikidata-x4" else name
        base = stored(corpus)
        actual = root / f"{name}.tsv"
        before = other / actual.name
        assert digest(before) == contract()[name]
        source = table(before)
        target = table(actual)
        assert digest(actual) in receipt.read_text()
        extra = Counter()
        checked = 0
        for i, (a, b) in enumerate(zip(source, target, strict=True)):
            assert a["i"] == b["i"] == i
            expected = a
            if a["open"]:
                ref = base[checked % len(base)]
                expected = Counter(ref[arm])
                assert checked + 1 == a["open"]
                if name != corpus:
                    # Retain actual x4 bit positions, output starts, IDs
                    # and initial reservation charges for the full job.
                    for key in (
                        "i",
                        "bit",
                        "end_bit",
                        "start",
                        "open",
                        "packed_zero",
                        "spare_zero",
                    ):
                        expected[key] = a[key]
                checked += 1
                extra.update(programs=1)
                for key in (
                    "emit",
                    "alias_zero",
                    "alias_byte",
                    "short_heads",
                    "promoted",
                    "promoted_zero",
                    "output_read",
                    "poly_mul",
                    "stores_long",
                    "exact_long",
                    "exact_short",
                    "edit_overflow",
                    "seal_overflow",
                    "made_heads",
                    "actions",
                    "omitted",
                ):
                    extra[key] += expected[key]
            for k in b.keys() | expected.keys():
                assert b[k] == expected[k], (arm, pair, l, name, i, k, b[k], expected[k])
        assert checked == len(base) * (4 if name != corpus else 1)
        streams[name] = dict(rows=len(source), ref=digest(before), sha=digest(actual), extra=extra)
    assert streams["wikidata-x4"]["extra"] == {
        k: 4 * v for k, v in streams["wikidata"]["extra"].items()
    }
    return dict(streams=streams, cases=digest(cases), exact=digest(receipt))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--pair", nargs="+", choices=("aot", "portable"), default=("aot", "portable"))
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--corpus", nargs="+", choices=ALL[:-1], default=ALL[:-1])
    p.add_argument("--verify", action="store_true")
    a = p.parse_args()
    if a.verify:
        out = {}
        for arm in a.arm:
            proofs = [compare(arm, pair, l) for pair in a.pair for l in a.layout]
            assert all(r == proofs[0] for r in proofs)
            out[arm] = proofs[0]
        print(json.dumps(out, sort_keys=True, indent=2))
    else:
        for corpus in a.corpus:
            project(corpus)
