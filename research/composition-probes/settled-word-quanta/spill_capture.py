"""F29. Compare capture paths for ordinary acceptance and the edit return."""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter

from decline_census import SLOTS
from lab import FLAGS, HOME
from page_routes import parse
from routes import cfg, summarize
from spill_trial import MODES, REF, ROOT


def body(arm, l, which):
    return parse((HOME / f"f29-{arm}-{l}-{which}.asm").read_text().splitlines())


def ways(f, start, stops, allowed=()):
    # Only pass named direct calls. Reaching a stop a second time
    # terminates the path before that instruction, so adjacent paths
    # partition the instruction stream without overlap.
    ops, flow = cfg(f)
    q = [(start, ())]
    while q:
        pc, path = q.pop()
        if pc in stops and path:
            yield pc, path
            continue
        if pc in path:
            continue
        op = ops[pc]
        if op.startswith("call") and not any(s in op for s in allowed):
            continue
        for dest in flow[pc]:
            if dest in ops:
                q.append((dest, path + (pc,)))


def one(f, op):
    (pc,) = [pc for pc, x in f if re.fullmatch(op, x)]
    return pc


def summary(ops, path):
    q = summarize(ops, path)
    return dict(
        ops=q["ops"],
        calls=q["calls"],
        stack=q["stack"],
        branches=q["branches"],
        pcs=[f"{i:x}" for i in path],
    )


def capture(arm, l):
    return capture_body(arm, l, body(arm, l, "capture"))


def capture_body(arm, l, f):
    ops = dict(f)
    record = one(f, r"call .*Program>::record>")
    ret = one(f, "ret")
    tag = None if arm == "OmitPair" else one(f, r"cmp [a-z0-9]+,0xff")
    entries = {}

    def save(k, p):
        assert k not in entries, (arm, l, k, entries[k]["pcs"], [f"{i:x}" for i in p])
        entries[k] = summary(ops, p)

    for end, path in ways(f, f[0][0], (tag, record), ("interval_rle::edited_length",)):
        actions = [ops[x] for x in path]
        assert sum("edited_length" in s for s in actions) == 1
        # The reference checks exhausted only on None. The later
        # repeated test of the returned discriminant must agree.
        if any(re.fullmatch(r"cmp BYTE PTR \[.*\+0x263\],0x0", x) for x in actions):
            continue
        if end == tag:
            k = "start"
        elif tag is None:
            k = "direct"
        elif any(
            re.fullmatch(r"shl [a-z0-9]+,cl", s)
            for s in actions[1 + next(i for i, o in enumerate(actions) if "edited_length" in o) :]
        ):
            k = "empty"
        else:
            k = "disabled"
        save(k, path)
    if tag is not None:
        for end, path in ways(f, tag, (tag, record)):
            actions = [ops[x] for x in path]
            if any(x.endswith(",0x100") for x in actions):
                k = "zero"
            elif any(x.endswith(",0x1fc") for x in actions):
                if any(x.startswith("vmov") for x in actions):
                    k = "placed"
                else:
                    k = "overflow"
            elif any(x.endswith(",0x10") and x.startswith("cmp") for x in actions):
                # Cannot be a non-LONG larger than INLINE.
                continue
            else:
                k = "long"
            if any(re.fullmatch(r"mov BYTE PTR \[.*\+0x262\],0x0", x) for x in actions):
                assert k == "overflow" and end == record
                kind = "refuse"
            else:
                kind = "again" if end == tag else "last"
            save(k + "/" + kind, path)
    for end, path in ways(
        f, record, (ret,), ("Program>::record", "settled::prepare", "detect_and_initialize")
    ):
        p = path + (end,)
        actions = [ops[x] for x in p]
        if not any(x == "mov eax,0x1" for x in actions):
            continue
        calls = [x for x in actions if x.startswith("call ")]
        ready = any("settled::prepare" in s for s in calls)
        init = any("detect_and_initialize" in s for s in calls)
        ctr = sum(x.startswith("cmp BYTE PTR") for x in actions)
        # Keep all options for the feature guard, CPU gate and fallback.
        k = "finish/" + ("cold" if init else "warm" if ready else "fallback")
        suffix = sum("0x228]" in x for x in actions)
        if ready != bool(suffix) or not ready and ctr > 1:
            continue
        save(k, p)
    return dict(
        prefix=f"{f[0][0]:x}", site=f"{tag:x}" if tag else None, record=f"{record:x}", paths=entries
    )


def sequence(t, r, z, arm):
    # Only streams covered by the actual code. Early dense, retry
    # and a deliberate late refusal have separate exact witnesses.
    w = t.widths
    assert r["direct_seal"] and not (r["retry"] or r["late_dense"])
    assert z.size <= z.stop and w.max() <= 16384
    raw = bool((z.raw & z.overflow).any())
    allow = arm == "Heads1024" and z.size - SLOTS <= 1024
    if arm == "OmitPair":
        return "direct", [], True
    if raw and not allow:
        return "disabled", [], False
    if len(w) == t.original:
        return "empty", [], True
    visits = []
    for i in range(t.original, len(w)):
        if w[i] > 16:
            which = "long"
        elif z.overflow[i]:
            if not allow:
                visits.append("overflow/refuse")
                return "start", visits, False
            which = "overflow"
        elif w[i] == 0:
            which = "zero"
        else:
            which = "placed"
        visits.append(which + ("/last" if i + 1 == len(w) else "/again"))
    return "start", visits, True


