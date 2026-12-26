"""F35. Account for success paths in the sealer, capture and proposal setup."""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter
from functools import cache

from admission import total
from batch_screen import F13
from direct_checks import estimates
from direct_producer import inspect
from follow_outer import match
from follow_patch import REF
from follow_routes import code
from follow_trial import MODES, ROOT
from lab import FLAGS
from routes import cfg
from spill_capture import capture_body, one, summary, ways


@cache
def get(file):
    return json.loads((ROOT.parent / file).read_bytes())


def prep(arm, l):
    f = code(arm, l, "prepare")
    ops, flow = cfg(f)
    ret = one(f, "ret")
    success = one(f, "mov (?:al|eax),0x1")
    site = one(f, r"cmp BYTE PTR \[.+\],0xff")
    fclass = one(f, r"cmp [a-z0-9]+,0xff")
    (wide,) = [pc for pc, x in f if x.startswith("mov WORD PTR") and x.endswith(",0xffff")]
    small = one(f, r"cmp [a-z0-9]+,0x3fef")
    (lookup,) = [pc for pc, x in f if re.fullmatch("shr [a-z0-9]+,cl", x)]
    take = one(f, r"cmp [a-z0-9]+,0xfffd")
    fit = next(pc for pc, op in reversed(f) if pc < take and op.startswith("jae "))
    first = next(i for i, (pc, _) in enumerate(f) if pc == fclass)
    width = f[first + 1][0]
    assert ops[width].startswith(("je ", "jne "))
    large = flow[width][int(ops[width].startswith("jne "))]
    lines = one(f, r"mov [a-z0-9]+,DWORD PTR \[.+\+0x8\]")
    paths = {}

    def save(key, route):
        assert key not in paths, (key, len(route), paths[key]["ops"])
        paths[key] = summary(ops, route)

    for end, path in ways(f, f[0][0], (site,), ("finish_grow", "call QWORD PTR [rip")):
        if not any(ops[pc].startswith("call QWORD PTR [rip") for pc in path):
            continue
        grow = [i for i, pc in enumerate(path) if "finish_grow" in ops[pc]]
        kinds = []
        for i in grow:
            args = [ops[u] for u in path[i - 10 : i]]
            if "mov r9d,0x84" in args:
                kinds.append("head")
            else:
                assert "mov r9d,0x1" in args
                kinds.append("tape")
        save("entry_" + ("_".join(sorted(kinds)) or "reuse"), path)
    for end, path in ways(f, site, (site, ret), ("sq_moment::compute", "memcpy")):
        if end == ret:
            if success not in path:
                continue
            path = path + (end,)
        if small not in path:
            key = "hole"
        elif wide in path:
            key = "new" if any("sq_moment::compute" in ops[pc] for pc in path) else "retained"
        elif lines not in path:
            key = "other"
            if not any("+0xb8]" in ops[pc] for pc in path):
                key = "full"
        elif lookup not in path:
            if any(re.match("dec [a-z0-9]+", ops[pc]) for pc in path):
                # A recorded in-range row on a restored permutation
                # cannot hit either failed lookup bound.
                continue
            key = "none"
        else:
            # Checked IDs and extents are known to be in range.
            if (
                fclass not in path
                or fit not in path
                or not any(
                    ops[pc].endswith(",0xffff") and ops[pc].startswith("cmp ") for pc in path
                )
            ):
                continue
            copied = any("memcpy" in ops[pc] for pc in path)
            if copied != (take in path):
                continue
            key = "long" if path[path.index(width) + 1] == large else "short"
            key += "_fit" if copied else "_miss"
        save(key + ("_end" if end == ret else ""), path)
    assert len(paths) == 24, sorted(paths)
    return dict(site=f"{site:x}", paths=paths, body=[f"{pc:x} {op}" for pc, op in f])


