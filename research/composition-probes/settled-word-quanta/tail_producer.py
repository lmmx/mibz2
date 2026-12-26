"""F26. Split successful prepare work by reservation, record and loop exit."""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter

from lab import FLAGS
from page_bounds import records
from routes import cfg, clean, summarize


def fixture(split, layout):
    c = Counter()
    for t, r in records(split, layout):
        # The final layout appends exactly the original LONGs then
        # every edit, retaining an unused record per short redirect.
        width = t.widths
        raw = width[: t.original]
        raw = raw[raw > 16]
        edit = width[t.original :]
        z = Counter(entry=1)
        z["hole"] = int((edit <= 16).sum())
        z["retained"] = int((raw > 128).sum())
        z["new"] = int((edit > 128).sum())
        z["small"] = int(((raw > 16) & (raw <= 128)).sum() + ((edit > 16) & (edit <= 128)).sum())
        assert z["hole"] == r["unused_heads"]
        assert z["retained"] == r["retained_seed"]
        assert z["retained"] + z["new"] == r["final_words"]
        assert z["small"] + r["final_words"] == r["made_heads"]
        last = edit[-1] if edit.size else raw[-1]
        kind = (
            "hole" if last <= 16 else "small" if last <= 128 else "new" if edit.size else "retained"
        )
        assert z[kind] > 0
        z[kind] -= 1
        z[kind + "_end"] += 1
        c.update(z)
    return c


def inspect_prepare(f):
    ops, flow = cfg(f)
    pc, op = f[-1]
    if op.startswith("jmp ") and int(op.split()[1], 16) in ops:
        flow[pc] = [int(op.split()[1], 16)]
    # The width can also be zero-extended first, when needed as data.
    (site,) = [
        pc for pc, op in f if re.fullmatch(r"cmp (?:BYTE PTR \[.*\]|[er][a-z0-9]+),0xff", op)
    ]
    (ret,) = [pc for pc, op in f if op == "ret"]
    (success,) = [pc for pc, op in f if op in ("mov al,0x1", "mov eax,0x1")]
    (check,) = [i for i, (pc, op) in enumerate(f) if re.fullmatch(r"cmp [a-z0-9]+,0x(80|81)", op)]
    i = check + 1
    while "nop" in f[i][1] or f[i][1].startswith(("mov ", "lea ")):
        i += 1
    test, j = f[i]
    assert j.split()[0] in ("ja", "jbe", "jb", "jae"), (test, j)
    lo = flow[test][int(j.split()[0] in ("ja", "jae"))]
    grow = []
    for i, (pc, op) in enumerate(f):
        if "finish_grow" in op:
            preceding = [s for _, s in f[i - 9 : i]]
            if any(re.fullmatch(r"mov r9d,0x(82|88)", s) for s in preceding):
                name = "head"
            else:
                assert "mov r9d,0x1" in preceding, preceding
                name = "tape"
            grow.append((pc, name))
    assert len(grow) == 2 and {s for _, s in grow} == {"head", "tape"}
    paths = {}
    for start in (f[0][0], site):
        todo = [(start, ())]
        while todo:
            pc, path = todo.pop()
            if pc in (ret, site) and path:
                if pc == ret:
                    if success not in path or start != site:
                        continue
                    path = path + (ret,)
                if start != site:
                    # A nonempty PAD always calls the fill routine.
                    if not any(
                        "memset" in ops[x] or ops[x].startswith("call QWORD PTR [rip") for x in path
                    ):
                        continue
                    kinds = sorted(v for a, v in grow if a in path)
                    name = "entry_" + ("_".join(kinds) or "reuse")
                    calls = 1 + len(kinds)
                else:
                    calls = 0
                    if test not in path:
                        name = "hole"
                    elif path[path.index(test) + 1] == lo:
                        name = "small"
                    elif any("sq_moment::compute" in ops[x] for x in path):
                        name = "new"
                        calls = 1
                    else:
                        name = "retained"
                    if pc == ret:
                        name += "_end"
                q = summarize(ops, path)
                assert len(q["calls"]) == calls, (name, q["calls"])
                assert name not in paths, (name, paths[name]["pcs"], [f"{x:x}" for x in path])
                paths[name] = dict(
                    ops=q["ops"],
                    stack=q["stack"],
                    branches=q["branches"],
                    calls=calls,
                    pcs=[f"{x:x}" for x in path],
                )
                continue
            if pc in path:
                continue
            op = ops[pc]
            if any(sym in op for sym in ("grow_one", "do_reserve_and_handle", "slice_index_fail")):
                continue
            for nxt in flow.get(pc, ()):
                todo.append((nxt, path + (pc,)))
    assert len(paths) == 12, paths.keys()
    return dict(site=f"{site:x}", paths=paths, body=[clean(pc, op) for pc, op in f])


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    a = p.parse_args()
    out = {}
    for split in ("train", "held"):
        z = [fixture(split, l) for l in a.layout]
        assert all(s == z[0] for s in z)
        out[split] = z[0]
    print(json.dumps(out, sort_keys=True, indent=2))
