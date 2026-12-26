"""F20. Validate entire marked CRC paths against ordered product events in each build."""

from __future__ import annotations

import argparse
import json
from collections import deque
from functools import cache

import batch
import batch_routes
from codegen import functions
from handoff import MODES, REF, ROOT, tree
from lab import FLAGS, HOME, RUST, digest
from machine import find
from routes import cfg, clean, crc_cycles, summarize
from stage import AOT
from tile_routes import fixed, prior


def framed(f, arm):
    ops, flow = cfg(f)
    cycles = crc_cycles(f)
    assert len(cycles) == 3
    (end,) = [pc for pc, op in f if op.startswith("ret")]
    sites = {}
    # Identify the three product regions independently of their relative addresses.
    # Prefix products are reachable without any action, post products require one.
    for v in cycles:
        addresses = [int(row.split()[0], 16) for row in v["code"] if "pclmul" in row]
        assert len(addresses) == 8
        assert sum("pshufb" in op for op in v["code"]) == 4
        assert not v["calls"] and not sites.keys() & set(addresses)
        assert 24 <= v["ops"] <= 85
        sites.update({pc: min(addresses) for pc in addresses})
    (jump,) = {sites[int(v["code"][0].split()[0], 16)] for v in cycles if v["ops"] > 45}
    others = set(sites.values()) - {jump}
    assert len(others) == 2

    def path(sequence):
        # Index into an exact sequence. Each 8-product group must be
        # encountered at its own sites, in the indicated order.
        q = deque([(f[0][0], 0, ())])
        seen = set()
        while q:
            pc, i, trail = q.popleft()
            if pc == end and i == len(sequence):
                result = summarize(ops, trail + (end,))
                assert len(result["calls"]) == 1 and "memcpy" in result["calls"][0]
                assert (
                    result["multiply"]
                    == len(sequence) + {"Range": 4, "Compact": 12, "Carry": 8}[arm]
                )
                return result
            if (pc, i) in seen:
                continue
            seen.add((pc, i))
            if ops[pc].startswith("call") and "memcpy@" not in ops[pc]:
                continue
            if pc in sites:
                if i == len(sequence) or sites[pc] != sequence[i]:
                    continue
                i += 1
            for nxt in flow.get(pc, ()):
                q.append((nxt, i, trail + (pc,)))
        return None

    (prefix,) = [x for x in others if path([x] * 8)]
    (post,) = others - {prefix}

    @cache
    def sample(k, gaps):
        s = [prefix] * (8 * k)
        for g in gaps:
            s.extend([jump] * 8 + [post] * (8 * g))
        r = path(s)
        assert r is not None, (k, gaps)
        return r

    zero = sample(0, ())
    single = sample(0, (0,))
    nums = [sample(0, (0,) * m)["ops"] for m in range(5)]
    lead = fixed([sample(k, (0,))["ops"] for k in range(5)])
    gap = fixed([sample(0, (k,))["ops"] for k in range(5)])
    body = fixed(nums)
    assert sorted([lead["slope"], gap["slope"], body["slope"]]) == [v["ops"] for v in cycles]
    assert gap["base"] == lead["base"] == single["ops"]
    common = []
    for x, y in zip(reversed(zero["code"]), reversed(single["code"])):
        if x != y:
            break
        common.append(x)
    assert " ret" in common[0]
    assert not any(op.split()[1].startswith(("j", "call")) for op in common)
    # Explicit interleavings force multiple separate post-loop entries,
    # including non-terminal positive gaps and the very last possible one.
    tests = {}
    for k, gaps in [
        (0, ()),
        (1, ()),
        (4, ()),
        (2, (0, 0, 2)),
        (2, (1, 2, 3)),
        (1, (3, 0, 0)),
        (0, (1, 0, 2, 0)),
        (3, (0, 1, 0, 2)),
        (1, (1, 1, 1, 1)),
    ]:
        expected = body["base"] + lead["enter"] * bool(k) + lead["slope"] * k
        expected += body["enter"] * bool(gaps) + body["slope"] * len(gaps)
        expected += gap["enter"] * sum(bool(q) for q in gaps) + gap["slope"] * sum(gaps)
        r = sample(k, gaps)
        assert r["ops"] == expected, (k, gaps, r["ops"], expected)
        tests[str((k, gaps))] = expected
    return dict(
        base=body["base"] - len(common),
        tail=len(common),
        enter=body["enter"],
        jump=body["slope"],
        prefix=lead,
        post=gap,
        product_entry=zero["multiply"],
        sites=[f"{p:x}" for p in (prefix, jump, post)],
        mixed=tests,
        samples={
            name: [op.split()[0] for op in x["code"]]
            for name, x in [("zero", zero), ("one", single), ("mixed", sample(1, (0, 1, 0)))]
        },
        page=[clean(pc, op) for pc, op in f],
    )


def match(root, layout):
    exe = root / f"target-aot-{layout}/release/sq_driver"
    file = "f17-code.out" if root.name.startswith("v5-") else "f20-code.out"
    entries = [
        json.loads(line) for line in (HOME / file).read_text().splitlines() if line.startswith("{")
    ]
    (v,) = [x for x in entries if x["layout"] == layout and x["src"] == root.name]
    assert v["flags"] == (FLAGS[layout] + " " + AOT).strip()
    assert v["rustc"] == RUST and not v["observe"]
    assert v["binary"] == digest(exe)
    return exe


def control(layout):
    return json.loads((ROOT.parent / "f17/routes.json").read_bytes())[layout][REF]


def inspect(layout, arm):
    exe = match((tree if arm != REF else batch.tree)(arm, "code"), layout)
    syms = functions(exe)
    ref = control(layout)
    if arm == REF:
        assert digest(exe) == ref["binary"]
        shape = ref
    else:
        shape = batch_routes.inspect(exe, REF)
    old = prior(find(syms, "settled::fold::vector_fold::four"))
    past = json.loads((ROOT.parent / "f18/routes.json").read_bytes())[layout]["reference"]
    if arm == REF:
        assert all(old[k] == past[k] for k in ("arcs", "previous", "tail"))
        # Full reference page in F18 is FI. Compare absolute addresses
        # only against the record for this binary.
        n = json.loads((ROOT.parent / "f18/routes.json").read_bytes())[layout][REF]
        assert n["next_loads"] == old["next_loads"] and n["binary"] == digest(exe)
    current = None if arm == REF else framed(find(syms, "settled::fold::framed::bounded"), arm)
    return dict(
        arm=arm,
        layout=layout,
        geometry=shape,
        old={k: old[k] for k in ("arcs", "previous", "tail")},
        current=current,
    )


if __name__ == "__main__":
    choices = [REF, *MODES]
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=choices, default=choices)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    print(
        json.dumps(
            {l: {arm: inspect(l, arm) for arm in args.arm} for l in args.layout}, sort_keys=True
        )
    )