def class_cost(arc):
    return 24 if arc.startswith(("zero/", "placed/")) else 10


def geometry(split, l, arm):
    from spill_census import positions, records

    before = Counter()
    after = Counter()
    categories = Counter()
    starts = Counter()
    ending = Counter()
    observed = Counter()
    for t, r in records(split, l):
        z = positions(t)
        p, first, ok = sequence(t, r, z, REF)
        q, second, yes = sequence(t, r, z, arm)
        assert ok == bool(r["emit"]) and (yes or not ok)
        assert len(first) == r["edited"]
        assert sum(class_cost(k) == 24 for k in first) == r["returned"]
        assert first.count("overflow/refuse") == r["edit_overflow"]
        assert sum(k.startswith("zero/") for k in first) == r["returned_zero"]
        if not yes:
            assert arm == "Heads1024" and (p, first) == (q, second)
        before.update([p, *first])
        after.update([q, *second])
        starts[p + ":" + q] += 1
        ending[str(int(ok)) + str(int(yes))] += 1
        observed.update(
            programs=1,
            active=int(yes),
            was=int(ok),
            walked=len(first),
            returned=r["returned"],
            edits=int(z.edited.sum()),
            zero=int((t.widths == 0).sum()),
            byte=int((z.edited & (t.widths == 1)).sum()),
        )
        for i in range(max(len(first), len(second))):
            f = first[i] if i < len(first) else ""
            s = second[i] if i < len(second) else ""
            categories[f + ":" + s] += 1
    assert sum(starts.values()) == sum(ending.values()) == observed["programs"]
    return dict(
        before=before, after=after, counts=observed, pairs=categories, entry=starts, finish=ending
    )


def charge(old, new, arm, mix):
    # Paired arcs avoid using a cheaper compiled path as additional
    # credit. A first refusal can now continue to a subsequent entry.
    omit = arm == "OmitPair"

    def cost(d, k):
        return d[k]["ops"] if k else 0

    charges = Counter()
    b = mix["counts"]
    credit = 0
    covered = 0
    records = Counter()
    for row, n in mix["entry"].items():
        a, z = row.split(":")
        old_ops = cost(old, a)
        new_ops = cost(new, z)
        charges["prefix"] += n * max(0, new_ops - old_ops - (0 if omit else 6))
    for row, n in mix["finish"].items():
        price = []
        for mode in ("warm", "cold"):
            a, z = ["finish/" + (mode if d == "1" else "fallback") for d in row]
            price.append(cost(new, z) - cost(old, a))
        charges["suffix"] += n * max(0, *price)
    for row, n in mix["pairs"].items():
        a, z = row.split(":")
        fee = cost(new, z) - cost(old, a)
        pap = 0
        if omit:
            assert a and not z
            pap = -class_cost(a)
            credit += n * class_cost(a)
            covered += n * min(-fee, -pap)
        elif not a:
            pap = class_cost(z)
            records["new_edits"] += n
            records["new_returns"] += n * int(pap == 24)
        elif a != z:
            assert a == "overflow/refuse" and z.startswith("overflow/")
        k = "drop" if omit else "recovered" if not a else "common"
        charges[k] += n * max(0, fee - pap)
    if omit:
        assert credit == 10 * b["walked"] + 14 * b["returned"]
    return dict(
        debit=sum(charges.values()),
        detail=charges,
        credited=credit,
        covered=covered,
        extra=records,
        nominal=sum(int(n) * cost(old, k) for k, n in mix["before"].items()),
        actual=sum(int(n) * cost(new, k) for k, n in mix["after"].items()),
    )


def analyze_capture(arm, l, split):
    old = capture(REF, l)
    new = capture(arm, l)
    q = geometry(split, l, arm)
    paper = json.loads(
        (ROOT / "held.json" if split == "held" else ROOT.parent / "f28/prices.json").read_bytes()
    )[l][arm]
    assert q["counts"]["active"] == paper["count"]
    result = charge(old["paths"], new["paths"], arm, q)
    if arm == "Heads1024":
        for k in ("new_returns", "new_edits"):
            assert result["extra"][k] == paper["raw"][k]
    else:
        for k in ("walked", "returned", "edits"):
            assert q["counts"][k] == paper["raw"][k]
        assert q["counts"]["zero"] + q["counts"]["byte"] == paper["raw"]["aliases"]
    return dict(mix=q, price=result)


def receipt(arm):
    out = {l: {k: capture(k, l) for k in [REF, arm]} for l in FLAGS}
    for split in ("train", "held"):
        reports = [analyze_capture(arm, l, split) for l in FLAGS]
        assert reports[0]["mix"] == reports[1]["mix"]
        for layout_name, v in zip(FLAGS, reports, strict=True):
            out[layout_name][split] = v
            print(arm, layout_name, split, v["price"], flush=True)
    (ROOT / f"{arm.lower()}-capture.json").write_text(
        json.dumps(out, indent=1, sort_keys=True) + "\n"
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=(REF, *MODES), default=(REF, *MODES))
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--receipt", action="store_true")
    a = p.parse_args()
    for arm in a.arm:
        if a.receipt:
            receipt(arm)
            continue
        for l in a.layout:
            q = capture(arm, l)
            print(arm, l, {k: e["ops"] for k, e in q["paths"].items()}, flush=True)
