"""F32. Bound compiled command paths with an explicit partition at each loop."""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter

from edit_paths import extra
from lab import FLAGS, HOME, read
from page_routes import parse
from reuse_census import events, old_paths
from reuse_outer import match
from reuse_rules import assign, rules
from reuse_trial import MODES, ROOT
from routes import cfg
from spill_capture import one, summary, ways


def load(arm, l):
    return parse((HOME / f"f32-{arm}-{l}-edit.asm").read_text().splitlines())


def inner(f, arm, l, clear, tail):
    g = [(pc, op) for pc, op in f if clear < pc < tail]
    hit = one(g, r"mov [a-z0-9]+,QWORD PTR \[[a-z0-9]+\+0x2c0\]")
    latch = max(pc for pc, op in g if op.startswith("je ") and pc < hit)
    fill = one(g, r"call QWORD PTR \[rip\+0x[0-9a-f]+\]")
    line = read(
        "objdump",
        "-d",
        "-M",
        "intel",
        f"--start-address={fill}",
        f"--stop-address={fill + 6}",
        match(arm, l),
    )
    assert "memset@" in line
    return dict(hit=hit, latch=latch, fill=fill), extra(f, clear, tail, hit, latch, fill)


def point(f, arm, l):
    start = max(pc for pc, op in f if re.fullmatch(r"mov QWORD PTR \[.*\+0x2d8\],0x0", op))
    clear = one(f, r"mov QWORD PTR \[.*\+0x2f0\],0x0")
    failure = one(f, r"mov BYTE PTR \[.*\+0x263\],0x1")
    *gaps, tail, wide = [pc for pc, op in f if "append_elements" in op]
    assert len(gaps) == int(arm == "PriorZero")
    pushes = [
        pc
        for pc, op in f
        if re.fullmatch(r"mov QWORD PTR \[.*\+0x2d8\],r[a-z0-9]+", op) and pc > start
    ]
    stores = [
        pc
        for pc, op in f
        if re.fullmatch(r"mov DWORD PTR \[r[a-z0-9]+\+r[a-z0-9]+\*4\],r?[a-z0-9]+", op)
        and start < pc < failure
    ]
    back = [
        (pc, int(op.split()[1], 16))
        for pc, op in f
        if op.startswith("jb ") and wide < pc < failure and start < int(op.split()[1], 16) < clear
    ]
    if not back and arm == "OneElseFull":
        for k, (pc, op) in enumerate(f):
            if start < pc < clear and op.startswith("jae ") and int(op.split()[1], 16) < start:
                back.append((pc, f[k + 1][0]))
    assert len(back) == 1, back
    leave, site = back[0]
    assert len(stores) == len(pushes), (stores, pushes)
    assert all(p < s for p, s in zip(pushes, stores, strict=True))
    assert start < site < clear < tail < wide < failure
    assert (wide < leave < failure) or (start < leave < site)
    anchors = dict(
        start=start, site=site, clear=clear, tail=tail, wide=wide, leave=leave, failure=failure
    )
    anchors.update({f"push{i}": x for i, x in enumerate(pushes)})
    anchors.update({f"store{i}": x for i, x in enumerate(stores)})
    if arm == "PriorZero":
        assert start < site < stores[0] < clear < gaps[0] < tail < stores[1]
        ((back, dest),) = [
            (pc, int(op.split()[1], 16))
            for pc, op in f
            if stores[0] < pc < clear
            and op.startswith("jb ")
            and site < int(op.split()[1], 16) < stores[0]
        ]
        anchors.update(gap=gaps[0], leave_alias=back, site_alias=dest)
    return anchors


def possible(v):
    # A lower-bound failure sets the error predicate and then tests
    # it again, so the branch to successful construction is impossible.
    return not any(re.fullmatch(r"mov [ac]l,0x1", o) for o in v)


def upper(ops, options):
    items = {}
    for name, ps in options.items():
        assert ps, name
        item = max(ps, key=len)
        r = summary(ops, item)
        r["lengths"] = sorted(len(p) for p in ps)
        items[name] = r
    return items


def main_body(g, a, ops, flow):
    source = a["site"]
    clear = a["clear"]
    store = a["store0"]
    tail = a["tail"]
    head = {}
    for end, p in ways(g, a["start"], (source,)):
        head.setdefault("start", []).append(p)
    for end, p in ways(g, source, (clear, source, tail)):
        if end != clear:
            continue
        v = [ops[i] for i in p]
        assert any(o.endswith(",0xff") for o in v)
        if not possible(v):
            continue
        wide = any(o.endswith("+0xb8]") for o in v)
        head.setdefault("wide" if wide else "short", []).append(p + (clear,))
    for _, p in ways(g, tail, (store,), ("append_elements", "memcpy")):
        assert a["push0"] in p
        long = a["wide"] in p
        calls = [ops[pc] for pc in p if ops[pc].startswith("call")]
        assert len(calls) == 2 and long == ("append_elements" in calls[-1])
        head.setdefault("long" if long else "normal", []).append(p + (store,))
    assert set(head) == {"start", "wide", "short", "long", "normal"}
    return upper(ops, head)


