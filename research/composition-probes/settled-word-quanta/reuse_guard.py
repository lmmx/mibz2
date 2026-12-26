"""F32. Compare instruction counts along corresponding successful pre-edit paths."""

from __future__ import annotations

import argparse
import collections
import json
import re
from dataclasses import dataclass

from lab import FLAGS
from reuse_paths import load
from reuse_trial import MODES, REF, ROOT
from routes import cfg


def graph(f):
    ops, flow = cfg(f)
    stop = max(pc for pc, op in f if re.fullmatch(r"mov QWORD PTR \[.*\+0x2d8\],0x0", op))
    entry = f[0][0]
    pred = collections.defaultdict(set)
    for pc, targets in flow.items():
        if pc == stop:
            continue
        if ops[pc].startswith("call") and any(
            k in ops[pc] for k in ("panic", "fail", "::unwrap_failed")
        ):
            continue
        for k in targets:
            pred[k].add(pc)
    work = [stop]
    good = set()
    while work:
        n = work.pop()
        if n not in good:
            good.add(n)
            work.extend(pred[n])
    assert entry in good
    direct = {i: [d for d in flow[i] if d in good and i in pred[d]] for i in good}
    assert not direct[stop]
    assert all(direct[x] for x in good if x != stop)
    return entry, stop, ops, direct


def straight(ops, flow, start):
    sites = []
    i = start
    while flow[i]:
        assert i not in sites
        sites.append(i)
        if len(flow[i]) == 2:
            assert ops[i].startswith("j") and not ops[i].startswith("jmp")
            return sites
        (i,) = flow[i]
    return sites


def clean_calls(ops, pcs):
    return [
        re.sub(r"^call (?:[0-9a-f]+ |QWORD PTR \[.*\])", "", ops[pc])
        for pc in pcs
        if ops[pc].startswith("call")
    ]


def cond(ops, pc):
    return ops[pc].split()[0]


def choices(old, new):
    if old == new:
        return (0, 1)
    for a, b in (
        ("je", "jne"),
        ("ja", "jbe"),
        ("jb", "jae"),
        ("jl", "jge"),
        ("js", "jns"),
        ("jg", "jle"),
    ):
        if {old, new} == {a, b}:
            return (1, 0)
    return None


@dataclass
class Piece:
    src: tuple
    sites: tuple
    dest: list
    signs: tuple

    def charge(self):
        return len(self.sites[1]) - len(self.sites[0])


def pair(arm, l, trace=False):
    control = graph(load(REF, l))
    candidate = graph(load(arm, l))
    graphs = [control, candidate]
    entry = tuple(g[0] for g in graphs)
    end = tuple(g[1] for g in graphs)
    result = {}
    todo = collections.deque([entry])
    keys = {}
    while todo:
        src = todo.popleft()
        if src in result:
            continue
        sites = tuple(straight(ops, flow, x) for (_, _, ops, flow), x in zip(graphs, src))
        calls = tuple(clean_calls(g[2], p) for g, p in zip(graphs, sites))
        final = tuple(p[-1] if p else code for p, code in zip(sites, src))
        choices0 = [g[3][k] for g, k in zip(graphs, final)]
        signs = tuple(
            cond(g[2], k) if len(d) == 2 else "end" for g, d, k in zip(graphs, choices0, final)
        )
        order = choices(*signs)
        if calls[0] != calls[1] or order is None or len(choices0[0]) != len(choices0[1]):
            keys[src] = (signs, calls, sites)
            if trace:
                continue
            raise ValueError(src, signs, calls)
        if signs[0] == "end":
            assert all(k == dest or d == [dest] for k, d, dest in zip(final, choices0, end))
            targets = []
        else:
            targets = [(v, choices0[1][order[i]]) for i, v in enumerate(choices0[0])]
        result[src] = Piece(src, sites, targets, signs)
        todo.extend(targets)
    if trace:
        print(l, arm, len(result), len(keys), flush=True)
        for src, (signs, calls, sites) in list(keys.items())[:10]:
            print(
                " ".join(f"{k:x}" for k in src),
                signs,
                [f"{v[-1]:x}" for v in sites],
                str(calls)[:154],
                flush=True,
            )
    return entry, result, keys


def cycles(entry, result):
    entered = set()
    done = set()
    order = []
    feedback = []

    def walk(x):
        if x in done:
            return
        assert x not in entered
        entered.add(x)
        for y in result[x].dest:
            if y in entered:
                feedback.append((x, y))
            else:
                walk(y)
        entered.remove(x)
        done.add(x)
        order.append(x)

    walk(entry)
    dist = {entry: 0}
    exits = []
    for src in reversed(order):
        node = result[src]
        cost = dist[src] + node.charge()
        for dst in node.dest:
            if (src, dst) not in feedback:
                dist[dst] = max(dist.get(dst, cost), cost)
        if not node.dest:
            exits.append(cost)
    assert len(order) == len(result) == len(dist)
    penalties = {(x, y): dist[x] + result[x].charge() - dist[y] for x, y in feedback}
    return max(exits), penalties


