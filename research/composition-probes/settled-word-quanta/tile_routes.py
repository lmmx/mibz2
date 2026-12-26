"""F18b. Reconstruct feasible marked-tile paths in the existing release binaries."""

from __future__ import annotations

import argparse
import json
from collections import deque

import direct
from batch import MODES, REF, tree
from codegen import functions
from lab import FLAGS, HERE, digest
from machine import find
from routes import cfg, clean, crc_cycles, summarize

ROOT = HERE / "results"
DIRECT = (REF, "FWUW8", "OIUW8")
ARMS = (*DIRECT, *MODES)


def arc(ops, flow, begin, finish, product_sites, goal, forced):
    """Shortest path with the specified counts at each distinct product site.

    Stops on the first return to begin. Never permit the terminal lookahead
    on a continuing cycle, even if that produces a shorter control path.
    """
    zero = (0,) * len(goal)
    q = deque([(begin, zero, ())])
    visited = set()
    while q:
        pc, counts, path = q.popleft()
        if path and pc == finish:
            if counts == goal:
                return summarize(ops, path)
            continue
        if (path and pc == begin) or (pc, counts) in visited:
            continue
        visited.add((pc, counts))
        op = ops[pc]
        if op.startswith("call") and "memcpy@" not in op:
            continue
        if pc in product_sites:
            j = product_sites[pc]
            if counts[j] >= goal[j]:
                continue
            counts = tuple(x + int(i == j) for i, x in enumerate(counts))
        for nxt in flow.get(pc, ()):
            if pc in forced and forced[pc] != nxt:
                continue
            q.append((nxt, counts, path + (pc,)))
    raise ValueError((hex(begin), hex(finish), goal, forced))


def fixed(costs):
    # Lengths zero through four. The single positive entry overhead
    # is paid once and the loop trip cost for every complete group.
    base = costs[0]
    slope = costs[2] - costs[1]
    start = costs[1] - base - slope
    assert costs == [base] + [base + start + i * slope for i in range(1, 5)]
    return dict(base=base, enter=start, slope=slope)


def prior(f):
    ops, flow = cfg(f)
    # Match the only possible terminal lookahead, a jae branch skipping
    # the mark-array pointer reload and the load of the next start.
    (i,) = [
        i
        for i, (pc, op) in enumerate(f[:-3])
        if op.startswith("jae ")
        and flow[pc][0] == f[i + 3][0]
        and "QWORD PTR [rsp" in f[i + 1][1]
        and "DWORD PTR" in f[i + 2][1]
        and "*8]" in f[i + 2][1]
    ]
    pc = f[i][0]
    dest, next_pc = flow[pc]
    anchor = f[i - 3][0]
    assert ops[anchor].startswith("inc ")
    assert ops[f[i - 1][0]].startswith("cmp ")
    assert len([1 for t in flow.values() if anchor in t]) == 2
    # The only returning path after leaving the loop is the straight
    # line scalar 64-byte reduction followed by return.
    (end,) = [pc for pc, op in f if op.startswith("ret")]
    epilogue = f[i - 4][0]
    assert ops[epilogue].startswith("je ")
    close = flow[epilogue][0]
    assert anchor in flow[epilogue] and close > anchor
    cycles = crc_cycles(f)
    assert len(cycles) == 3
    products = {}
    for c in cycles:
        addresses = [int(op.split()[0], 16) for op in c["code"] if "pclmul" in op]
        assert len(addresses) == 8
        for point in addresses:
            assert point not in products
            products[point] = 0 if max(addresses) < anchor else 1 if c["ops"] > 50 else 2
    prefix = {pc for pc, op in f if "pclmul" in op and pc not in products}
    assert len(prefix) == 4 and max(prefix) < anchor
    result = {}
    samples = {}
    for name in ("prefix", "jump", "last"):
        measures = []
        for k in range(5):
            if name == "prefix":
                v = arc(ops, flow, f[0][0], anchor, products, (8 * k, 0, 0), {})
                assert v["multiply"] == 4 + 8 * k
                assert len(v["calls"]) == 1 and "memcpy" in v["calls"][0]
            else:
                final = name == "last"
                fixed_branch = {
                    pc: dest if final else next_pc,
                    epilogue: close if final else anchor,
                }
                v = arc(
                    ops,
                    flow,
                    anchor,
                    end if final else anchor,
                    products,
                    (0, 8, 8 * k),
                    fixed_branch,
                )
                assert not v["calls"] and v["multiply"] == 8 + 8 * k
                assert any(op.startswith(f"{next_pc:x} ") for op in v["code"]) == (not final)
                if final:
                    v["ops"] += 1  # include ret
            measures.append(v["ops"])
            if k in (0, 1):
                samples[name + str(k)] = [op.split()[0] for op in v["code"]]
        result[name] = fixed(measures)
    basic, post, jump = [v["ops"] for v in cycles]
    assert result["prefix"]["slope"] == basic
    assert result["jump"]["slope"] == result["last"]["slope"] == post
    assert result["jump"]["enter"] == result["last"]["enter"]
    assert result["jump"]["base"] == jump + 2
    tail = [op for address, op in f if close <= address <= end]
    assert not any(op.startswith(("j", "call")) for op in tail)
    assert result["last"]["base"] == result["jump"]["base"] - 2 + len(tail)
    return dict(
        arcs=result,
        previous=[basic, post, jump],
        tail=len(tail),
        next_loads=[clean(a, op) for a, op in f[i + 1 : i + 3]],
        anchors=[f"{a:x}" for a in (anchor, pc, epilogue, close, end)],
        samples=samples,
        page=[clean(a, op) for a, op in f],
    )


def census(layouts, arms):
    out = {}
    for layout in layouts:
        row = {}
        for arm in arms:
            root = (direct.tree if arm in DIRECT else tree)(arm, "code")
            exe = root / f"target-aot-{layout}/release/sq_driver"
            folder = "f13" if arm in DIRECT else "f17"
            ref = json.loads((ROOT / folder / "routes.json").read_bytes())[layout][arm]
            h = digest(exe)
            assert ref["binary"] == h
            c = prior(find(functions(exe), "settled::fold::vector_fold::four"))
            assert c["previous"] == [z["ops"] for z in ref["crc"]]
            if not row:
                row["reference"] = c
            for k in ("arcs", "tail", "previous"):
                assert row["reference"][k] == c[k], (layout, arm, k, c[k])
            row[arm] = dict(binary=h, arcs=c["arcs"], next_loads=c["next_loads"])
        out[layout] = row
    return out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--layout", choices=FLAGS, nargs="+", default=list(FLAGS))
    p.add_argument("--arm", choices=ARMS, nargs="+", default=list(ARMS))
    a = p.parse_args()
    d = census(a.layout, a.arm)
    print(json.dumps(d, sort_keys=True))
