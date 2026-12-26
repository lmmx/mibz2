"""F21b. Complete external page records for Offset, including entries and suffix edges."""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter

from batch_screen import cost
from handoff import REF
from lab import FLAGS
from page_bounds import ROOT
from routes import cfg, out, summarize


def parse(data):
    return [(int(row.split()[0], 16), row.split(" ", 1)[1]) for row in data]


def effect(op):
    return out(op, "X"), out(op, "Y"), bool(re.match(r"^mov WORD PTR \[(?!rsp)", op))


def identify(x, y, action):
    if (x, y, action) == (0, 0, 0):
        return "enter"
    if (x, y, action) == (8, 0, 0):
        return "ordinary"
    if (y, action) == (4, 2):
        # No real length >128 has a zero-line continuation.
        return None
    assert 0 <= x < 8 and ((y, action) == (4, 0) or (y in (6, 8, 10, 12) and action == 2)), (
        x,
        y,
        action,
    )
    return f"exit{x}/{(y - 4) // 2}"


def extract(shape, guard="cmp rcx,QWORD PTR [rsp+0x48]"):
    f = parse(shape["page"])
    (site,) = set(int(x, 16) for x in shape["anchors"])
    ops, flow = cfg(f)
    # Re-entry requires both at least 16 tape bytes and the full
    # output guard. The initial check enters the latter directly.
    (test,) = [
        pc
        for i, (pc, op) in enumerate(f)
        if op == guard and f[i + 1][1].startswith("jb ")
    ]
    assert test < site
    (valid,) = [pc for pc, op in f if op == "mov eax,0x1"]
    (exact,) = [pc for pc, op in f if op.startswith("call") and "settled::exact" in op]
    (ret,) = [pc for pc, op in f if op == "ret"]
    paths = {}
    for start in (f[0][0], site):
        todo = [(start, (0, 0, 0), ())]
        while todo:
            pc, work, path = todo.pop()
            if pc in (site, ret) and path:
                if pc == ret:
                    if valid not in path:  # refusal path
                        continue
                    path = path + (pc,)
                    mode = "empty" if exact not in path else "guard" if test in path else "short"
                else:
                    mode = "again"
                label = identify(*work)
                if label is None or (label == "enter" and mode == "empty"):
                    continue
                assert (label == "enter") == (start != site)
                if label.startswith("exit") and mode == "empty" and not label.startswith("exit7/"):
                    continue
                if label == "ordinary":
                    assert test not in path
                if label != "ordinary" and mode == "again":
                    assert test in path
                key = label + "/" + mode
                assert key not in paths, (key, work)
                v = summarize(ops, path)
                assert len(v["calls"]) == int(mode in ("short", "guard"))
                paths[key] = dict(
                    ops=v["ops"],
                    stack=v["stack"],
                    branches=v["branches"],
                    pcs=[f"{pc:x}" for pc in path],
                )
                continue
            nw = tuple(a + int(b) for a, b in zip(work, effect(ops[pc]), strict=True))
            if nw[1] > 12:
                continue
            assert len(path) < 300
            for nxt in flow.get(pc, ()):
                todo.append((nxt, nw, path + (pc,)))
    # The existing continuing prices must be reproduced exactly.
    for name, detail in shape["paths"]["first"].items():
        x = paths[name + "/again"]
        assert all(x[k] == detail[k] for k in ("ops", "stack", "branches"))
    return paths


def path_cost(paths, key, field="ops"):
    kind, mode = key.rsplit("/", 1)
    if key in paths:
        return paths[key][field]
    prefix, num = kind.split("/")
    n = int(num)
    assert n > 4

    def get(i):
        return paths[f"{prefix}/{i}/{mode}"][field]

    slope = get(4) - get(2)
    assert slope >= 0
    base = 4 - n % 2
    return get(base) + slope * ((n - base) // 2)


def study(split, l, shape):
    paths = extract(shape)
    data = json.loads((ROOT / f"f21/mix-{split}.json").read_bytes())
    counts = data["counts"]
    exposure = Counter()
    correction = Counter()
    classes = Counter()
    for key, n in counts.items():
        if n == 0:
            continue
        kind, mode = key.rsplit("/", 1)
        x = path_cost(paths, key)
        former = 0 if kind == "enter" else cost(shape["paths"]["first"], kind)
        assert kind == "enter" or former == path_cost(paths, kind + "/again")
        category = (
            "enter"
            if kind == "enter"
            else "ordinary"
            if kind == "ordinary"
            else "head"
            if kind.endswith("/0")
            else "extension"
        )
        correction[f"{category}/{mode}"] += (x - former) * n
        classes[category] += n * x
        exposure.update(
            total=n * x,
            old=n * former,
            delta=n * (x - former),
            stack=n * path_cost(paths, key, "stack"),
            branches=n * path_cost(paths, key, "branches"),
        )
    assert exposure["total"] == sum(classes.values()) == exposure["old"] + exposure["delta"]
    assert exposure["delta"] == sum(correction.values())
    (f17,) = [
        entry
        for entry in json.loads((ROOT / "f17/decision.json").read_bytes())["cells"]
        if entry["arm"] == REF and entry["layout"] == l and entry["split"] == split
    ]
    assert exposure["old"] == f17["group_counts"]["observed"]
    return dict(
        binary=shape["binary"], classes=classes, convention=exposure, change=correction, paths=paths
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--split", choices=("train", "held"), default="train")
    a = p.parse_args()
    reference = json.loads((ROOT / "f17/routes.json").read_bytes())
    result = {l: study(a.split, l, reference[l][REF]) for l in FLAGS}
    print(json.dumps(result, sort_keys=True))
