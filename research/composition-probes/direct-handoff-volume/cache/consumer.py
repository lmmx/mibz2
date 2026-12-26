#!/usr/bin/env python3
"""Reconstruct the whole single-worker direct call and its downstream consumers."""

from collections import Counter, defaultdict
from itertools import product
from pathlib import Path
import sys

import account
from account import EVENTS, dirty, misses, old
from collect import P, SIZES, assets, folder, local
import reconcile

OUTER = "budget::decode_direct_within"
PLAN = "OpenCellsOf<false>>::try_program_ranks"
PREFIX = "out_tail_tour::program::Program>::"
CAP, RECORD, EMIT = [PREFIX + k for k in ("capture", "record", "emit")]
CHASE = "out_tail_tour::Arena>::chase_pages"
EXTRA = (OUTER, PLAN, CAP, RECORD, CHASE, EMIT)
FIELDS = reconcile.FIELDS + EXTRA
PARTS = ("wire", "plan_other", "edit", "chase", "record_other", "emit", "remainder")
TRACK = ("all", "capture", "capture_ranks", "capture_regular", "record", *PARTS)
NAMES = dict(
    zip(
        FIELDS,
        (
            "handoff",
            "dispatch",
            "sparse",
            "plain",
            "aa",
            "direct",
            "ranks",
            "capture",
            "record",
            "chase",
            "emit",
        ),
        strict=True,
    )
)


def diff(x, *terms):
    """Signed difference without the zero clipping of Counter subtraction."""
    return {e: x[e] - sum(v[e] for v in terms) for e in EVENTS}


def put(kind, label, name, xs):
    """Use the original event order, including implicit zeroes."""
    print(kind, label, name, *(xs[e] for e in EVENTS))


def subregions(vs):
    """Any partition part must be a plausible count in its own right."""
    for k, v in vs.items():
        assert all(v[e] >= 0 for e in EVENTS), (k, v)
        assert v["Bc"] >= v["Bcm"] and v["Bi"] >= v["Bim"]
        for keys in [
            ("Ir", "I1mr", "ILmr", "ILdmr"),
            ("Dr", "D1mr", "DLmr", "DLdmr"),
            ("Dw", "D1mw", "DLmw", "DLdmw"),
        ]:
            levels = [v[e] for e in keys]
            assert levels == sorted(levels, reverse=True), (k, keys, levels)


def prior(dest, name):
    """Read one inner region at the prior collection boundary."""
    lines = (P / "results-S/cache.txt").read_text().splitlines()
    (v,) = [s.split()[3:] for s in lines if s.startswith(f"events {dest.name} {name} ")]
    assert len(v) == len(EVENTS)
    return reconcile.row(v)


def routes(item):
    """Get original accepted Program count and active mask count independently."""
    blocks = (P / "results-S/blocks.txt").read_text().splitlines()
    i = next(i for i, l in enumerate(blocks) if l.startswith(f"blocks {item} "))
    programs = int(dict(x.split("=") for x in blocks[i + 1].split()[1:])["program"])
    masks = (P / "results-S/mask-first.txt").read_text().splitlines()
    (active,) = [int(x.split()[-2]) for x in masks if x.startswith(f"{item} ")]
    return programs, active


def sample(root, cell, live):
    """Validate one outer call and construct its disjoint parts."""
    capacity, item, layout, arm = cell
    dest = folder(root, *cell, scope="consumer")
    if live:
        assets(root, item, layout, arm)
    n, _, _ = account.certificate(layout, item, arm)
    programs, enabled = routes(item)
    assert programs == n + 1
    arcs = defaultdict(Counter)
    full, total, calls, inc, residue = reconcile.certificate(
        dest, *cell, fields=FIELDS, boundary=OUTER, arcs=arcs
    )
    assert calls[OUTER] == 1 and calls[old.BOUNDARY] == n
    assert calls[CAP] == calls[EMIT] == calls[RECORD] == programs
    assert arcs[PLAN, CAP]["calls"] == arcs[PLAN, old.BOUNDARY]["calls"] == n
    assert arcs[CAP, RECORD]["calls"] == arcs[RECORD, CHASE]["calls"] == programs
    assert calls[old.WIRE] == calls[old.OLD] + calls[old.PLAIN] == programs
    assert calls[old.SPARSE] == calls[old.PLAIN] == (n if arm == "s" else 0)
    assert arcs[old.BOUNDARY, old.WIRE]["calls"] == n
    print("calls", dest.name, *(calls[k] for k in FIELDS))

    exchange = diff(total, full)
    put("attribution", dest.name, "line_minus_global", exchange)
    reconcile.attribution(
        dest, exchange, residue, old.PLAIN if arm == "s" else old.OLD, enabled if arm == "s" else 0
    )
    prev = prior(dest, "all")
    wire = inc[old.BOUNDARY]
    for name, edge in [
        ("all", wire),
        ("writer", arcs[old.BOUNDARY, old.WIRE]),
        ("recovery", inc[old.SPARSE]),
    ]:
        drift = diff(edge, prior(dest, name))
        put("drift", dest.name, name, drift)
        assert all(drift[e] == 0 for e in ("Ir", "Dr", "Dw", "Bc", "Bi"))
    ranks = arcs[PLAN, CAP]
    cap = inc[CAP]
    record = inc[RECORD]
    chase = arcs[RECORD, CHASE]
    assert all(record[e] == arcs[CAP, RECORD][e] for e in EVENTS)
    ingested = dict(
        all=full,
        capture=cap,
        capture_ranks=ranks,
        capture_regular=diff(cap, ranks),
        record=record,
        wire=wire,
        plan_other=diff(inc[PLAN], ranks, wire),
        edit=diff(cap, record),
        chase=chase,
        record_other=diff(record, chase),
        emit=inc[EMIT],
    )
    ingested["remainder"] = diff(full, *[ingested[k] for k in PARTS[:-1]])
    assert not any(diff(full, *[ingested[k] for k in PARTS]).values())
    subregions(ingested)
    for name in TRACK:
        put("events", dest.name, name, ingested[name])
    return prev, ingested