def prepare_cost(before, after, m, freq):
    # See the active fixture for the last record in each Program.
    # For a medium record whose position isn't known here, bound
    # the end effect by the most expensive such difference.
    old = before["paths"]
    new = after["paths"]
    entry = {k: new[k]["ops"] - old[k]["ops"] for k in old if k.startswith("entry_")}
    charges = {"entry": freq["entry"] * max(0, *entry.values())}
    diff = {}
    for kind in ("new", "retained", "hole"):
        for suffix in ("", "_end"):
            k = kind + suffix
            diff[k] = new[k]["ops"] - old[k]["ops"]
            charges[k] = freq.get(k, 0) * max(0, diff[k])
    q = Counter(
        long_fit=m["long_pieces"],
        short_fit=m["short_pieces"],
        long_miss=m["first_probe_long"] - m["long_pieces"],
        short_miss=m["sample_rows"] - m["first_probe_long"] - m["short_pieces"],
        none=m["tested"] - m["sample_rows"],
        other=m["lower"] - m["tested"],
    )
    assert min(q.values()) >= 0
    assert sum(q.values()) == freq["small"] + freq.get("small_end", 0)
    end_extra = 0
    for kind, n in q.items():
        options = (kind, "full") if kind == "other" else (kind,)
        for suffix in ("", "_end"):
            k = kind + suffix
            diff[k] = max(new[x + suffix]["ops"] for x in options) - old["small" + suffix]["ops"]
        charges[kind] = n * max(0, diff[kind])
        end_extra = max(end_extra, diff[kind + "_end"] - max(0, diff[kind]))
    charges["medium_ends"] = end_extra * freq.get("small_end", 0)
    assert m["holes"] == freq.get("hole", 0) + freq.get("hole_end", 0)
    return dict(total=sum(charges.values()), charges=charges, entry=entry, ops=diff, small=q)


def seal_cost(before, after, split):
    t = total(estimates(split), "u16_try")
    (old,) = [r for r in F13 if r["split"] == split]
    n = old["counts"]["joined_words"]
    times = dict(
        literal=t["sq_literal_bands"],
        short=t["sq_short_bands"] - t["scan_short"],
        swar=t["scan_short"],
        long=t["sq_long_bands"] - n,
        selected=n,
    )
    delta = {k: after[k]["ops"] - before[k]["ops"] for k in times}
    charges = {k: max(0, delta[k]) * v for k, v in times.items()}
    return dict(total=sum(charges.values()), ops=delta, uses=times, charges=charges)


def capture_cost(before, after, reference, split, source):
    weights = Counter(reference[split]["mix"]["before"])
    weights["finish/fallback"] = source["programs"] - source["active"]
    weights["finish/warm"] = source["active"]
    assert before == reference[REF]["paths"]
    delta = {k: after[k]["ops"] - before[k]["ops"] for k in before}
    delta["finish/warm"] = max(delta["finish/warm"], delta["finish/cold"])
    charges = {k: max(0, delta[k]) * n for k, n in weights.items()}
    return dict(total=sum(charges.values()), uses=weights, ops=delta, charges=charges)


def inspect_all(arm, l):
    base = get("f26/control.json")[l][REF]
    control = get("f29/heads1024-capture.json")[l]
    trial = prep(arm, l)
    cover = capture_body(arm, l, code(arm, l, "capture"))
    parent = capture_body(REF, l, code(REF, l, "capture"))
    seals = inspect(match(arm, l), "FI")
    ref = inspect(match(REF, l), "FI")
    assert ref["paths"] == base["other"]["insertion"] or all(
        v["ops"] == base["other"]["insertion"][k]["ops"] for k, v in ref["paths"].items()
    )
    bills = {}
    for s in ("train", "held"):
        data = get(f"f34/events-{s}.json")
        source = data["source"]
        original = get(f"f34/prices-{s}.json")[l][arm]
        counts = data["options"][arm]["meta"]
        booking = original["setup"]
        seal = seal_cost(ref["paths"], seals["paths"], s)
        cap = capture_cost(parent["paths"], cover["paths"], control, s, source)
        prep_cost = prepare_cost(base["setup"], trial, counts, get("f26/prepare.json")[s])
        fees = Counter(
            prepare=max(0, prep_cost["total"] - sum(booking.values()) + booking["stamp"]),
            stamp=max(0, seal["total"] - booking["stamp"]),
            capture=cap["total"],
        )
        bills[s] = dict(
            seal=seal, prepare=prep_cost, capture=cap, fees=fees, shortfall=sum(fees.values())
        )
    return dict(current=trial, capture=cover, sealer=seals, splits=bills)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    for l in args.layout:
        for arm in args.arm:
            bill = inspect_all(arm, l)
            print(l, arm, *(bill["splits"][s]["fees"] for s in ("train", "held")), flush=True)
            (ROOT / f"prep-{arm}-{l}.json").write_text(
                json.dumps(bill, sort_keys=True, separators=(",", ":")) + "\n"
            )
