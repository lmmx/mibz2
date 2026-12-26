"""F20. Account for the outer emit loop, including the final call and range helpers."""

from __future__ import annotations

import argparse
import json
from collections import defaultdict

import batch
from codegen import functions
from handoff import MODES, REF, tree
from handoff_routes import match
from lab import FLAGS, digest
from machine import find, lines
from routes import cfg, clean, crc_cycles, summarize

ANCHORS = 96


def helper(symbols, op):
    name = op.split("<", 1)[-1].removesuffix(">")
    start, body = symbols[name]
    assert int(op.split()[1], 16) == start
    f = lines(body)
    valid = []
    for path in ways(f, start):
        v = summarize(dict(f), path)
        if not v["calls"]:
            valid.append(v)
    # In the actual calls the range is 0..=used, with used < 511.
    # Charge the longest successful helper path in case of alternatives.
    assert valid
    return max(valid, key=lambda x: x["ops"])


def ways(f, start, page=None):
    ops, flow = cfg(f)
    q = [(start, ())]
    while q:
        pc, trail = q.pop()
        if pc == page and trail:
            yield trail
            continue
        assert pc not in trail
        trail = trail + (pc,)
        op = ops[pc]
        if op.startswith("ret"):
            yield trail
            continue
        if op.startswith("call") and ("fail" in op or "panic" in op):
            continue
        for dest in flow.get(pc, ()):
            q.append((dest, trail))


def tag(op):
    for needle, label in (
        ("memset@", "init"),
        ("::group::page>", "page"),
        ("::vector_fold::four>", "four"),
        ("::framed::bounded>", "frame"),
        ("::crc::update_with>", "stock"),
        ("::crc::update>", "scalar_fallback"),
        ("RangeInclusive<usize>", "index"),
    ):
        if needle in op:
            return label
    raise ValueError(op)


def paths(f, symbols, arm):
    ops, flow = cfg(f)
    (page,) = [pc for pc, op in f if op.startswith("call") and "::group::page>" in op]
    (cmp_index,) = [
        i for i, (pc, op) in enumerate(f) if op.startswith("cmp ") and op.endswith(",0x8000")
    ]
    j = cmp_index + 1
    while f[j][1].startswith(("mov ", "nop", "xchg ax,ax", "data16")):
        j += 1
    limit = f[j][0]
    assert ops[limit].startswith("jb ")
    skip = flow[limit][0]
    # The two distinct backedges start a segment, or fetch a page from
    # next_page. The former alone reloads the last id and final count.
    back = sorted(
        {dest for pc, targets in flow.items() if pc > page for dest in targets if dest < page}
    )
    assert len(back) == 2, [hex(pc) for pc in back]
    segment, inner = back
    (finish,) = [pc for pc, dest in flow.items() if segment in dest and pc > page]
    assert "WORD PTR" in ops[segment] and ops[segment].startswith("movzx ")
    hops = defaultdict(list)
    helpers = {}
    for start in (f[0][0], page):
        for trail in ways(f, start, page):
            returns = ops[trail[-1]].startswith("ret")
            if returns and not any(ops[pc].startswith("not e") for pc in trail):
                continue
            calls = []
            extra = 0
            for pc in trail:
                op = ops[pc]
                if op.startswith("call"):
                    label = tag(op)
                    if label == "index":
                        name = f"{pc:x}"
                        if name not in helpers:
                            helpers[name] = helper(symbols, op)
                        extra += helpers[name]["ops"]
                    else:
                        calls.append(label)
            # Carry's too-short/too-long final fallback calls the scalar
            # collapse out of line. Exclude this whole path, and fail
            # closed in the price if any such tile actually occurs.
            if "scalar_fallback" in calls:
                assert arm == "Carry" and returns
                continue
            if start != page:
                if returns:  # malformed or empty Program
                    continue
                assert calls == ["init"] and segment in trail and inner in trail
                key = "start"
            else:
                assert calls.pop(0) == "page" and limit in trail
                flush = trail[trail.index(limit) + 1] != skip
                if returns:
                    # A real flush must perform its update inside the
                    # segment loop. No page with length >= 32 KiB
                    # reaches the early exit for empty data.
                    at_finish = trail.index(finish)
                    inside = [
                        pc
                        for pc in trail[1:at_finish]
                        if ops[pc].startswith("call") and tag(ops[pc]) != "index"
                    ]
                    if len(inside) != int(flush):
                        continue
                    # A flush immediately preceding end means the extra final
                    # tile has zero bytes. Only Offset calls stock CRC on it.
                    if flush and arm == REF:
                        if len(calls) != 2 or calls[-1] != "stock":
                            continue
                        calls.pop()
                    if len(calls) > 1 or (flush and not calls):
                        continue
                    if not flush and not calls and arm == REF:
                        continue
                    kind = "flush" if flush else "tail"
                else:
                    if int(flush) != len(calls):
                        continue
                    kind = "segment" if segment in trail else "next"
                    assert inner in trail
                key = kind + "/" + (calls[0] if calls else "none")
            rec = summarize(ops, trail)
            hops[key].append(
                dict(
                    ops=rec["ops"] + extra,
                    helpers=extra,
                    stack=rec["stack"],
                    calls=rec["calls"],
                    pcs=[f"{pc:x}" for pc in trail],
                )
            )
    wanted = {"next/none", "segment/none", "start"}
    targets = (
        ("stock", "four") if arm == REF else ("frame",) if arm == "Carry" else ("stock", "frame")
    )
    wanted.update(f"{a}/{b}" for a in ("next", "segment", "tail", "flush") for b in targets)
    assert wanted <= hops.keys(), (arm, wanted - hops.keys(), list(hops))
    result = {}
    for key, paths in hops.items():
        # Retain all possible outside paths. With a large marked fallback
        # the short-supply and too-long predicates can both reach four.
        if key in wanted:
            assert len(paths) == 1, (arm, key, [(x["ops"], x["calls"]) for x in paths])
        result[key] = max(paths, key=lambda r: r["ops"])
    return dict(
        hops=result,
        helpers=helpers,
        anchors=[f"{pc:x}" for pc in (segment, inner, page, limit, skip)],
        alternatives={k: len(v) for k, v in hops.items()},
        page=[clean(pc, op) for pc, op in f],
    )


def inspect(layout, arm):
    src = (tree if arm != REF else batch.tree)(arm, "code")
    exe = match(src, layout)
    symbols = functions(exe)
    detail = paths(find(symbols, "settled::emit"), symbols, arm)
    stock = crc_cycles(find(symbols, "crc::update_with"))
    assert len(stock) == 1 and stock[0]["multiply"] == 8
    return dict(binary=digest(exe), stock=stock[0], **detail)


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=(REF, *MODES), default=[REF, *MODES])
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    print(
        json.dumps({l: {arm: inspect(l, arm) for arm in a.arm} for l in a.layout}, sort_keys=True)
    )
