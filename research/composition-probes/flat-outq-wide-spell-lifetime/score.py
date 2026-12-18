"""Verify and score the final `bench-flat-outq-wide-spell-lifetime-i9` cooperative bundle."""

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

RECIPE = "bench-flat-outq-wide-spell-lifetime-i9"
REG = HERE / "withdrawn.json"  # archival only, never a ready registration
EXPECTED = "0bb184f44d120804"
ARMS = ("stock", "e_wide", "ber_wide", "full_wide")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def carry(plan, pin):
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected a full SHA")
    src = ["src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples"]
    harness = ["bench/" + n + ".py" for n in (
        "cooperative", "coop_measure", "coop_decoder", "primary_tradeoff"
    )]
    probe = HERE.relative_to(ROOT)
    frozen = [probe / f for f in (
        "commit.rs", "tour_wide_settle.rs", "driver_i9.rs", "stage.py", "child.sh"
    )]
    deps = [
        "research/composition-probes/open-first-pass-construction/patches.py",
        "research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py",
    ]
    base, candidate = (plan["roles"][x] for x in ("baseline", "candidate"))
    for a, b, paths in [
        (base, candidate, src + harness + deps),
        (candidate, pin, src + harness + deps + frozen),
    ]:
        subprocess.run(["git", "diff", "--exit-code", "--quiet", a, b, "--", *paths],
                       cwd=ROOT, check=True)
    subprocess.run(["git", "diff", "--exit-code", "--quiet", pin, "--", probe, *harness,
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
    rows = coop.verify(bundle, plan, identity)
    m = plan["measure"]
    pairs = defaultdict(dict)
    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(re.fullmatch("[0-9a-f]{64}", sha) and m["builds"].get(path, sha) == sha,
                    "executable digest mismatch")
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        for s in row["samples"]:
            require(s["termination"] == "success" and s["hash"] == EXPECTED, "wrong hash or error")
            for key in ("api_s", "read_s", "last_byte_s", "wall", "cpu", "rss_kb"):
                x = s[key]
                require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
            end = s["read_s"] + s["api_s"]
            require(s["read_s"] < s["last_byte_s"] <= end + 0.000002 and
                    end <= s["wall"] + 0.000052, "impossible timing")
            arm = s["arm"].split("@")[0]
            pairs[b, s["round"]][arm] = s
    expected_pairs = plan["batches"] * plan["rounds_per_batch"]
    require(len(pairs) == expected_pairs, "incomplete pairs")
    for pair in pairs.values():
        require(set(pair) == set(ARMS), "arm grid")
    return list(pairs.values())


def ratios(pairs, metric):
    def relative(a, b):
        return [p[a][metric] / p[b][metric] for p in pairs]

    return {
        f"{a}/{b}": cd.geo_ci(relative(a, b))
        for a, b in (
            ("e_wide", "stock"),
            ("ber_wide", "stock"),
            ("ber_wide", "e_wide"),
            ("full_wide", "stock"),
            ("full_wide", "ber_wide"),
            ("full_wide", "e_wide"),
        )
    }


def decision(pairs):
    r_api = ratios(pairs, "api_s")
    r_wall = ratios(pairs, "wall")

    def clears(arm):
        pt, _, hi = r_api[f"{arm}/stock"]
        return pt <= 0.96 and hi < 1.0

    def wall_conflict(arm):
        return r_wall[f"{arm}/stock"][1] > 1.0

    def rss_conflict(arm):
        return median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in pairs) > 1.05

    def beats(a, b):
        pt, _, hi = r_api[f"{a}/{b}"]
        return pt <= 0.99 and hi < 1.0

    if clears("full_wide") and beats("full_wide", "ber_wide"):
        if wall_conflict("full_wide"):
            return "WALL-CONFLICT-FULL"
        if rss_conflict("full_wide"):
            return "MEMORY-CONFLICT-FULL"
        return "ADVANCE-FULL-WIDE"
    if clears("ber_wide"):
        if wall_conflict("ber_wide"):
            return "WALL-CONFLICT-BER"
        if rss_conflict("ber_wide"):
            return "MEMORY-CONFLICT-BER"
        return "ADVANCE-BER-WIDE-SAFE"
    if clears("e_wide"):
        if wall_conflict("e_wide"):
            return "WALL-CONFLICT-EWIDE"
        if rss_conflict("e_wide"):
            return "MEMORY-CONFLICT-EWIDE"
        return "ADVANCE-EWIDE-SAFE"
    if all(r_api[f"{a}/stock"][1] > 0.98 for a in ("e_wide", "ber_wide", "full_wide")):
        return "RETIRE-COMPOSITION"
    return "UNRESOLVED"


def report(pairs):
    for key in ARMS:
        vals = [p[key] for p in pairs]
        api = median(v["api_s"] for v in vals)
        wall = median(v["wall"] for v in vals)
        print(f"{key:10s} 10T wall {1000*wall:.3f} ms, resident {1000*api:.3f} ms "
              f"({0.838800784/api:.3f} GB/s), RSS {median(v['rss_kb'] for v in vals)/1024:.2f} MiB")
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
