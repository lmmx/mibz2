"""Verify and score the final budgeted placement bundle against its ready pin."""

import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import re
from statistics import median
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import cooperative as coop  # noqa: E402
import coop_decoder as cd  # noqa: E402
import coop_measure as cm  # noqa: E402
import primary_tradeoff as pt  # noqa: E402

RECIPE = "bench-prefix-budget-placement-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
EXPECT = {
    "wikidata": "a8830caee5c511a6",
    "wikidata-x4": "0bb184f44d120804",
    "text": "fc777964fd9417b8",
    "text-x8": "826eacf18008d332",
    "random": "bb2c86aa2b3fdab2",
}
PRIMARY = ("wikidata", 10)
X4 = ("wikidata-x4", 10)
BYTES = {"wikidata": 209_700_196, "wikidata-x4": 838_800_784}
METRICS = ("api_s", "wall", "cpu")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def carry(plan, pin):
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected a full SHA")
    src = ["src", "Cargo.toml", "Cargo.lock", "build.rs", "rust-toolchain.toml", "examples"]
    harness = ["bench/" + n + ".py" for n in (
        "cooperative", "coop_measure", "coop_decoder", "primary_tradeoff"
    )]
    probe = HERE.relative_to(ROOT)
    frozen = [probe / name for name in (
        "linear.rs", "tests.rs", "zero.rs", "budget.rs", "transfer.py", "child.sh",
        "physical.py", "validate.py", "test_physical.py", "TRANSFER.md", "x4.rs",
        "pressure.rs", "pressure.py",
    )]
    frozen.extend(path for path in plan["measure"]["files"] if not path.startswith("corpora/"))
    base, candidate = (plan["roles"][x] for x in ("baseline", "candidate"))
    for a, b, paths in [
        (base, candidate, src + harness),
        (candidate, pin, src + harness + frozen),
    ]:
        subprocess.run(["git", "diff", "--exit-code", "--quiet", a, b, "--", *paths],
                       cwd=ROOT, check=True)
    subprocess.run(["git", "diff", "--exit-code", "--quiet", pin, "--", probe, *src, *harness, *frozen,
                    REG.relative_to(ROOT)], cwd=ROOT, check=True)
    print("Carried inputs", pin, coop.registration_digest(plan))


def verify(bundle, plan, pin):
    def read(name):
        return json.loads((bundle / name).read_text())

    require(coop.registration_digest(read("plan.json")) == coop.registration_digest(plan),
            "wrong registration")
    identity = read("identity.json")
    require(identity["pin"] == pin, "wrong ready pin")
    require(read("roles.json") == plan["roles"], "wrong roles")
    last = read("completeness.json")
    require(last["attempt"].startswith(RECIPE + "/") and
            last == coop.completeness(last["attempt"], identity["registration"],
                                      plan["batches"] - 1, plan["batches"]), "not final")
    rows = coop.verify(bundle, plan, identity)  # checksums, accounting, verify_grid
    m = plan["measure"]
    cells = defaultdict(lambda: defaultdict(dict))
    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(re.fullmatch("[0-9a-f]{64}", sha) and m["builds"].get(path, sha) == sha,
                    "executable digest mismatch")
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        for s in row["samples"]:
            name = Path(s["file"]).stem
            require(s["termination"] == "success" and s["hash"] == EXPECT[name],
                    f"failed run or wrong bytes on {name}")
            spans = ("read_s", "api_s", "verify_s")
            for key in (*spans, "wall", "cpu", "rss_kb"):
                x = s[key]
                require(type(x) in (float, int) and math.isfinite(x) and x > 0,
                        f"invalid {key} on {name}")
            # wall: four decimals. Each mark: six decimals.
            require(sum(s[k] for k in spans) <= s["wall"] + 0.000052,
                    f"impossible timing on {name}")
            cells[name, s["threads"]][b, s["round"]][s["arm"]] = s
    return {k: stats(pairs, m["arms"]) for k, pairs in cells.items()}


def stats(pairs, arms):
    require(len(pairs) == 16 and len(arms) == 2, "expected sixteen complete pairs")
    a, b = ([pair[arm] for pair in pairs.values()] for arm in arms)
    out = {}
    for key in METRICS:
        ratio = [y[key] / x[key] for x, y in zip(a, b)]
        g, lo, hi = cd.geo_ci(ratio)
        out[key] = dict(point=g, lo=lo, hi=hi, base=median(x[key] for x in a),
                        cand=median(x[key] for x in b), wins=sum(x < 1 for x in ratio),
                        saved=median(x[key] - y[key] for x, y in zip(a, b)))
    ra, rb = ([x["rss_kb"] / 1024 for x in arm] for arm in (a, b))
    out.update(rss_base=median(ra), rss_cand=median(rb), peak_base=max(ra), peak_cand=max(rb),
               rss=median(rb) / median(ra), delta=median(rb) - median(ra),
               worst=max(rb) - min(ra))
    return out


