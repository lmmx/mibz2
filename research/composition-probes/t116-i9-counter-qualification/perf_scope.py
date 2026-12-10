"""perf script Python callback for one T116 tie_driver, single-event recording."""

import json
import os
import re
from collections import Counter

# binutils and perf demanglers differ in whether an inherent impl has angle brackets.
ROOT = re.compile(
    r"(?:<mibz2::open::lanes::Walk>|mibz2::open::lanes::Walk)::run::<([1-9][0-9]*)>"
)
HELPER = re.compile(
    r"(?:<mibz2::open::lanes::Walk>|mibz2::open::lanes::Walk)::(?:spill_word|flush_full_chunk|start)"
)
RUST_HASH = re.compile(r"::h[0-9a-f]{16}$")


def symbol_name(dso, symbol):
    if os.path.basename(dso or "") != "tie_driver":
        return ""
    return RUST_HASH.sub("", symbol or "")


def classify(event):
    sample = event["sample"]
    leaf = symbol_name(event.get("dso"), event.get("symbol"))
    frames = event.get("callchain", [])
    flat = bool(ROOT.fullmatch(leaf) or HELPER.fullmatch(leaf))
    walk = ROOT.fullmatch(leaf)
    if walk:
        return "walk", flat
    # A partial unwind suffices to witness membership. For an exclusion, require
    # a chain from the actual sampled IP back through the benchmark driver.
    if not frames or frames[0].get("ip") != sample["ip"]:
        return "unresolved", flat
    unknown = False
    for frame in frames:
        raw = frame.get("sym", {}).get("name")
        name = symbol_name(frame.get("dso"), raw)
        unknown |= not raw or raw == "[unknown]"
        if ROOT.fullmatch(name):
            return "walk", flat
        if name in {"tie_driver::main", "main", "_start"}:
            return ("unresolved" if unknown else "outside"), flat
    return "unresolved", flat


samples = Counter()
weights = Counter()
event_names = set()
periods = set()
pids = set()


def process_event(event):
    sample = event["sample"]
    period = sample["period"]
    if period <= 0:
        raise ValueError("sampling period missing")
    event_names.add(event["ev_name"])
    periods.add(period)
    pids.add(sample["pid"])
    scope, flat = classify(event)
    for key in ("all", scope):
        samples[key] += 1
        weights[key] += period
    if flat:
        samples["flat"] += 1
        weights["flat"] += period


def trace_end():
    if len(event_names) != 1 or len(periods) != 1 or len(pids) != 1:
        raise ValueError("need one task, event and constant period per recording")
    upper = weights["walk"] + weights["unresolved"]
    print(
        json.dumps(
            {
                "event": next(iter(event_names)),
                "pid": next(iter(pids)),
                "period": next(iter(periods)),
                "samples": dict(samples),
                "period_sums": dict(weights),
                "walk_period_sum_interval": [weights["walk"], upper],
                "enough_walk_samples": samples["walk"] >= 100_000,
            },
            sort_keys=True,
        )
    )