def price(label, scope, *terms):
    """Transfer the nominal S price unchanged to signed count contrasts."""
    assert "charge probes-ms 0.381266 net-ms 1.340218" in (P / "results-S/blocks.txt").read_text()
    assert "MHz 4881.0 " in (P / "prices.txt").read_text()
    m, d = sum(map(misses, terms)), sum(map(dirty, terms))
    for label2, count in [("net", m), ("with_dirty", m + d)]:
        threshold = "none" if count <= 0 else f"{1.340218 * 4881 * 1e3 * 10 / 4 / count:.3f}"
        print("price", label, scope, label2, count, threshold)


def contrast(root, group, live, verdict):
    """Apply the frozen pair conditions. Report every variation of the inner edge."""

    def check(name, ok):
        verdict[name, "met" if ok else "miss"] += 1
        if not ok:
            print("miss", label, name)

    capacity, item, layout = group
    label = f"{capacity} {item} {layout}"
    (pre, base), (post, trial) = [sample(root, (*group, a), live) for a in local.ARMS]
    delta = {k: diff(trial[k], base[k]) for k in TRACK}
    for key, change in delta.items():
        put("delta", label, key, change)
    prior_w = misses(post) - misses(pre)
    w, c, e, effect, edit, record = [
        misses(delta[k]) for k in ("wire", "capture", "emit", "all", "edit", "record")
    ]
    assert edit + record == c
    fraction = effect / misses(base["all"])
    left = effect - w - c - e
    instructions = delta["all"]["Ir"] / base["all"]["Ir"]
    invested = -delta["wire"]["Ir"]
    assert invested > 0
    kept = -delta["all"]["Ir"] / invested
    print(
        "scope",
        label,
        prior_w,
        w,
        c,
        edit,
        record,
        e,
        left,
        effect,
        f"{fraction:.8f}",
        f"{instructions:.8f}",
        f"{kept:.6f}",
    )
    if not abs(prior_w - w) <= max(2000, 0.05 * abs(prior_w)):
        print("unresolved", label, "unstable inner edge")
        verdict["comparability", "miss"] += 1
        return
    if item == "wikidata":
        price(label, "wire+capture", delta["wire"], delta["capture"])
        price(label, "all", delta["all"])
    if capacity == 256:
        check("positive", w > 0)
        if w > 0:
            ratio = (w + c) / w
            category = "offset" if ratio <= 0.5 else "reinforced" if ratio >= 1.5 else "neither"
            print("offset", label, f"{ratio:.6f}", category)
            check("capture_fraction", 0.65 <= ratio <= 0.98)
            check("emit", w + c + e > 0 and abs(e) < 0.10 * w)
            check("remainder", abs(left) < 0.35 * w)
        else:
            print("offset", label, "unresolved")
        check("edit", edit < 0 and -edit >= 2 * abs(record))
        check("data", abs(fraction) < 0.01)
        check("instructions", instructions <= -0.002)
        check("kept", kept >= 0.95)
    else:
        check("large_capture", abs(c) < 5000)
        check("large_emit", abs(e) < 5000)
        check("large_call", abs(fraction) < 0.002)


def report(root, live):
    """Print the complete accounting in original job and event order."""
    verdict = Counter()
    print("calls job", *(NAMES[k] for k in FIELDS))
    print("events job part", *EVENTS)
    print("delta KiB file layout part", *EVENTS)
    print(
        "scope KiB file layout prior_W W C edit record E left full full_ratio_minus_one Ir_ratio_minus_one retained"
    )
    print("price KiB file layout region price count break_even_nominal")
    for group in product(SIZES, local.COUNTED, local.LAYOUTS):
        contrast(root, group, live, verdict)
    for (name, status), count in sorted(verdict.items()):
        print("decision", name, status, count)
    print("decided", sum(verdict.values()), "expected", 44)


if __name__ == "__main__":
    assert __debug__ and sys.argv[2:] in ([], ["--replay"])
    report(Path(sys.argv[1]).resolve(), "--replay" not in sys.argv)
