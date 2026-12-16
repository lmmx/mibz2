"""Verify and score the final `bench-packed-quantum-uninit-spell-i9` whole-output bundle against its ready pin."""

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
ARMS = ("stock", "u_only", "u_o", "p_u_s_o")
EXPECTED_HASHES = {
    "wikidata-x4": "0bb184f44d120804",
    "wikidata": "a8830caee5c511a6",
    "text-x8": "826eacf18008d332",
    "text": "fc777964fd9417b8",
    "random": "bb2c86aa2b3fdab2",
}
PRIMARY_FILE = "wikidata-x4"
GUARD_FILES = ("wikidata", "text-x8", "text", "random")
BYTES = {"wikidata-x4": 838_800_784, "wikidata": 209_700_196}
WHOLE_TIMING_KEYS = ("api_s", "read_s", "verify_s", "wall", "cpu", "rss_kb")


def require(ok, message):
    if not ok:
        raise ValueError(message)


def validate_sample_timing(sample):
    """Validate whole-output `ab` child timing fields (without requiring streaming-only `last_byte_s`)."""
    for key in WHOLE_TIMING_KEYS:
        require(key in sample, f"missing {key}")
        x = sample[key]
        require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
    total = sample["read_s"] + sample["api_s"] + sample["verify_s"]
    require(total <= sample["wall"] + 0.000052, "impossible timing")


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
            "validate.py",
            "score.py",
            "test_score.py",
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
    by_file = defaultdict(lambda: defaultdict(dict))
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
            stem = Path(s["file"]).stem
            require(stem in EXPECTED_HASHES, f"unexpected file {s['file']}")
            require(
                s["termination"] == "success" and s["hash"] == EXPECTED_HASHES[stem],
                f"wrong hash or error on {stem}",
            )
            validate_sample_timing(s)
            arm = s["arm"].split("@")[0]
            by_file[stem][b, s["round"]][arm] = s
    require(set(by_file) == set(EXPECTED_HASHES), "missing corpus")
    expected_pairs = plan["batches"] * plan["rounds_per_batch"]
    out = {}
    for stem, pairs in by_file.items():
        require(len(pairs) == expected_pairs, f"incomplete pairs on {stem}")
        for pair in pairs.values():
            require(set(pair) == set(ARMS), f"arm grid on {stem}")
        out[stem] = list(pairs.values())
    return out


def ratios(pairs, metric):
    def relative(a, b):
        return [p[a][metric] / p[b][metric] for p in pairs]

    return {
        f"{a}/{b}": cd.geo_ci(relative(a, b))
        for a, b in (
            ("u_only", "stock"),
            ("u_o", "stock"),
            ("p_u_s_o", "stock"),
            ("u_o", "u_only"),
            ("p_u_s_o", "u_o"),
            ("p_u_s_o", "u_only"),
        )
    }


def _check_arm_gates(by_file, arm):
    p_wall = ratios(by_file[PRIMARY_FILE], "wall")[f"{arm}/stock"]
    if p_wall[1] > 1.0:
        return "WALL-CONFLICT"
    if median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in by_file[PRIMARY_FILE]) > 1.10:
        return "MEMORY-CONFLICT"
    for g in GUARD_FILES:
        for metric in ("api_s", "wall"):
            if ratios(by_file[g], metric)[f"{arm}/stock"][1] > 1.05:
                return "GUARD-CONFLICT"
        if median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in by_file[g]) > 1.15:
            return "MEMORY-CONFLICT"
    return None


def decision(by_file):
    r = ratios(by_file[PRIMARY_FILE], "api_s")

    def improves(key):
        point, _, hi = r[key]
        return point <= 0.98 and hi < 1.0

    def ruled_out(key):
        return r[key][1] > 0.98

    pq_conflict = None
    if improves("p_u_s_o/stock") and r["p_u_s_o/u_o"][1] <= 1.0 and r["p_u_s_o/u_only"][1] <= 1.0:
        pq_conflict = _check_arm_gates(by_file, "p_u_s_o")
        if pq_conflict is None:
            if r["p_u_s_o/u_o"][2] < 1.0:
                return "DEVELOP-PQ-COMPOSED"
            return "DEVELOP-COMPOSED"

    uo_conflict = None
    if improves("u_o/stock") and r["u_o/u_only"][1] <= 1.0:
        uo_conflict = _check_arm_gates(by_file, "u_o")
        if uo_conflict is None:
            if r["u_o/u_only"][2] < 1.0:
                return "DEVELOP-U-O"
            return "DEVELOP-UNINIT-OR-UO"

    u_conflict = None
    if improves("u_only/stock"):
        u_conflict = _check_arm_gates(by_file, "u_only")
        if u_conflict is None:
            return "DEVELOP-UNINIT-ONLY"

    for conflict in (pq_conflict, uo_conflict, u_conflict):
        if conflict is not None:
            return conflict

    if ruled_out("p_u_s_o/stock") and ruled_out("u_o/stock") and ruled_out("u_only/stock"):
        return "RETIRE-COMPOSITION"
    return "UNRESOLVED"


def report(by_file):
    for stem in (PRIMARY_FILE, *GUARD_FILES):
        pairs = by_file[stem]
        print(f"=== {stem} (10T unpinned decode_parallel, {len(pairs)} pairs) ===")
        for key in ARMS:
            vals = [p[key] for p in pairs]
            api = median(v["api_s"] for v in vals)
            wall = median(v["wall"] for v in vals)
            bw = f" ({BYTES[stem] / 1e9 / api:.3f} GB/s)" if stem in BYTES else ""
            print(
                f"  {key:8s} wall {1000 * wall:.3f} ms, api {1000 * api:.3f} ms{bw}, "
                f"RSS {median(v['rss_kb'] for v in vals) / 1024:.2f} MiB"
            )
        for metric in ("wall", "api_s", "cpu", "rss_kb"):
            for name, (point, lo, hi) in ratios(pairs, metric).items():
                print(f"  {metric} {name} {point:.5f} [{lo:.5f}, {hi:.5f}]")
    print("VERDICT", decision(by_file))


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
