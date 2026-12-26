"""F35. Enumerate unobserved page routes, including final medium-word lookahead."""

from __future__ import annotations

import argparse
import json
import re
from collections import Counter

from follow_outer import path
from follow_trial import MODES, ROOT
from lab import FLAGS
from page_routes import effect, identify, parse, path_cost
from routes import cfg, summarize


def code(arm, l, item):
    return parse(path(arm, l, item).read_text().splitlines())


def points(f):
    tests = [i for i, (pc, op) in enumerate(f) if re.fullmatch(r"cmp [a-z0-9]+,0x21ff", op)]
    assert len(tests) == 8, tests
    first = tests[0]
    starts = {
        int(op.split()[1], 16) for _, op in f[first:] if re.fullmatch(r"j[a-z]+ [0-9a-f]+", op)
    }
    (site,) = [pc for pc, _ in f[first - 5 : first] if pc in starts]
    (test,) = [
        pc
        for i, (pc, op) in enumerate(f)
        if pc < site
        and re.fullmatch(r"cmp [a-z0-9]+,QWORD PTR \[rsp\+0x[0-9a-f]+\]", op)
        and f[i + 1][1].startswith("jb ")
    ]
    (valid,) = [pc for pc, op in f if op == "mov eax,0x1"]
    (exact,) = [pc for pc, op in f if op.startswith("call") and "settled::exact" in op]
    (ret,) = [pc for pc, op in f if op == "ret"]
    return site, test, valid, exact, ret


def empty_probe(f, arm):
    at = []
    for i, (pc, op) in enumerate(f):
        if re.fullmatch(r"cmp [a-z0-9]+,0x2", op):
            for u, b in f[i + 1 : i + 6]:
                if b.startswith(("jb ", "jae ")):
                    at.append((u, b.startswith("jb ")))
                    break
                if b.startswith(("cmp ", "test ")):
                    break
    assert len(at) == 1, (arm, at)
    return at[0]


def routes(arm, l):
    f = code(arm, l, "page")
    steps, flow = cfg(f)
    site, test, valid, exact, ret = points(f)
    probe, taken = empty_probe(f, arm)
    empty = flow[probe][int(not taken)]
    found = {}
    for start in (f[0][0], site):
        work = [(start, (0, 0, 0), ())]
        while work:
            pc, effects, route = work.pop()
            if route and pc in (site, ret):
                if pc == ret:
                    if valid not in route:
                        continue
                    route = route + (ret,)
                    mode = "empty" if exact not in route else "guard" if test in route else "short"
                else:
                    mode = "again"
                name = identify(*effects)
                if name is None or name == "enter" and mode == "empty":
                    continue
                assert (name == "enter") == (start != site)
                if (
                    name.startswith("exit")
                    and mode == "empty"
                    and not (name.startswith("exit7/") or name == "exit6/0")
                ):
                    continue
                if name == "ordinary":
                    assert test not in route
                elif mode == "again":
                    assert test in route
                key = f"{name}/{mode}"
                if probe in route:
                    if route[route.index(probe) + 1] == empty:
                        if mode != "empty" or not name.startswith("exit7/"):
                            continue
                        if name == "exit7/0":
                            key = "missing"
                    elif mode == "empty" and name != "exit7/0" and name != "exit6/0":
                        continue
                assert key not in found, (key, len(route), found[key]["ops"], route)
                info = summarize(steps, route)
                assert len(info["calls"]) == int(mode in ("short", "guard"))
                found[key] = {k: info[k] for k in ("ops", "stack", "branches")}
                found[key]["pcs"] = [f"{pc:x}" for pc in route]
                continue
            q = tuple(a + int(b) for a, b in zip(effects, effect(steps[pc]), strict=True))
            if q[1] > 12:
                continue
            assert len(route) < 300
            for nxt in flow.get(pc, ()):
                work.append((nxt, q, route + (pc,)))
    old = json.loads((ROOT.parent / "f21/routes-train.json").read_bytes())[l]["paths"]
    need = set(old) | {"exit6/0/empty", "missing"}
    assert set(found) == need, (need - set(found), set(found) - need)
    return dict(
        page=path(arm, l, "page").read_text().splitlines(),
        paths=found,
        site=hex(site),
        guard=hex(test),
        boundary=hex(probe),
        no_next=hex(empty),
    )


def charges(paths, mix, boundary):
    c = Counter(mix)
    assert c["exit7/0/empty"] >= boundary
    c["exit7/0/empty"] -= boundary
    c["missing"] = boundary
    result = {}
    for tag, n in c.items():
        if tag == "missing":
            name = "absent"
        elif tag.startswith("exit"):
            name = "wide" if tag.split("/")[1] != "0" else "medium"
        else:
            name = tag.split("/")[0]
        v = result.setdefault(name, Counter())
        v["uses"] += n
        for metric in ("ops", "stack", "branches"):
            if tag == "missing":
                item = paths[tag][metric]
            elif tag == "exit6/0/empty" and tag not in paths:
                item = paths["exit7/0/empty"][metric]
            else:
                item = path_cost(paths, tag, metric)
            v[metric] += n * item
    return result


def bill(arm, l, report, s):
    data = json.loads((ROOT.parent / f"f34/events-{s}.json").read_bytes())
    old = json.loads((ROOT.parent / "f21/routes-train.json").read_bytes())[l]["paths"]
    new = report["paths"]
    legacy = {**old, "missing": old["exit7/0/empty"]}
    opt = data["options"][arm]
    missing = opt["meta"]["boundary"]
    before = charges(legacy, opt["mix"], missing)
    after = charges(new, opt["mix"], missing)
    assert sum(r["ops"] for r in before.values()) == opt["issues"][l]
    assert after["absent"]["uses"] + after["medium"]["uses"] == opt["meta"]["probes"]
    assert after["wide"]["uses"] == opt["stats"]["group_actions"]
    diff = {k: after[k]["ops"] - before[k]["ops"] for k in after}
    delta = sum(diff.values())
    guess = json.loads((ROOT.parent / f"f34/prices-{s}.json").read_bytes())[l][arm]
    return dict(
        control=data["parent"]["issues"][l],
        before=before,
        after=after,
        delta=diff,
        cost=delta,
        proposed=sum(guess["consumer"].values()),
        series=opt["issues"][l] + delta,
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--arm", nargs="+", choices=MODES, default=MODES)
    p.add_argument("--layout", nargs="+", choices=FLAGS, default=list(FLAGS))
    args = p.parse_args()
    for l in args.layout:
        for arm in args.arm:
            row = routes(arm, l)
            row["splits"] = {s: bill(arm, l, row, s) for s in ("train", "held", "c07", "c06")}
            v = row["splits"]["train"]
            print(arm, l, len(row["paths"]), v["proposed"], v["cost"], v["delta"], flush=True)
            (ROOT / f"paths-{arm}-{l}.json").write_text(
                json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n"
            )
