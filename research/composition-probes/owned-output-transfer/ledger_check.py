"""Independent arithmetic review of all paid screens. No imports from the probe."""

import json
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE / "results"
SCHEDULE = {
    "r1-park": (7, "x1", "base park hint"),
    "r1-slack": (7, "events", "base slack"),
    "r2-tape": (13, "x1", "base park exchange prefix"),
    "r2-growth": (13, "events", "base slack envelope"),
    "r3-tape": (13, "x1", "base prefix inline64 inline192"),
    "r4-tape": (11, "x1", "base inline192 ring"),
    "r4-growth": (11, "lead events decoy", "base coverage"),
    "r5": (13, "x1 lead events", "base joint"),
    "held": (9, "x4 d1200 alerts trail decoy mixed stair boundary", "base ring coverage joint"),
}


def need(condition, name):
    """Keep checks effective under Python -O."""
    if not condition:
        raise ValueError(name)


def examine():
    """Check fixtures, order, identities and complete independent cell accounting."""
    wanted = json.loads((HERE / "manifest.json").read_text())
    sigs = dict(
        line.split()[::-1] for line in (ROOT / "screen-binaries.sha256").read_text().splitlines()
    )
    need(len(set(sigs.values())) == len(sigs) == 12, "aliased executable")
    sigs["joint"] = sigs["ring+coverage"]
    m = {}
    count = 0
    for k, (r, names, variants) in SCHEDULE.items():
        arms = variants.split()
        rows = list(map(json.loads, (ROOT / (k + ".jsonl")).read_text().splitlines()))
        need(len(rows) == r * len(names.split()) * len(arms), k)
        cells = defaultdict(list)
        for index, rec in enumerate(rows):
            call, slot = divmod(index, len(arms))
            case, i = divmod(call, r)
            name, arm = names.split()[case], arms[(i + slot) % len(arms)]
            need((rec["arm"], rec["round"], rec["name"]) == (arm, i, name), "order")
            need(rec["binary"] == sigs[arm], "identity")
            need(rec["len"] == wanted[name][2] == rec["cap"] and rec["workers"] == 4, "shape")
            need(
                rec["ticks"] == rec["ut"] + rec["st"] and rec["hz"] == 100 and rec["major"] == 0,
                "counters",
            )
            need(
                all(
                    type(v) == int and v >= 0
                    for f, v in rec.items()
                    if f not in ("arm", "name", "binary")
                ),
                "metric",
            )
            need(
                rec["epochs"] >= 1 and rec["construct"] + rec["shrink"] <= rec["ns"], "construction"
            )
            if rec["epochs"] == 1:
                need(
                    rec["initial"] >= rec["len"] and rec["prefix"] == rec["eager"] == 0,
                    "impossible growth",
                )
            if arm in ("ring", "joint"):
                need(
                    rec["extra1"] % 416 == rec["extra2"] % 192 == 0
                    and rec["copies"] <= rec["extra2"],
                    "packet",
                )
            rec["handoff"] = rec["tape"] + 2 * rec["copies"] + rec["extra1"] + rec["extra2"]
            rec["growth"] = 2 * rec["prefix"] + rec["eager"]
            for field in (
                "handoff",
                "growth",
                "faults",
                "ticks",
                "peak",
                "construct",
                "initial",
                "shrink",
                "ns",
            ):
                cells[name, arm, field].append(rec[field])
            count += 1
        for (name, arm, field), xs in cells.items():
            need(len(xs) == r and r % 2 == 1, "pairs")
            m.setdefault((k, name, arm), {})[field] = sorted(xs)[r // 2]
    print(
        count,
        "receipts, 12 distinct binaries, complete rotations, exact lengths, zero major faults",
    )
    return m


def decisions(m):
    """Reconstruct STOP decisions and check held-out constraints by integer inequalities."""
    for k, (r, names, arms) in SCHEDULE.items():
        if k == "held":
            continue
        for name in names.split():
            b = m[k, name, "base"]
            metric = "handoff" if name == "x1" else "growth"
            for arm in arms.split()[1:]:
                c = m[k, name, arm]
                prior = (
                    "guard"
                    if name == "decoy"
                    else "control"
                    if (k, arm)
                    in {
                        ("r2-tape", "park"),
                        ("r2-growth", "slack"),
                        ("r3-tape", "prefix"),
                        ("r4-tape", "inline192"),
                    }
                    else ""
                )
                reasons = []
                if not prior:
                    if 2 * c[metric] > b[metric] and 100 * c["faults"] > 95 * b["faults"]:
                        reasons.append("no reduction")
                    for f in ("ticks", "peak"):
                        if 10 * c[f] > 11 * b[f]:
                            reasons.append(f)
                    if k == "r2-tape":
                        p = m[k, name, "park"]
                        if c[metric] >= p[metric] and c["faults"] >= p["faults"]:
                            reasons.append("dominated by park")
                    if k == "r3-tape":
                        need(c["faults"] + 300 <= m[k, name, "prefix"]["faults"], "fault bar")
                    if k == "r4-tape":
                        need(
                            c["faults"] <= m[k, name, "inline192"]["faults"] + 300,
                            "ring high water",
                        )
                    need(
                        bool(reasons) == (arm in {"hint", "exchange", "inline64"}),
                        "training verdict " + arm,
                    )
                print(
                    k,
                    name,
                    arm,
                    metric,
                    b[metric],
                    c[metric],
                    "faults",
                    b["faults"],
                    c["faults"],
                    "ticks",
                    b["ticks"],
                    c["ticks"],
                    prior or ("STOP " + ", ".join(reasons) if reasons else "passes"),
                )
    for a in ("ring", "coverage", "joint"):
        successes = 0
        for n in SCHEDULE["held"][1].split():
            b, c = m["held", n, "base"], m["held", n, a]
            need(20 * c["peak"] <= 21 * b["peak"], "held peak")
            if n in ("x4", "d1200"):
                need(20 * c["faults"] <= 21 * b["faults"], "held faults")
                need(10 * c["ticks"] <= 11 * b["ticks"], "held CPU flag")
            if n == "x4" and a != "coverage":
                need(c["faults"] < b["faults"] and 2 * c["handoff"] <= b["handoff"], "held ring")
            if n in ("alerts", "trail") and a != "ring":
                gain = b["growth"] - c["growth"]
                need(gain >= -(1 << 20), "held growth harm")
                successes += int(gain >= 1 << 20 and 2 * c["growth"] <= b["growth"])
        need(a == "ring" or successes >= 1, "held coverage")
        print("held", a, "eligible for proposal, no CPU flag on x4 or d1200")


def paired():
    """Sensitivity only, using within-round deltas instead of differences of medians."""
    rows = {
        (r["name"], r["arm"], r["round"]): r
        for r in map(json.loads, (ROOT / "held.jsonl").read_text().splitlines())
    }
    print("base-minus-arm: minimum/median/maximum/count-positive (9 calls)")
    for n in SCHEDULE["held"][1].split():
        for arm in ("ring", "coverage", "joint"):

            def get(field, a, i):
                r = rows[n, a, i]
                if field == "growth_B":
                    return r["eager"] + 2 * r["prefix"]
                if field == "handoff_B":
                    return r["tape"] + 2 * r["copies"] + r["extra1"] + r["extra2"]
                return r[field]

            out = []
            for k in ("handoff_B", "growth_B", "faults", "ticks", "construct"):
                d = sorted(get(k, "base", i) - get(k, arm, i) for i in range(9))
                out.append(f"{k}={d[0]}/{d[4]}/{d[-1]}/{sum(x > 0 for x in d)}")
            print(n, arm, *out)


if __name__ == "__main__":
    decisions(examine())
    paired()
