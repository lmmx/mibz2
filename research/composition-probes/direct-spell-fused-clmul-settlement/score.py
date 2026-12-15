"""Verify and score the physical i9 direct-spell + fused CLMUL settlement bundle."""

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

RECIPE = "bench-direct-spell-fused-clmul-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
EXPECTED = "0bb184f44d120804"
ARMS = ("stock", "direct", "unfused", "fused")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def carry(plan, pin):
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected a full SHA")
    src = ["src", "Cargo.toml", "Cargo.lock", "build.rs", "rust-toolchain.toml", "examples"]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = HERE.relative_to(ROOT)
    frozen = [
        probe / f
        for f in ("candidate.patch", "tests.rs", "driver.rs", "stage.py", "child.sh")
    ]
    base, candidate = (plan["roles"][x] for x in ("baseline", "candidate"))
    for a, b, paths in [
        (base, candidate, src + harness),
        (candidate, pin, src + harness + frozen),
    ]:
        subprocess.run(
            ["git", "diff", "--exit-code", "--quiet", a, b, "--", *paths],
            cwd=ROOT,
            check=True,
        )
    subprocess.run(
        ["git", "diff", "--exit-code", "--quiet", pin, "--", probe, *harness, REG.relative_to(ROOT)],
        cwd=ROOT,
        check=True,
    )
    print("Carried inputs", pin, coop.registration_digest(plan))


def verify(bundle, plan, pin):
    def read(name):
        return json.loads((bundle / name).read_text())

    require(
        coop.registration_digest(read("plan.json")) == coop.registration_digest(plan),
        "wrong registration",
    )
    identity = read("identity.json")
    require(identity["pin"] == pin, "wrong ready pin")
    require(read("roles.json") == plan["roles"], "wrong roles")
    last = read("completeness.json")
    require(
        last["attempt"].startswith(RECIPE + "/")
        and last
        == coop.completeness(
            last["attempt"], identity["registration"], plan["batches"] - 1, plan["batches"]
        ),
        "not final",
    )
    rows = coop.verify(bundle, plan, identity)
    m = plan["measure"]
    pairs = defaultdict(dict)
    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(
                re.fullmatch("[0-9a-f]{64}", sha) and m["builds"].get(path, sha) == sha,
                "executable digest mismatch",
            )
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        for s in row["samples"]:
            require(s["termination"] == "success" and s["hash"] == EXPECTED, "wrong hash or error")
            for key in ("api_s", "read_s", "last_byte_s", "wall", "cpu", "rss_kb"):
                x = s[key]
                require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
            end = s["read_s"] + s["api_s"]
            require(
                s["read_s"] < s["last_byte_s"] <= end + 0.000002 and end <= s["wall"] + 0.000052,
                "impossible timing",
            )
            arm = s["arm"].split("@")[0]
            pairs[b, s["round"]][arm] = s
    require(len(pairs) == plan["batches"] * plan["rounds_per_batch"], "incomplete pairs")
    for pair in pairs.values():
        require(set(pair) == set(ARMS), "arm grid")
    return list(pairs.values())


def ratios(pairs, metric):
    def relative(a, b):
        return [p[a][metric] / p[b][metric] for p in pairs]

    return {
        f"{a}/{b}": cd.geo_ci(relative(a, b))
        for a, b in (
            ("direct", "stock"),
            ("unfused", "stock"),
            ("fused", "stock"),
            ("unfused", "direct"),
            ("fused", "direct"),
            ("fused", "unfused"),
        )
    }


def decision(pairs):
    r = ratios(pairs, "api_s")
    w = ratios(pairs, "wall")

    def improves(key, thresh):
        point, _, hi = r[key]
        return point <= thresh and hi < 1.0

    def adverse_wall(key):
        return w[key][1] > 1.0

    def rss_ok(arm):
        return median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in pairs) <= 1.10

    # Primary candidate: fused (or unfused if unfused strictly beats fused on physical i9)
    if improves("fused/stock", 0.96) and r["fused/unfused"][1] <= 1.0:
        if adverse_wall("fused/stock"):
            return "WALL-CONFLICT"
        if not rss_ok("fused"):
            return "MEMORY-CONFLICT"
        return "SHIP-FUSED"
    if improves("unfused/stock", 0.96) and r["fused/unfused"][1] > 1.0:
        if adverse_wall("unfused/stock"):
            return "WALL-CONFLICT"
        if not rss_ok("unfused"):
            return "MEMORY-CONFLICT"
        return "SHIP-UNFUSED"
    if improves("direct/stock", 0.97) and r["fused/direct"][1] > 1.0 and r["unfused/direct"][1] > 1.0:
        if adverse_wall("direct/stock"):
            return "WALL-CONFLICT"
        if not rss_ok("direct"):
            return "MEMORY-CONFLICT"
        return "SHIP-DIRECT"
    if r["fused/stock"][1] > 0.97 and r["unfused/stock"][1] > 0.97 and r["direct/stock"][1] > 0.98:
        return "RETIRE"
    return "UNRESOLVED"


def report(pairs):
    for key in ARMS:
        vals = [p[key] for p in pairs]
        api = median(v["api_s"] for v in vals)
        wall = median(v["wall"] for v in vals)
        print(
            f"{key:7s} 10T wall {1000*wall:.3f} ms, resident {1000*api:.3f} ms "
            f"({0.838800784/api:.3f} GB/s), RSS {median(v['rss_kb'] for v in vals)/1024:.2f} MiB"
        )
    for metric in ("wall", "api_s", "cpu", "rss_kb"):
        for name, (point, lo, hi) in ratios(pairs, metric).items():
            print(f"{metric} {name} {point:.5f} [{lo:.5f}, {hi:.5f}]")
    print("VERDICT", decision(pairs))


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
