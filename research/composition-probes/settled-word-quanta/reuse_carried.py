"""F32. Carried previous-key path, including the two out-of-line operations."""

from __future__ import annotations

import re

from lab import read
from machine import lines
from reuse_outer import match
from routes import cfg
from spill_capture import one, summary, ways


def helper(exe, op, resize):
    # Re-read the callee from the same binary. The path may call a
    # library fill or copy. Exclude every reserve and growth path.
    addr = int(op.split()[1], 16)
    name = "resize" if resize else "append_elements"
    lib = "memset" if resize else "memcpy"
    assert op.endswith(f"Vec<u8>>::{name}>")
    asm = read(
        "objdump",
        "-dC",
        "-M",
        "intel",
        "--no-show-raw-insn",
        f"--start-address={addr}",
        f"--stop-address={addr + 512}",
        exe,
    )
    f = lines(asm.split(f"{addr:016x} <", 1)[1].split("\n\n", 1)[0])
    assert f[0][0] == addr
    ret = one(f, "ret")
    steps = dict(f)
    found = {}
    for _, p in ways(f, addr, (ret,), (lib,)):
        call = [steps[i] for i in p if steps[i].startswith("call ")]
        assert all(lib + "@" in v for v in call)
        assert len(call) <= 1
        store = any(steps[i].startswith("mov BYTE PTR [") for i in p)
        if resize:
            assert not call or store
            k = "many" if call else "one" if store else "zero"
        else:
            assert not store
            k = "copy" if call else "skip"
        assert k not in found
        found[k] = summary(steps, p + (ret,))
    assert len(found) == (3 if resize else 2)
    return found


def carried(f, a, arm, l, upper):
    g = [(pc, op) for pc, op in f if a["start"] <= pc < a["failure"]]
    ops, flow = cfg(g)
    source = a["site"]
    clear = a["clear"]
    tail = a["tail"]
    leave = a["leave"]
    second = a["leave_alias"]
    head = {}
    for _, p in ways(g, a["start"], (source,)):
        head.setdefault("start", []).append(p)
    more = {}
    for end, p in ways(g, source, (clear, second, tail)):
        if end == second:
            assert a["store0"] in p and a["push0"] in p
            more.setdefault("alias", []).append(p + (second,))
            continue
        if end != clear:
            continue
        assert a["store0"] not in p
        v = [ops[i] for i in p]
        assert any(o.endswith(",0xff") for o in v)
        if any(re.fullmatch("mov [ac]l,0x1", o) for o in v):
            continue
        # A carried letter can also be spilled at [rsp+0xb8].
        wide = any(o.endswith("+0xb8]") and "rsp+" not in o for o in v)
        head.setdefault("wide" if wide else "short", []).append(p + (clear,))
    for _, p in ways(g, tail, (leave,), ("append_elements", "memcpy")):
        assert a["push1"] in p and a["store1"] in p
        long = a["wide"] in p
        calls = [ops[i] for i in p if ops[i].startswith("call ")]
        assert len(calls) == 2 and long == ("append_elements" in calls[-1])
        head.setdefault("long" if long else "normal", []).append(p + (leave,))
    assert set(head) == {"start", "short", "wide", "normal", "long"} and set(more) == {"alias"}
    normal = upper(ops, head)
    new = upper(ops, more)
    middle = [(pc, op) for pc, op in g if clear <= pc <= tail]
    (latch,) = [
        pc for pc, op in middle if op.startswith("jne ") and clear < int(op.split()[1], 16) < pc
    ]
    hit = flow[latch][0]
    resize = one(middle, r"call [a-f0-9]+ .*Vec<u8>>::resize>")
    gap = a["gap"]
    a.update(hit=hit, latch=latch, resize=resize)
    assert hit < gap < resize < latch
    exe = match(arm, l)
    helpers = helper(exe, ops[gap], False) | helper(exe, ops[resize], True)
    inner = {}
    for end, p in ways(middle, clear, (hit, tail)):
        if end == hit:
            inner.setdefault("row", []).append(p[1:])
    for end, p in ways(middle, hit, (latch, tail), ("append_elements", ">::resize>")):
        if end == tail:
            assert not any(ops[i].startswith("call") for i in p)
            inner.setdefault("more", []).append(p)
        else:
            assert gap in p and resize in p
            if "mov cl,0x1" in (ops[i] for i in p):
                continue
            inner.setdefault("iteration", []).append(p + (latch,))
    for _, p in ways(middle, flow[latch][1], (tail,)):
        inner.setdefault("last", []).append(p)
    assert set(inner) == {"row", "more", "last", "iteration"}
    normal.update(upper(ops, inner))
    visit = normal.pop("iteration")
    for before in ("copy", "skip"):
        for kind in ("zero", "one", "many"):
            normal[before + "-" + kind] = dict(
                ops=visit["ops"] + helpers[before]["ops"] + helpers[kind]["ops"],
                body=visit["ops"],
                append=helpers[before]["ops"],
                resize=helpers[kind]["ops"],
            )
    return normal, new, dict(visit=visit, **helpers)
