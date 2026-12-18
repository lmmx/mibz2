"""Verify and score the physical i9 project RLE1+CRC direct-placement qualification bundle."""
from __future__ import annotations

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

RECIPE = "bench-project-rle1-crc-direct-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
ARMS = ("stock", "prod3491", "carried", "lifetime", "project")
CONTRASTS = (
    ("project", "stock"),
    ("project", "prod3491"),
    ("carried", "stock"),
    ("lifetime", "carried"),
    ("project", "lifetime"),
    ("prod3491", "stock"),
)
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
WHOLE_METRICS = ("api_s", "read_s", "verify_s", "wall", "cpu", "rss_kb")


def require(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def validate_sample_fields(s: dict) -> str:
    """Validate one whole-output `ab` sample dict and return its corpus stem."""
    stem = Path(s["file"]).stem
    require(stem in EXPECTED_HASHES, f"unexpected file {s['file']}")
    require(
        s.get("termination") == "success" and s.get("hash") == EXPECTED_HASHES[stem],
        f"wrong hash or error on {stem}",
    )
    for key in WHOLE_METRICS:
        require(key in s, f"missing {key}")
        x = s[key]
        require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
    total = s["read_s"] + s["api_s"] + s["verify_s"]
    require(total <= s["wall"] + 0.000052, "impossible timing")
    return stem


def carry(plan: dict, pin: str) -> None:
    require(bool(re.fullmatch("[0-9a-f]{40}", pin)), "expected a full SHA")
    src = ["src", "Cargo.toml", "Cargo.lock", "build.rs", "rust-toolchain.toml", "examples"]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = HERE.relative_to(ROOT)
    frozen = [
        probe / f
        for f in (
            "baseline-0531.patch",
            "candidate-0531.patch",
            "tests.rs",
            "driver.rs",
            "stage.py",
            "child.sh",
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
        ["git", "diff", "--exit-code", "--quiet", pin, "--", probe, *harness, REG.relative_to(ROOT)],
        cwd=ROOT,
        check=True,
    )
    print("Carried inputs", pin, coop.registration_digest(plan))


def verify(bundle: Path, plan: dict, pin: str) -> dict[str, list[dict[str, dict]]]:
    def read(name: str):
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
    by_file: dict[str, dict[tuple[int, int], dict[str, dict]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(
                bool(re.fullmatch("[0-9a-f]{64}", sha)) and m["builds"].get(path, sha) == sha,
                "executable digest mismatch",
            )
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        for s in row["samples"]:
            stem = validate_sample_fields(s)
            arm = s["arm"].split("@")[0]
            by_file[stem][b, s["round"]][arm] = s
    require(set(by_file) == set(EXPECTED_HASHES), "missing corpus")
    expected_pairs = plan["batches"] * plan["rounds_per_batch"]
    out: dict[str, list[dict[str, dict]]] = {}
    for stem, pairs in by_file.items():
        require(len(pairs) == expected_pairs, f"incomplete pairs on {stem}")
        for pair in pairs.values():
            require(set(pair) == set(ARMS), f"arm grid on {stem}")
        out[stem] = list(pairs.values())
    return out


def ratios(pairs: list[dict[str, dict]], metric: str) -> dict[str, tuple[float, float, float]]:
    def relative(a: str, b: str) -> list[float]:
        return [p[a][metric] / p[b][metric] for p in pairs]

    return {f"{a}/{b}": cd.geo_ci(relative(a, b)) for a, b in CONTRASTS}


def _check_arm_gates(by_file: dict[str, list[dict[str, dict]]], arm: str) -> str | None:
    p_wall = ratios(by_file[PRIMARY_FILE], "wall")[f"{arm}/stock"]
    if p_wall[1] > 1.0:
        return "WALL-CONFLICT"
    if median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in by_file[PRIMARY_FILE]) > 1.05:
        return "MEMORY-CONFLICT"
    for g in GUARD_FILES:
        for metric in ("api_s", "wall"):
            if ratios(by_file[g], metric)[f"{arm}/stock"][1] > 1.05:
                return "GUARD-CONFLICT"
        if median(p[arm]["rss_kb"] / p["stock"]["rss_kb"] for p in by_file[g]) > 1.10:
            return "MEMORY-CONFLICT"
    return None


def decision(by_file: dict[str, list[dict[str, dict]]]) -> str:
    r = ratios(by_file[PRIMARY_FILE], "api_s")

    def improves(key: str, thresh: float) -> bool:
        point, _, hi = r[key]
        return point <= thresh and hi < 1.0

    # Tier 1: beats both released 0.5.31 (>= 3%) and #3491 production mechanism (>= 1.5%)
    if improves("project/stock", 0.97) and improves("project/prod3491", 0.985):
        conflict = _check_arm_gates(by_file, "project")
        return "ADVANCE-OVER-3491" if conflict is None else conflict

    # Tier 2: beats released 0.5.31 (>= 3%) with at least one attributable stage improvement
    if improves("project/stock", 0.97) and any(
        r[k][2] < 1.0 for k in ("project/lifetime", "lifetime/carried", "carried/stock")
    ):
        conflict = _check_arm_gates(by_file, "project")
        return "ADVANCE-STANDALONE-COMPOSE" if conflict is None else conflict

    return "HOLD"


def report(by_file: dict[str, list[dict[str, dict]]]) -> None:
    for stem in (PRIMARY_FILE, *GUARD_FILES):
        pairs = by_file[stem]
        print(f"\n== {stem} ({len(pairs)} paired rounds) ==")
        for metric in ("api_s", "wall", "cpu"):
            rs = ratios(pairs, metric)
            line = "  " + metric.ljust(5)
            for k, (pt, lo, hi) in rs.items():
                line += f"  {k}={pt:.4f}[{lo:.4f},{hi:.4f}]"
            print(line)
        rss_line = "  rss  "
        for a, b in CONTRASTS:
            mr = median(p[a]["rss_kb"] / p[b]["rss_kb"] for p in pairs)
            rss_line += f"  {a}/{b}={mr:.4f}"
        print(rss_line)
        if stem in BYTES:
            nb = BYTES[stem]
            tp = "  GB/s "
            for arm in ARMS:
                med_api = median(p[arm]["api_s"] for p in pairs)
                med_wall = median(p[arm]["wall"] for p in pairs)
                tp += f"  {arm}={nb / 1e9 / med_api:.3f}(api)/{nb / 1e9 / med_wall:.3f}(wall)"
            print(tp)
    print("\nVERDICT", decision(by_file))


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--carry", metavar="PIN", help="verify carried inputs at exact pin")
    p.add_argument("--bundle", type=Path, help="final bundle directory to verify and score")
    p.add_argument("--pin", metavar="PIN", help="ready pin for bundle verification")
    args = p.parse_args()
    plan = json.loads(REG.read_bytes())
    coop.validate(plan)
    problems = cm.validate_measure(plan)
    require(not problems, f"invalid measure plan: {problems}")
    if args.carry:
        carry(plan, args.carry)
    if args.bundle:
        require(bool(args.pin), "--bundle requires --pin")
        by_file = verify(args.bundle, plan, args.pin)
        report(by_file)


if __name__ == "__main__":
    main()
