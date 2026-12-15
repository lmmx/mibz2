"""Verify and score the final `bench-packed-quantum-uninit-spell-i9` bundle against its ready pin."""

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

RECIPE = "bench-packed-quantum-uninit-spell-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
EXPECTED = "0bb184f44d120804"
ARMS = ("stock", "u_only", "w_u_s_o", "p_u_s_o")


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
        for f in (
            "probe_cfg.rs",
            "uninit_out.rs",
            "packed_quantum.rs",
            "osf_ext.rs",
            "ab_driver.rs",
            "stage.py",
            "child.sh",
            "tests.rs",
        )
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
        [
            "git",
            "diff",
            "--exit-code",
            "--quiet",
            pin,
            "--",
            probe,
            *harness,
            REG.relative_to(ROOT),
        ],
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
            last["attempt"],
            identity["registration"],
            plan["batches"] - 1,
            plan["batches"],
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
                s["read_s"] < s["last_byte_s"] <= end + 0.000002
                and end <= s["wall"] + 0.000052,
                "impossible timing",
            )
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
            ("p_u_s_o", "stock"),
            ("w_u_s_o", "stock"),
            ("u_only", "stock"),
            ("p_u_s_o", "u_only"),
            ("p_u_s_o", "w_u_s_o"),
            ("w_u_s_o", "u_only"),
        )
    }


def decision(pairs):
    r = ratios(pairs, "api_s")

    def improves(key):
        point, _, hi = r[key]
        return point <= 0.98 and hi < 1.0

    def ruled_out(key):
        return r[key][1] > 0.98

    def adverse_wall(key):
        return ratios(pairs, "wall")[key][1] > 1.0

    def rss_over(arm):
        return median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in pairs) > 1.05

    if improves("p_u_s_o/stock"):
        if adverse_wall("p_u_s_o/stock"):
            return "WALL-CONFLICT"
        if rss_over("p_u_s_o"):
            return "MEMORY-CONFLICT"
        if r["p_u_s_o/w_u_s_o"][2] < 1.0:
            return "DEVELOP-PQ-COMPOSED"
        return "DEVELOP-COMPOSED"
    if improves("w_u_s_o/stock"):
        if adverse_wall("w_u_s_o/stock"):
            return "WALL-CONFLICT"
        if rss_over("w_u_s_o"):
            return "MEMORY-CONFLICT"
        return "DEVELOP-WIDE-COMPOSED"
    if improves("u_only/stock") and ruled_out("p_u_s_o/u_only"):
        return "UNINIT-ONLY"
    if ruled_out("p_u_s_o/stock") and ruled_out("w_u_s_o/stock"):
        return "RETIRE-COMPOSITION"
    return "UNRESOLVED"


def report(pairs):
    for key in ARMS:
        vals = [p[key] for p in pairs]
        api = median(v["api_s"] for v in vals)
        wall = median(v["wall"] for v in vals)
        print(
            f"{key:8s} 10T wall {1000 * wall:.3f} ms, resident {1000 * api:.3f} ms "
            f"({0.838800784 / api:.3f} GB/s), RSS {median(v['rss_kb'] for v in vals) / 1024:.2f} MiB"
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
