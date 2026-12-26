"""F26. Successful preparation, spelling, insertion and CRC code paths."""

from __future__ import annotations

import argparse
import json
import re

import batch
import batch_routes
import handoff_emit
import handoff_routes
from codegen import functions
from lab import FLAGS, HOME, RUST, digest
from machine import find
from page_lowering import relocate
from page_routes import extract, parse
from routes import crc_cycles
from stage import AOT
from tail_producer import inspect_prepare
from tail_trial import MODES, REF, ROOT, tree
from tile_routes import prior


def match(arm, l):
    if arm == REF:
        return handoff_routes.match(batch.tree(REF, "code"), l)
    root = tree(arm, "code")
    exe = root / f"target-aot-{l}/release/sq_driver"
    receipts = [
        json.loads(s) for s in (HOME / "f26-code.out").read_text().splitlines() if s.startswith("{")
    ]
    (row,) = [r for r in receipts if r["src"] == root.name and r["layout"] == l]
    assert row["binary"] == digest(exe) and row["rustc"] == RUST and not row["observe"]
    assert row["flags"] == (FLAGS[l] + " " + AOT).strip()
    return exe


def bounds(shape):
    f = parse(shape["page"])
    (site,) = {int(pc, 16) for pc in shape["anchors"]}
    tests = [
        op
        for i, (pc, op) in enumerate(f)
        if pc < site
        and re.fullmatch(r"cmp [a-z0-9]+,QWORD PTR \[rsp\+0x[0-9a-f]+\]", op)
        and f[i + 1][1].startswith("jb ")
    ]
    (guard,) = tests
    return extract(shape, guard)


def outside(syms, layout):
    emit = handoff_emit.paths(find(syms, "settled::emit"), syms, REF)
    (stock,) = crc_cycles(find(syms, "crc::update_with"))
    assert stock["multiply"] == 8 and stock["ops"] == 27
    old = prior(find(syms, "settled::fold::vector_fold::four"))
    prior_crc = json.loads((ROOT.parent / "f18/routes.json").read_bytes())[layout]["reference"]
    fields = ("arcs", "previous", "tail")
    assert all(old[k] == prior_crc[k] for k in fields)
    return dict(emit=dict(stock=stock, **emit), marked={k: old[k] for k in fields})


def analyze(layout, arm, control):
    exe = match(arm, layout)
    syms = control if arm == REF else functions(exe)
    shape = handoff_routes.control(layout) if arm == REF else batch_routes.inspect(exe, REF)
    assert shape["binary"] == digest(exe)
    result = bounds(shape)
    original = json.loads((ROOT.parent / "f21/routes-train.json").read_bytes())[layout]["paths"]
    assert original.keys() == result.keys()
    if arm == REF:
        assert result == original
    exact = relocate(find(syms, "settled::exact"))
    ref = relocate(find(control, "settled::exact"))
    assert exact == ref, (layout, arm, len(exact), len(ref))
    setup = inspect_prepare(find(syms, "settled::prepare"))
    return dict(
        layout=layout,
        arm=arm,
        binary=digest(exe),
        exact=exact,
        setup=setup,
        paths=result,
        page=shape["page"],
        other={k: shape[k] for k in ("crc", "seeds", "insertion")},
        **outside(syms, layout),
    )


def collect(arms, layouts):
    out = {}
    for l in layouts:
        syms = functions(match(REF, l))
        out[l] = {arm: analyze(l, arm, syms) for arm in arms}
    return out


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    all0 = [REF, *MODES]
    p.add_argument("--arm", nargs="+", choices=all0, default=all0)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    print(json.dumps(collect(a.arm, a.layout), sort_keys=True))
