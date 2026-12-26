"""F23. Count all successful compiled page transitions for an uninstrumented build."""

from __future__ import annotations

import argparse
import json
import re

import batch_routes
from codegen import functions
from lab import FLAGS, HOME, RUST, digest
from machine import find
from page_routes import effect, identify
from page_trial import MODES, REF, ROOT, tree
from routes import cfg, clean, summarize
from stage import AOT


def inspect_page(f, layout, arm):
    ops, flow = cfg(f)
    # cfg normally iterates instruction pairs. A terminal jump
    # at the end of this symbol can return to the shared epilogue.
    pc, op = f[-1]
    if op.startswith("jmp "):
        end = int(op.split()[1], 16)
        assert end in ops
        flow[pc] = [end]
    site, repeat = batch_routes.entries(f, REF)
    assert repeat == site
    (ret,) = [pc for pc, op in f if op == "ret"]
    (exact,) = [pc for pc, op in f if op.startswith("call") and "settled::exact" in op]
    # Map each post-group raw.len >= 16 check to the successor
    # that indicates there is a complete group. Two checks refer
    # to the same value when leaving a window at a LONG.
    checks = {}
    for i, (pc, op) in enumerate(f[:-1]):
        if pc < site or not re.fullmatch(r"cmp rdx,0x(f|10)", op):
            continue
        # LB64 can restore the mark pointer between compare and
        # branch. MOV and the padding inserted for J preserve flags.
        t = i + 1
        while f[t][1].startswith("mov ") or "nop" in f[t][1]:
            t += 1
        test, j = f[t]
        assert len(flow[test]) == 2
        code = j.split()[0]
        assert code in (("ja", "jbe") if op.endswith("0xf") else ("jae", "jb"))
        checks[test] = flow[test][int(code in ("jb", "jbe"))]
    assert len(checks) == 3, checks

    def success(path):
        # Last write of the Option discriminant or the fallible call.
        return (
            next(
                (
                    ops[p]
                    for p in reversed(path)
                    if ops[p] in ("mov eax,0x1", "xor eax,eax") or p == exact
                ),
                "",
            )
            == "mov eax,0x1"
        )

    paths = {}
    for start in (f[0][0], site):
        todo = [(start, (0, 0, 0), (), ())]
        while todo:
            pc, work, path, raw = todo.pop()
            if pc in (site, ret) and path:
                if pc == ret:
                    if not success(path):
                        continue
                    path = path + (pc,)
                kind = identify(*work)
                if kind is None:
                    continue
                assert (kind == "enter") == (start != site)
                if start == site:
                    assert raw, (kind, path)
                    if len(raw) == 2 and raw[0] != raw[1]:
                        continue
                    if len(raw) > 1 and pc == site:
                        continue  # restart excluded by trace
                    assert len(raw) == (2 if kind.startswith("exit") and pc == ret else 1)
                if pc == site:
                    assert not raw or raw[0]
                    modes = ["again"]
                elif exact not in path:
                    if (
                        not raw
                        or raw[0]
                        or kind.startswith("exit")
                        and not kind.startswith("exit7/")
                    ):
                        continue
                    modes = ["empty"]
                elif not raw:
                    # One combined entry predicate bypasses both loops.
                    modes = ["guard", "short"]
                else:
                    modes = ["guard" if raw[0] else "short"]
                v = summarize(ops, path)
                assert len(v["calls"]) == int(exact in path)
                for mode in modes:
                    key = f"{kind}/{mode}"
                    assert key not in paths, (key, paths[key]["pcs"], [f"{x:x}" for x in path])
                    paths[key] = dict(
                        ops=v["ops"],
                        stack=v["stack"],
                        branches=v["branches"],
                        pcs=[f"{x:x}" for x in path],
                    )
                continue
            nw = tuple(a + int(b) for a, b in zip(work, effect(ops[pc]), strict=True))
            if nw[1] > 12:
                continue
            assert len(path) < 300
            for nxt in flow.get(pc, ()):
                more = raw + ((nxt == checks[pc],) if pc in checks else ())
                todo.append((nxt, nw, path + (pc,), more))
    expected = json.loads((ROOT.parent / "f21/routes-train.json").read_bytes())[layout]["paths"]
    assert paths.keys() == expected.keys(), paths.keys() ^ expected.keys()
    return dict(
        arm=arm,
        layout=layout,
        page=[clean(pc, op) for pc, op in f],
        anchor=f"{site:x}",
        paths=paths,
    )


def match(arm, layout):
    root = tree(arm, "code")
    exe = root / f"target-aot-{layout}/release/sq_driver"
    entries = [
        json.loads(x) for x in (HOME / "f23-code.out").read_text().splitlines() if x.startswith("{")
    ]
    (v,) = [x for x in entries if x["layout"] == layout and x["src"] == root.name]
    assert v["flags"] == (FLAGS[layout] + " " + AOT).strip()
    assert v["rustc"] == RUST and not v["observe"] and v["binary"] == digest(exe)
    return exe


def relocate(f):
    labels = {pc: i for i, (pc, _) in enumerate(f)}
    result = []
    for pc, op in f:
        op = clean(pc, op).split(" ", 1)[1]
        if op.startswith("j"):
            j, t = op.split()
            op = j + " " + str(labels[int(t, 16)])
        op = re.sub(r"^call [0-9a-f]+ <", "call <", op)
        op = re.sub(r"rip[+-]0x[0-9a-f]+", "rip", op)
        result.append(op)
    return result


def analyze(layout, arm, control):
    import handoff_emit
    from routes import crc_cycles
    from tile_routes import prior

    exe = match(arm, layout)
    syms = functions(exe)
    result = inspect_page(find(syms, "settled::group::page"), layout, arm)
    result["binary"] = digest(exe)
    ref = relocate(find(control, "settled::exact"))
    exact = relocate(find(syms, "settled::exact"))
    assert ref == exact, (layout, arm, len(ref), len(exact))
    result["exact"] = exact
    extra = batch_routes.inspect(exe, REF)
    for name, details in extra["paths"]["first"].items():
        observed = result["paths"][name + "/again"]
        assert all(observed[k] == details[k] for k in ("ops", "stack", "branches")), name
    assert extra["binary"] == result["binary"]
    result["other"] = {k: extra[k] for k in ("crc", "insertion", "seeds")}
    e = handoff_emit.paths(find(syms, "settled::emit"), syms, REF)
    (stock,) = crc_cycles(find(syms, "crc::update_with"))
    assert stock["multiply"] == 8 and stock["ops"] == 27
    result["emit"] = dict(stock=stock, **e)
    old = prior(find(syms, "settled::fold::vector_fold::four"))
    past = json.loads((ROOT.parent / "f18/routes.json").read_bytes())[layout]["reference"]
    assert all(old[k] == past[k] for k in ("arcs", "previous", "tail"))
    result["marked"] = {k: old[k] for k in ("arcs", "previous", "tail")}
    return result


def collect(arms, layouts):
    import batch
    import handoff_routes

    result = {}
    for l in layouts:
        exe = handoff_routes.match(batch.tree(REF, "code"), l)
        assert digest(exe) == handoff_routes.control(l)["binary"]
        control = functions(exe)
        result[l] = {k: analyze(l, k, control) for k in arms}
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=list(MODES))
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    print(json.dumps(collect(a.arm, a.layout), sort_keys=True))