def following(g, a, ops, flow):
    store = a["store0"]
    second = a["store1"]
    leave = a["leave"]
    loops = [
        (pc, v[0])
        for pc, v in flow.items()
        if v and ops[pc].startswith("jne ") and store < v[0] < second < pc < leave
    ]
    ((back, probe),) = loops
    a.update(probe=probe, repeat=back)
    options = {}
    (first,) = flow[store]
    for end, p in ways(g, first, (probe, leave)):
        k = "enter" if end == probe else "stop"
        options.setdefault(k, []).append(p if end == probe else p + (leave,))
    for end, p in ways(g, probe, (probe, leave)):
        used = second in p
        assert (a["push1"] in p) == used
        assert end == leave or used
        k = "repeat" if end == probe else "finish" if used else "fail"
        options.setdefault(k, []).append(p if end == probe else p + (leave,))
    assert set(options) == {"enter", "stop", "repeat", "finish", "fail"}
    return upper(ops, options)


def mixed(g, a, ops, flow):
    stores = [a["store" + str(i)] for i in range(3)]

    def loop(lo, hi, kind, limit):
        found = [
            (pc, d[0])
            for pc, d in flow.items()
            if d and ops[pc].startswith(kind + " ") and lo < d[0] < hi and d[0] < pc < limit
        ]
        assert len(found) == 1, found
        return found[0]

    back, single = loop(stores[0], stores[1], "jne", stores[2])
    back2, group = loop(stores[1], stores[2], "jne", a["failure"])
    _end, compare = loop(group, stores[2], "je", stores[2])
    assert single < stores[1] < back < group < compare < stores[2] < back2
    a.update(probe=single, repeat=back, group=group, next_group=back2, compare=compare)
    leave = a["leave"]
    choices = {}

    def push(k, p):
        choices.setdefault(k, []).append(p)

    for end, p in ways(g, flow[stores[0]][0], (single, group, leave)):
        if end == single:
            push("enter", p)
        elif end == group:
            push("group_start", p)
        else:
            push("stop", p + (leave,))
    for end, p in ways(g, single, (single, group, leave)):
        assert (stores[1] in p) == (a["push1"] in p)
        used = stores[1] in p
        if end == single:
            assert used
            push("repeat", p)
        else:
            assert end == leave
            push("finish" if used else "fail", p + (leave,))
    # The list loop decrements once before every comparison and
    # also before leaving. The acyclic walk includes the last
    # decrement or mismatching comparison. Add a full loop for
    # every possible equal hit, including on a failed attempt.
    for end, p in ways(g, compare, (compare, group, leave)):
        if end == compare:
            push("compare", p)
    for end, p in ways(g, group, (group, leave)):
        assert (stores[2] in p) == (a["push2"] in p)
        used = stores[2] in p
        if end == group:
            assert used and compare in p
            push("group_take", p)
        else:
            push("group_finish" if used else "group_fail", p + (leave,))
    assert len(choices) == 10, choices.keys()
    return upper(ops, choices)


def collect(arm, l):
    f = load(arm, l)
    anchors = point(f, arm, l)
    if arm == "PriorZero":
        from reuse_carried import carried

        normal, new, helpers = carried(f, anchors, arm, l, upper)
        return dict(
            arm=arm,
            layout=l,
            anchors={k: f"{pc:x}" for k, pc in anchors.items()},
            normal=normal,
            new=new,
            helpers=helpers,
        )
    g = [(pc, op) for pc, op in f if anchors["start"] <= pc < anchors["failure"]]
    ops, flow = cfg(g)
    info, hits = inner(f, arm, l, anchors["clear"], anchors["tail"])
    anchors.update(info)
    normal = main_body(g, anchors, ops, flow)
    if arm == "NextZero":
        new = following(g, anchors, ops, flow)
    elif arm == "OneElseFull":
        new = mixed(g, anchors, ops, flow)
    else:
        raise ValueError(arm)
    return dict(
        arm=arm,
        layout=l,
        anchors={k: f"{pc:x}" for k, pc in anchors.items()},
        normal={**normal, **hits},
        new=new,
    )