# The Offset control has the same 49 ordered return sites in both builds.
# Attach bounds to PCs in this one pinned function. Multiple returns to a
# site share its bound. Charge different sites separately even if
# alternative branches pass the same source-level event.
SITES = """
fa590 fe460 alpha
fa59d fe46d alpha
fa618 fe4e8 lo2
fa710 fe600 hi2
fa71c fe60c hi2
fa790 fe690 hi2
fa8b0 fe7b0 lo3
fa8bf fe7bf lo3
fa980 fe890 lo3
fa9bc fe8cc lo3
faa00 fe920 hi3
faa0c fe92c hi3
faac0 fea00 hi3
faafc fea3c hi3
fab6b feabb lower
fabd6 feb2a range
fac90 febe0 suffix
faca2 febf2 suffix
fad1e fec6e suffix
fadf0 fed40 full
fae54 feda8 full
fae60 fedc0 full
faec0 fee20 full
faf09 fee73 full
faf5e feec8 interior
faf6d feed7 interior
fafbc fef35 interior
fb05c fefdc recheck
fb100 ff080 recheck
fb10c ff08c recheck
fb1a0 ff130 insert
fb1e2 ff172 insert
fb2cb ff267 locate
fb302 ff29e locate
fb33e ff2da search_bound
fb40e ff3ba locate
fb416 ff3c5 locate
fb441 ff3f4 search_bound
fb50a ff4bf locate
fb512 ff4c7 locate
fb553 ff50a search_bound
fb613 ff5d6 locate
fb61b ff5de locate
fb674 ff637 search_bound
fb763 ff72c guard
fb7e0 ff7b0 next
fb819 ff7fe next
fb844 ff82b next
fb8b4 ff89e bytes
"""


def post(arm, l, suffix=""):
    # The body includes the comparison and restoring branch.
    # Only the success epilogue is still unpaid.
    f = load(arm, l)
    ops, flow = cfg(f)
    if arm == REF:
        a = json.loads((ROOT.parent / "f30/editor.json").read_bytes())[l]["anchors"]
    else:
        a = json.loads((ROOT / f"paths-{arm}-{l}.json").read_bytes())["anchors"]
    pc = int(a["leave" + suffix], 16)
    site = int(a["site" + suffix], 16)
    assert site in flow[pc] and len(flow[pc]) == 2
    (pc,) = [z for z in flow[pc] if z != site]
    tail = []
    while flow[pc]:
        assert pc not in tail and not ops[pc].startswith("call")
        tail.append(pc)
        (pc,) = flow[pc]
    assert ops[pc] == "ret"
    return [f"{i:x}" for i in tail + [pc]]


def bound(arm, l):
    e, paired, keys = pair(arm, l)
    assert not keys
    base, fees = cycles(e, paired)
    names = {
        int(line.split()[int(l == "J")], 16): line.split()[-1]
        for line in SITES.splitlines()
        if line
    }
    assert names.keys() == {y[0] for x, y in fees}
    costs = collections.Counter()
    returns = {}
    for (x, y), v in fees.items():
        a, b = y
        costs[a] = max(costs[a], v)
        returns[f"{x[0]:x}>{a:x}.{x[1]:x}>{b:x}"] = v
    assert len(returns) == len(fees)
    orig = post(REF, l)
    tail = post(arm, l)
    if arm == "PriorZero":
        tail = max((tail, post(arm, l, "_alias")), key=len)
    result = dict(
        arm=arm,
        layout=l,
        parts=len(paired),
        sites=len(names),
        edges=len(fees),
        initial=base,
        reversals=sum(t.signs[0] != t.signs[1] for t in paired.values()),
        control=orig,
        final=tail,
        returns=returns,
    )
    trips = json.loads((ROOT / f"trips-{l}.json").read_bytes())
    assert (
        trips["sha"]
        == json.loads((ROOT / f"trips-{'D' if l == 'J' else 'J'}.json").read_bytes())["sha"]
    )
    for split in ("train", "held"):
        q = trips[split].copy()
        body = json.loads((ROOT / f"paths-{arm}-{l}.json").read_bytes())[split]
        assert body["reserve"] == 12 * (q["success"] + q["guard"])
        # Each of the four locations skips at most j complete nonempty
        # words. The raw dictionary is strictly positive before editing.
        q["locate"] = 4 * q["seek"]
        charges = {
            f"{a:x}": dict(event=names[a], trips=q[names[a]], delta=v, issues=v * q[names[a]])
            for a, v in costs.items()
            if v > 0
        }
        recurring = sum(a["issues"] for a in charges.values())
        setup = max(0, base) * q["success"]
        postpaid = max(0, len(tail) - len(orig)) * q["success"]
        total = setup + postpaid + recurring
        result[split] = dict(
            before=setup,
            after=postpaid,
            loops=charges,
            recurring=recurring,
            charge=total,
            reserve=body["reserve"],
            extra=max(0, total - body["reserve"]),
        )
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--trace", action="store_true")
    args = p.parse_args()
    for l in args.layout:
        for arm in args.arm:
            if not args.trace:
                b = bound(arm, l)
                print(
                    arm,
                    l,
                    b["parts"],
                    b["reversals"],
                    [(b[s]["charge"], b[s]["reserve"], b[s]["extra"]) for s in ("train", "held")],
                    flush=True,
                )
                (ROOT / f"guard-{arm}-{l}.json").write_text(
                    json.dumps(b, sort_keys=True, indent=1) + "\n"
                )
                continue
            e, paired, mismatch = pair(arm, l, args.trace)
            if not mismatch:
                cost, fees = cycles(e, paired)
                print(
                    arm,
                    l,
                    len(paired),
                    len(fees),
                    cost,
                    " ".join(f"{a[0]:x}->{b[0]:x}={v}" for (a, b), v in fees.items() if v > 0),
                    flush=True,
                )
