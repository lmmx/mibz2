"""F17. Audit release paths from one eligible group to the next, without observers."""

from __future__ import annotations

import argparse
import json
import re
from collections import deque

import direct
import direct_producer
from batch import MODES, REF, ROOT, tree
from codegen import functions
from direct_routes import products
from lab import FLAGS, HOME, RUST, digest
from machine import find, lines
from routes import cfg, clean, crc_cycles, out, summarize, word
from stage import AOT

ALL = (REF, *MODES)
BANDS = ("first", "repeat")


def entries(page, arm):
    scalar = next(pc for pc, op in page if word(op) and "[rsp" not in op)
    if arm in (REF, "Offset"):
        assert not any("vptest" in op for _, op in page)
        return (scalar, scalar)
    (i,) = [j for j, (_, op) in enumerate(page) if "vptest" in op]
    vec = next(
        pc
        for pc, op in reversed(page[:i])
        if re.match(r"^vmov\w+ xmm\w+,XMMWORD PTR \[(?!rsp|rip)", op)
    )
    return (scalar if arm == "Repeat" else vec, vec)


def keep(summary):
    return {k: v for k, v in summary.items() if k != "code"}


def routes(page, arm, first):
    """Classify one iteration by writes, stopping at either eligibility site."""
    steps, flow = cfg(page)
    start, back = entries(page, arm)
    head = start if first else back
    tested = arm == "Vector" or (arm == "Repeat" and not first)
    queue = deque([(head, (0, 0, 0, 0), ())])
    seen = set()
    found = {}
    while queue:
        pc, counts, path = queue.popleft()
        if path and pc in (start, back):
            x, y, q, action = counts
            if y == 0 and action == 0:
                if (x, q) == (8, 0):
                    name = "ordinary"
                elif tested and (x, q) == (0, 1):
                    name = "packed"
                else:
                    raise ValueError((arm, "unrecognised completion", counts))
                assert pc == back
            else:
                assert pc == start and x < 8 and not q
                if (y, action) == (4, 2):
                    # len>128 implies positive (len-65)>>6. The zero
                    # branch is a redundant guard on the continuation.
                    continue
                assert (y, action) == (4, 0) or (action == 2 and y in (6, 8, 10, 12)), counts
                name = f"exit{x}/{(y - 4) // 2}"
            val = summarize(steps, path)
            assert not val["calls"]
            assert sum("vptest" in op for op in val["code"]) == int(tested)
            assert sum("vpshufb" in op for op in val["code"]) == q
            if name not in found:
                found[name] = val
            continue
        if (pc, counts) in seen or len(path) > 250:
            continue
        seen.add((pc, counts))
        op = steps[pc]
        if op.startswith("call"):
            continue
        change = (
            out(op, "X"),
            out(op, "Y"),
            bool(re.match(r"^v(movq|pextrq) QWORD PTR \[(?!rsp)", op)),
            bool(re.match(r"^mov WORD PTR \[(?!rsp)", op)),
        )
        v = tuple(a + int(b) for a, b in zip(counts, change))
        if any(a > b for a, b in zip(v, (8, 12, 1, 2))):
            continue
        for nxt in flow.get(pc, ()):
            queue.append((nxt, v, path + (pc,)))
    want = {"ordinary"} | {f"exit{i}/{k}" for i in range(8) for k in range(5)}
    if tested:
        want.add("packed")
    assert set(found) == want, (arm, first, set(found) ^ want)
    # A paired 128-byte copy is the recurring extension above four
    # lines. A single line can bypass the paired loop setup.
    slope = set()
    for i in range(8):

        def extra(k):
            return found[f"exit{i}/{k}"]["ops"]

        assert extra(4) > extra(2)
        slope.add(extra(4) - extra(2))
    assert len(slope) == 1
    return found


def inspect(exe, arm):
    symbols = functions(exe)
    page = find(symbols, "settled::group::page")
    calls = [clean(pc, op) for pc, op in page if op.startswith("call")]
    assert len(calls) == 1 and "settled::exact" in calls[0], calls
    anchors = entries(page, arm)
    result = {}
    examples = {}
    for phase, first in zip(BANDS, (True, False)):
        traces = routes(page, arm, first)
        result[phase] = {name: keep(path) for name, path in traces.items()}
        for name, path in traces.items():
            if name in ("ordinary", "packed", "exit0/0", "exit0/1", "exit0/2"):
                examples[phase + "/" + name] = [op.split()[0] for op in path["code"]]
    crc = crc_cycles(find(symbols, "settled::fold::vector_fold::four"))
    for v in crc:
        v["shuffles"] = sum("pshufb" in op for op in v["code"])
        v["swaps"] = sum("bswap" in op for op in v["code"])
        assert v["shuffles"] == 4 and v["swaps"] == 0 and v["multiply"] == 8
    seed = []
    for label, (_, body) in symbols.items():
        if "sq_moment::compute" in label:
            per = products(lines(body))
            assert per
            seed.extend(per)
    assert len(crc) == 3 and seed, (len(crc), len(seed))
    assert all(v["shuffles"] == v["multiply"] / 2 and v["compares"] == v["movemasks"] for v in seed)
    producer = direct_producer.inspect(exe, REF)
    assert digest(exe) == producer["binary"]
    return dict(
        binary=digest(exe),
        anchors=[f"{a:x}" for a in anchors],
        page=[clean(pc, op) for pc, op in page],
        calls=calls,
        paths=result,
        examples=examples,
        crc=[keep(v) for v in crc],
        seeds=[keep(v) for v in seed],
        insertion={k: keep(v) for k, v in producer["paths"].items()},
    )


def compare_to_f13(layout, value):
    for f in ("routes", "producer"):
        old = json.loads((ROOT.parent / f"f13/{f}.json").read_bytes())[layout][REF]
        assert value["binary"] == old["binary"]
        if f == "routes":
            for k in ("crc", "seeds"):
                assert [keep(v) for v in old[k]] == value[k]
            for phase in BANDS:
                for k, v in old["paths"].items():
                    if k == "clip":
                        assert v is None
                        continue
                    key = {"short": "ordinary", "small": "exit0/0"}.get(k, "exit0/" + k[-1])
                    assert keep(v) == value["paths"][phase][key]
        else:
            assert value["insertion"] == {k: keep(v) for k, v in old["paths"].items()}


def collect(arms, layouts):
    records = [
        json.loads(s)
        for k in ("f13-code", "f17-code")
        for s in (HOME / (k + ".out")).read_text().splitlines()
        if s.startswith("{")
    ]
    assert len({v["lock"] for v in records}) == 1
    out = {}
    for layout in layouts:
        out[layout] = {}
        for arm in arms:
            root = (direct.tree if arm == REF else tree)(arm, "code")
            exe = root / f"target-aot-{layout}/release/sq_driver"
            (entry,) = [v for v in records if v["src"] == root.name and v["layout"] == layout]
            assert entry["flags"] == (FLAGS[layout] + " " + AOT).strip()
            assert not entry["observe"] and entry["rustc"] == RUST
            assert digest(exe) == entry["binary"]
            item = inspect(exe, arm)
            if arm == REF:
                compare_to_f13(layout, item)
            out[layout][arm] = item
    return out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=ALL, default=ALL)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    print(json.dumps(collect(a.arm, a.layout), sort_keys=True))
