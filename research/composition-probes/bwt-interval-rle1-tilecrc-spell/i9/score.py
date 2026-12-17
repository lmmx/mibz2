"""Verify and score the physical i9 deferred interval-tour bundle on 0.5.31 decode_parallel."""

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
PROBE_ROOT = HERE.parent
ROOT = PROBE_ROOT.parents[2]
sys.path.insert(0, str(ROOT / "bench"))
import cooperative as coop  # noqa: E402
import coop_decoder as cd  # noqa: E402
import coop_measure as cm  # noqa: E402

RECIPE = "bench-deferred-interval-tour-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
BASELINE_SRC_TREE = "e5899f22d6c01ed581c0dabf81cb70fa24aa944d"
ARMS = ("stock", "fused", "qbase", "qearly")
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


def require(ok, message):
    if not ok:
        raise ValueError(message)


def carry(plan, pin):
    require(re.fullmatch("[0-9a-f]{40}", pin), "expected a full SHA")
    # stage.py archives INPUTS (including src/) from pinned roles.baseline (v0.5.31),
    # never from post-#3577 HEAD:src. Verify the baseline src tree and non-src/harness carry.
    non_src = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples"]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = PROBE_ROOT.relative_to(ROOT)
    ds_probe = Path("research/composition-probes/direct-spell-fused-clmul-settlement")
    frozen = [
        probe / f
        for f in (
            "build.py",
            "interval_rle.rs",
            "tour_ext.rs",
            "placement/lower.py",
            "placement/program.rs",
            "placement/checks.rs",
            "followup/lower.py",
            "followup/program.rs",
            "followup/checks.rs",
            "i9/driver.rs",
            "i9/stage.py",
            "i9/child.sh",
            "i9/validate.py",
            "i9/score.py",
            "i9/test_score.py",
        )
    ] + [
        ds_probe / "candidate.patch",
        ds_probe / "tests.rs",
    ]
    base, candidate = (plan["roles"][x] for x in ("baseline", "candidate"))
    base_src_tree = subprocess.check_output(
        ["git", "rev-parse", f"{base}:src"], cwd=ROOT, text=True
    ).strip()
    require(
        base_src_tree == BASELINE_SRC_TREE,
        f"unexpected baseline src tree {base_src_tree} != {BASELINE_SRC_TREE}",
    )
    for a, b, paths in [
        (base, candidate, non_src + harness),
        (candidate, pin, non_src + harness + frozen),
    ]:
        subprocess.run(
            ["git", "diff", "--exit-code", "--quiet", a, b, "--", *paths],
            cwd=ROOT,
            check=True,
        )
    subprocess.run(
        ["git", "diff", "--exit-code", "--quiet", pin, "--", *frozen, *harness, REG.relative_to(ROOT)],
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
            # Whole-output arms mark read_s, api_s, and verify_s (never streaming-only last_byte_s).
            for key in ("api_s", "read_s", "verify_s", "wall", "cpu", "rss_kb"):
                require(key in s, f"missing {key}")
                x = s[key]
                require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
            total = s["read_s"] + s["api_s"] + s["verify_s"]
            require(
                total <= s["wall"] + 0.000052,
                "impossible timing",
            )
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
            ("fused", "stock"),
            ("qbase", "stock"),
            ("qearly", "stock"),
            ("qearly", "qbase"),
            ("qearly", "fused"),
            ("qbase", "fused"),
        )
    }


def _check_arm_gates(by_file, arm):
    p_api = ratios(by_file[PRIMARY_FILE], "api_s")[f"{arm}/stock"]
    p_wall = ratios(by_file[PRIMARY_FILE], "wall")[f"{arm}/stock"]
    p_cpu = ratios(by_file[PRIMARY_FILE], "cpu")[f"{arm}/stock"]
    p_rss = ratios(by_file[PRIMARY_FILE], "rss_kb")[f"{arm}/stock"]
    # Primary Wikidata x4 vs frozen 0.5.31 stock: >= 2% API gain with 95% CI upper < 1.0,
    # wall not regressed, CPU <= 1.05, RSS <= 1.05.
    if p_api[0] > 0.98 or p_api[2] >= 1.0:
        return False
    if p_wall[1] > 1.0:
        return False
    if p_cpu[1] > 1.05 or p_rss[1] > 1.05:
        return False
    # Guards: no guard CI lower > 1.05 on API, wall, CPU, or RSS.
    for g in GUARD_FILES:
        for metric in ("api_s", "wall", "cpu", "rss_kb"):
            r = ratios(by_file[g], metric)[f"{arm}/stock"]
            if r[1] > 1.05:
                return False
    return True


def decision(by_file):
    qearly_ok = _check_arm_gates(by_file, "qearly")
    qbase_ok = _check_arm_gates(by_file, "qbase")
    inc_qbase = ratios(by_file[PRIMARY_FILE], "api_s")["qearly/qbase"]
    vs_fused = ratios(by_file[PRIMARY_FILE], "api_s")["qearly/fused"]
    if qearly_ok and (not qbase_ok or inc_qbase[0] <= 1.0):
        if vs_fused[2] < 1.0:
            return "ADVANCE-QEARLY-BEATS-FUSED"
        return "ADVANCE-QEARLY-VS-STOCK"
    if qbase_ok:
        return "ADVANCE-QBASE"
    return "HOLD"


def report(by_file):
    lines = []
    for stem in (PRIMARY_FILE, *GUARD_FILES):
        pairs = by_file[stem]
        lines.append(f"=== {stem} ({len(pairs)} pairs) ===")
        for arm in ARMS:
            api = median(p[arm]["api_s"] * 1000.0 for p in pairs)
            wall = median(p[arm]["wall"] * 1000.0 for p in pairs)
            cpu = median(p[arm]["cpu"] * 1000.0 for p in pairs)
            rss = median(p[arm]["rss_kb"] / 1024.0 for p in pairs)
            extra = f" ({BYTES[stem] / (api * 1e6):.3f} GB/s)" if stem in BYTES else ""
            lines.append(
                f"  {arm:6s}: api={api:7.2f}ms{extra}  wall={wall:7.2f}ms  cpu={cpu:7.2f}ms  rss={rss:6.1f}MiB"
            )
        for metric in ("api_s", "wall", "cpu", "rss_kb"):
            rs = ratios(pairs, metric)
            parts = [f"{k}={v[0]:.4f}[{v[1]:.4f},{v[2]:.4f}]" for k, v in rs.items()]
            lines.append(f"  {metric:6s}: " + "  ".join(parts))
    lines.append(f"VERDICT: {decision(by_file)}")
    return "\n".join(lines) + "\n"


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--carry", help="verify carried inputs at pin SHA")
    p.add_argument("bundle", nargs="?", help="verified bundle directory")
    p.add_argument("--pin", help="expected ready pin SHA")
    args = p.parse_args()
    plan = json.loads(REG.read_bytes())
    if args.carry:
        carry(plan, args.carry)
        return
    require(args.bundle and args.pin, "provide bundle and --pin, or --carry SHA")
    by_file = verify(Path(args.bundle), plan, args.pin)
    print(report(by_file), end="")


if __name__ == "__main__":
    main()