def verdict(out):
    """Apply the original four-input decision rule to one Wikidata size."""
    require(set(out) == {(name, t) for name in ("wikidata", "text", "text-x8", "random")
                         for t in (4, 10, 20)}, "wrong decision grid")
    primary = {k: v for k, v in out.items() if k[0] != "random"}
    notes, decisions = [], set()
    if out[PRIMARY]["api_s"]["hi"] >= 1:
        decisions.add("NOT-ESTABLISHED")
    for metric in ("api_s", "wall"):
        cells = [dict(corpus="text" if name == "text-x8" else name, threads=t, **v[metric])
                 for (name, t), v in primary.items()]
        status, lines = pt.assess(cells)
        notes.append(f"Primary {metric} {status}")
        notes.extend(lines)
        if status == "owner":
            decisions.add("OWNER")
        for (name, t), v in out.items():
            g = v[metric]["point"]
            if name != "random" or g <= 1:
                continue
            gains = [1 - c["point"] for c in cells if c["threads"] == t and c["hi"] < 1]
            exc = g <= 1.06 and gains and all(c["lo"] <= 1 for c in cells)
            notes.append(f"Random {t}T {metric} {g - 1:+.2%}")
            if g > 1.10:
                decisions.add("OWNER")
            elif g > 1.05 and not exc and max(gains, default=0) < 2 * (g - 1):
                decisions.add("DEFER")
    if any(v["rss"] > 1.10 for v in out.values()):
        substantial = any(v["api_s"]["hi"] < 1 and v["api_s"]["point"] <= 0.95
                          for v in primary.values())
        wall_gain = any(v["wall"]["hi"] < 1 and v["wall"]["point"] <= 0.95
                        for v in primary.values())
        if substantial and wall_gain and max(v["worst"] for v in out.values()) <= 64:
            notes.append("RSS growth accepted under rule 4")
        else:
            decisions.add("WEIGH-MEMORY")
    if not any(v["wall"]["hi"] < 1 for v in primary.values()):
        decisions.add("NO-WALL-GAIN")
    return sorted(decisions) or ["SCREEN-PASS"], notes


def sizes(out):
    """Both sizes stand on their own, with the very same three guards."""
    require(set(out) == {(name, t) for name in EXPECT for t in (4, 10, 20)}, "wrong grid")
    guards = {k: v for k, v in out.items() if k[0] not in BYTES}
    return {name: verdict({**guards, **{("wikidata", t): out[name, t] for t in (4, 10, 20)}})
            for name in BYTES}


def report(out):
    def fmt(m):
        return (f"{m['base'] * 1e3:.2f}→{m['cand'] * 1e3:.2f} ms "
                f"{m['point']:.4f} [{m['lo']:.4f}, {m['hi']:.4f}] {m['wins']}/16")

    def rate(name, m):
        if name not in BYTES:
            return "-"
        return "→".join(f"{BYTES[name] / 1e9 / m[k]:.3f}" for k in ("base", "cand"))

    print("| file | T | API | paired API ms saved | API GB/s | wall | wall GB/s | CPU | "
          "peak RSS MiB, median and max | RSS %, median and worst Δ MiB |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for (name, t), v in sorted(out.items()):
        print(f"| {name} | {t} | {fmt(v['api_s'])} | {v['api_s']['saved'] * 1e3:+.2f} | "
              f"{rate(name, v['api_s'])} | {fmt(v['wall'])} | {rate(name, v['wall'])} | "
              f"{fmt(v['cpu'])} | {v['rss_base']:.1f}→{v['rss_cand']:.1f}, "
              f"{v['peak_base']:.1f}→{v['peak_cand']:.1f} | "
              f"{v['rss'] - 1:+.2%}, {v['delta']:+.1f}, {v['worst']:+.1f} |")
    judgments = sizes(out)
    for name, (decisions, notes) in judgments.items():
        print(name, *notes, sep="\n")
        print(name, "VERDICT", *decisions)
    ok = all(d == ["SCREEN-PASS"] for d, _ in judgments.values())
    print("JOINT", "SCREEN-PASS" if ok else "HOLD")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bundle", nargs="?", type=Path)
    p.add_argument("pin")
    p.add_argument("--carry", action="store_true")
    args = p.parse_args()
    if args.carry == bool(args.bundle):
        p.error("use --carry PIN or BUNDLE PIN")
    plan = json.loads(REG.read_text())
    coop.validate(plan)
    require(not cm.validate_measure(plan), "invalid grid")
    carry(plan, args.pin)
    if args.bundle:
        report(verify(args.bundle, plan, args.pin))


if __name__ == "__main__":
    main()
