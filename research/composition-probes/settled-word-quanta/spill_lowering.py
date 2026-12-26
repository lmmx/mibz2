"""F29. Recheck the sealed path, code order, prior page arcs and short preparation."""

from __future__ import annotations

import argparse
import json
import re

import batch_routes
from codegen import functions
from lab import FLAGS, HOME, RUST, digest
from machine import find
from page_lowering import relocate
from page_routes import parse
from routes import clean
from spill_trial import MODES, REF, ROOT, tree
from stage import AOT
from tail_lowering import bounds, outside
from tail_lowering import match as old
from tail_producer import inspect_prepare


def match(arm, l):
    if arm == REF:
        return old(arm, l)
    src = tree(arm, "code")
    path = src / f"target-aot-{l}/release/sq_driver"
    files = [
        json.loads(s) for s in (HOME / "f29-code.out").read_text().splitlines() if s.startswith("{")
    ]
    (q,) = [r for r in files if r["src"] == src.name and r["layout"] == l]
    assert not q["observe"] and q["rustc"] == RUST and q["binary"] == digest(path)
    assert q["flags"] == (FLAGS[l] + " " + AOT).strip()
    return path


def temporary(summary):
    # This proof records the concrete instructions, the offsets relative
    # to the temporary and the producer index of each subsequently read
    # byte. Fail closed on a different lowering.
    f = dict(parse(summary["body"]))
    evidence = {}
    for key in ("hole", "hole_end"):
        pcs = [int(pc, 16) for pc in summary["paths"][key]["pcs"]]
        vec = [f[x] for x in pcs if f[x].startswith("vmov")]
        source = [op for op in vec if re.fullmatch(r"vmovups xmm0,XMMWORD PTR \[r12\]", op)]
        assert len(source) == 1, vec
        assert list(f.values()).count("lea r13,[rsp+0xd0]") == 1
        assert "vxorps xmm4,xmm4,xmm4" in f.values()
        assert "vmovaps XMMWORD PTR [rsp+0xc0],xmm0" in vec
        writes = []
        reads = []
        destinations = []
        cold = 0
        for op in vec:
            m = re.fullmatch(r"vmovups YMMWORD PTR \[r13\+0x([0-9a-f]+)\],ymm4", op)
            if m:
                writes.append((16 + int(m[1], 16), 32))
            elif op == "vmovaps XMMWORD PTR [rsp+0xc0],xmm0":
                writes.append((0, 16))
            elif m := re.fullmatch(r"vmovups ymm([0-3]),YMMWORD PTR \[rsp\+0x([0-9a-f]+)\]", op):
                assert len(writes) == 5 and int(m[1]) == len(reads)
                reads.append((int(m[2], 16) - 192, 32))
            elif m := re.fullmatch(
                r"vmovups YMMWORD PTR \[rax\+rcx\*1(?:\+0x([0-9a-f]+))?\],ymm([0-3])", op
            ):
                assert len(reads) == 4 and len(destinations) + int(m[2]) == 3
                destinations.append(int(m[1] or "0", 16))
            else:
                assert op in source
                cold += 16
        assert cold == 16 and destinations == [96, 64, 32, 0]
        last = [-1] * 128
        for i, (start, n) in enumerate(writes):
            assert 0 <= start <= 128 - n
            last[start : start + n] = [i] * n
        assert -1 not in last and len(writes) == 5
        assert reads == [(i, 32) for i in range(0, 128, 32)]
        multi = sum(len(set(last[a : a + n])) > 1 for a, n in reads)
        evidence[key] = dict(
            write=sum(n for _, n in writes),
            read=sum(n for _, n in reads),
            multi=multi,
            stores=writes,
            loads=reads,
            vector=vec,
        )
    return evidence


def symbol(syms, name):
    # objdump -d places the alignment traps after the ELF function
    # in this text chunk. The exact section-slice witness omits them.
    f = find(syms, name)
    while f[-1][1] == "int3":
        f.pop()
    return f


def same(syms, control, name):
    a, b = [relocate(symbol(s, name)) for s in (syms, control)]
    return a == b


def analyze(l, arm, control):
    exe = match(arm, l)
    syms = functions(exe)
    shape = batch_routes.inspect(exe, REF)
    assert shape["binary"] == digest(exe)
    result = bounds(shape)
    orig = json.loads((ROOT.parent / "f21/routes-train.json").read_bytes())[l]["paths"]
    assert result.keys() == orig.keys()
    symbols = [
        "settled::group::page",
        "settled::exact",
        "Program::record",
        "interval_rle::edited_length",
    ]
    equal = {k: same(syms, control, k) for k in symbols}
    assert equal["settled::exact"] and equal["Program::record"], equal
    assert equal["interval_rle::edited_length"] == (arm == "Heads1024"), equal
    setup = inspect_prepare(find(syms, "settled::prepare"))
    parent = inspect_prepare(find(control, "settled::prepare"))
    anchor = json.loads((ROOT.parent / "f26/control.json").read_bytes())[l][REF]["setup"]
    assert parent == anchor
    stack = temporary(setup)
    assert all(v["multi"] == 4 and v["read"] == 128 and v["write"] == 144 for v in stack.values())
    for sym in ("Program::capture", "interval_rle::edited_length"):
        name = "capture" if sym.endswith("capture") else "edit"
        for tag, s in [(arm, syms), (REF, control)]:
            text = "\n".join(clean(pc, op) for pc, op in symbol(s, sym)) + "\n"
            path = HOME / f"f29-{tag}-{l}-{name}.asm"
            if path.exists():
                assert text == path.read_text()
            else:
                path.write_text(text)
    return dict(
        layout=l,
        arm=arm,
        binary=digest(exe),
        same=equal,
        setup=setup,
        temporary=stack,
        paths=result,
        page=shape["page"],
        other={k: shape[k] for k in ("crc", "seeds", "insertion")},
        **outside(syms, l),
    )


def collect(arms, layouts):
    result = {}
    for l in layouts:
        control = functions(match(REF, l))
        result[l] = {arm: analyze(l, arm, control) for arm in arms}
    return result


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    print(json.dumps(collect(a.arm, a.layout), sort_keys=True))