def steps(a, final):
    v = Counter(row=1)
    v["wide" if a["w"] > 16 else "short"] += 1
    v["long" if a["n"] > 16 else "normal"] += 1
    v["last" if final else "more"] += 1
    offset = 0
    for j, _, c in a["operations"]:
        v[
            ("copy-" if offset < j else "skip-")
            + ("zero" if c == 0 else "one" if c == 1 else "many")
        ] += 1
        offset = j + 1
    return v


def sequences(arm, split):
    rule = next(f for f in rules() if f.key == arm)
    freq = Counter()
    extra = Counter()
    skipped = Counter()
    all0 = Counter()
    for t in events(split):
        targets, checks = assign(rule, t)
        assert t["stop"] > t["raw_words"] + len(targets)
        data = t["edits"]
        freq["start"] += int(bool(data))
        all0["start"] += int(bool(data))
        for i, x in enumerate(data):
            last = i + 1 == len(data)
            d = steps(x, last)
            all0.update(d)
            if targets[i] == i:
                freq.update(d)
            else:
                skipped.update(d)
            if arm == "PriorZero":
                extra["alias"] += int(targets[i] != i)
            elif arm == "OneElseFull" and x["grouped"] > 1:
                if targets[i] == i:
                    extra["group_start"] += 1
                else:
                    extra["group_take"] += 1
                    extra["compare"] += x["grouped"]
                if last or targets[i + 1] != targets[i]:
                    extra["group_fail"] += 1
                    extra["compare"] += x["grouped"]
            elif arm in ("NextZero", "OneElseFull"):
                entry = targets[i] == i
                active = x["grouped"] == 1 and not last
                if entry:
                    extra["enter" if active else "stop"] += 1
                else:
                    extra["repeat" if not last else "finish"] += 1
                if active and targets[i + 1] != targets[i]:
                    extra["fail"] += 1
            else:
                raise ValueError(arm)
    assert freq + skipped == all0
    return freq, extra, skipped, all0


def instructions(counts, paths):
    return sum(n * paths[k]["ops"] for k, n in counts.items())


def score(v, split):
    l = v["layout"]
    arm = v["arm"]
    freq, repeats, skipped, all0 = sequences(arm, split)
    prior = old_paths()[l]
    ctl = json.loads((ROOT.parent / f"f30/body-{split}.json").read_bytes())[l]["all"]
    assert all0 == Counter(ctl["freq"])
    assert instructions(all0, prior) == ctl["ops"]
    prices = json.loads((ROOT.parent / f"f31/{split}.json").read_bytes())[l][arm]
    n = skipped["row"]
    assert prices["counts"]["taken"] == n
    assert instructions(skipped, prior) - 30 * n == prices["counts"]["caller_" + l]
    old = instructions(freq, prior)
    normal = instructions(freq, v["normal"])
    alias = instructions(repeats, v["new"])
    z = Counter(prices["slots"])
    start = repeats.get("enter", 0) * v["new"].get("enter", {}).get("ops", 0)
    start += repeats.get("stop", 0) * v["new"].get("stop", {}).get("ops", 0)
    start += repeats.get("group_start", 0) * v["new"].get("group_start", {}).get("ops", 0)
    main = z["start"] + z["stop"] + z["unmatched"]
    if arm == "PriorZero":
        assert z["retain"] == 9 * freq["row"] + 4 * n and repeats["alias"] == n
        main += 9 * freq["row"] - 9 * n
    trial = sum(z.values()) - main - z["earlier"]
    row = normal + start - old
    additional = alias - start - 30 * n
    # Keep the positive debit of each category. Never pay an
    # overrun from an unexpected saving in another category.
    extra = dict(normal=max(0, row - main), repeat=max(0, additional - trial))
    return dict(
        split=split,
        normal=freq,
        repeats=repeats,
        skipped=skipped,
        prior=old,
        body=normal,
        current=normal + alias,
        other=alias,
        retained=30 * n,
        reserve=z["earlier"],
        ordinary_budget=main,
        ordinary=row,
        repeat_budget=trial,
        repeat=additional,
        excess=extra,
        debit=sum(extra.values()),
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    for l in args.layout:
        for arm in args.arm:
            result = collect(arm, l)
            print(
                arm,
                l,
                {
                    k: (v.get("lengths") or v["ops"])
                    for k, v in (result["normal"] | result["new"]).items()
                },
                flush=True,
            )
            for split in ("train", "held"):
                t = score(result, split)
                print(
                    split,
                    t["ordinary"],
                    t["ordinary_budget"],
                    t["repeat"],
                    t["repeat_budget"],
                    t["excess"],
                    flush=True,
                )
                result[split] = t
            (ROOT / f"paths-{arm}-{l}.json").write_text(
                json.dumps(result, sort_keys=True, indent=1) + "\n"
            )
