"""F32. Verify compiled paths outside the editor and retain exact instruction anchors."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
from functools import cache

from codegen import functions
from lab import FLAGS, HOME, RUST, digest
from machine import lines
from reuse_trial import MODES, REF, ROOT, tree
from routes import clean
from stage import AOT
from tail_lowering import match as prior


def match(arm, l):
    if arm == REF:
        return prior(arm, l)
    src = tree(arm, "code")
    exe = src / f"target-aot-{l}/release/sq_driver"
    entries = [
        json.loads(s) for s in (HOME / "f32-code.out").read_text().splitlines() if s.startswith("{")
    ]
    (record,) = [r for r in entries if r["src"] == src.name and r["layout"] == l]
    assert not record["observe"] and record["binary"] == digest(exe)
    assert record["flags"] == (FLAGS[l] + " " + AOT).strip() and record["rustc"] == RUST
    assert record["lock"] == digest(src / "Cargo.lock")
    return exe


def chunks(symbols):
    def relevant(s):
        return any(
            k in s
            for k in (
                "open::interval_rle::",
                "open::sq_",
                "open::out_tail_tour::program::",
                "open::endpoint::out_scratch_flat::",
                ">::induced_out_scratch_flat_with",
                "crc::update_with",
            )
        ) or s.endswith("Vec<u8>>::append_elements")

    return {s: body for s, (_, body) in symbols.items() if relevant(s)}


def code(body):
    f = lines(body)
    while f[-1][1] == "int3":
        f.pop()
    return f


def relative(f):
    pcs = {pc: i for i, (pc, _) in enumerate(f)}
    data = []
    for pc, op in f:
        if re.match(r"^j[a-z]+ [0-9a-f]+(?: |$)", op):
            name, addr, *rest = op.split()
            dst = int(addr, 16)
            if dst in pcs:
                op = f"{name} {pcs[dst]}"
            else:
                assert rest
                op = f"{name} " + " ".join(rest)
        op = re.sub(r"^(call) [0-9a-f]+ <", r"\1 <", op)
        if " #" in op:
            cmd, sym = op.split(" #", 1)
            if cmd.startswith(("call", "jmp")):
                cmd += " " + sym.strip().split(maxsplit=1)[-1]
            op = cmd
        op = re.sub(r"rip[+-]0x[0-9a-f]+", "rip", op)
        data.append(op)
    return data


def listing(f):
    return "\n".join(clean(pc, op) for pc, op in f) + "\n"


def hashcode(listing):
    return hashlib.sha256(("\n".join(listing) + "\n").encode()).hexdigest()


@cache
def reference(l):
    exe = match(REF, l)
    funcs = chunks(functions(exe))
    return {s: code(body) for s, body in funcs.items()}


def compare(arm, l, strict):
    ref = reference(l)
    exe = match(arm, l)
    fresh = chunks(functions(exe))
    assert ref.keys() == fresh.keys(), (ref.keys() - fresh.keys(), fresh.keys() - ref.keys())
    receipt = {}
    for name in sorted(fresh):
        a = ref[name]
        b = code(fresh[name])
        x = relative(a)
        y = relative(b)
        entry = dict(parent=len(x), current=len(y), sha=hashcode(y), same=x == y)
        if name.endswith("interval_rle::edited_length"):
            for tag, v in [(arm, b), (REF, a)]:
                file = HOME / f"f32-{tag}-{l}-edit.asm"
                if file.is_file():
                    assert file.read_text() == listing(v)
                else:
                    file.write_text(listing(v))
            entry["before"] = hashcode(x)
            assert x != y
        elif x != y:
            print(
                arm,
                l,
                name,
                len(x),
                len(y),
                next(((i, u, v) for i, (u, v) in enumerate(zip(x, y)) if u != v), None),
                flush=True,
            )
        receipt[name] = entry
    total = sum(v["same"] for v in receipt.values())
    needs = (
        "Program>::capture",
        "Program>::record",
        "Program>::emit",
        "settled::prepare",
        "settled::group::page",
        "settled::exact",
        "settled::emit",
        "::compute::<true>",
        "::compute::<false>",
        "::emit_band_range_hits",
        "crc::update_with",
        "::append_elements",
    )
    for k in needs:
        assert sum(name.endswith(k) for name in receipt) == 1, k
    assert any("core::slice::sort" in k for k in receipt)
    print(arm, l, total, len(receipt), flush=True)
    if strict:
        assert total + 1 == len(receipt)
    return dict(
        arm=arm, layout=l, binary=digest(exe), reference=digest(match(REF, l)), symbols=receipt
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    p.add_argument("--strict", action="store_true")
    a = p.parse_args()
    for l in a.layout:
        for arm in a.arm:
            info = compare(arm, l, a.strict)
            (ROOT / f"outside-{arm}-{l}.json").write_text(
                json.dumps(info, sort_keys=True, indent=1) + "\n"
            )
