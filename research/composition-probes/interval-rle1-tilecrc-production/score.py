"""Verify and score the final `bench-interval-rle1-tilecrc-i9` bundle against its ready pin."""
from __future__ import annotations

import argparse
from collections import defaultdict
import hashlib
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

RECIPE = "bench-interval-rle1-tilecrc-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")
WIKIDATA_EXPECTED_HASH = "0bb184f44d120804"
BASELINE_SRC_TREE = "e5899f22d6c01ed581c0dabf81cb70fa24aa944d"
ARMS = (
    "stock_lent",
    "w_lent",
    "e_lent",
    "ew_lent",
    "stock_whole",
    "w_whole",
    "e_whole",
    "ew_whole",
)
WHOLE_ARMS = ("stock_whole", "w_whole", "e_whole", "ew_whole")
GUARDS = ("text", "runs", "pattern", "records", "random")


def require(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def carry(plan: dict, pin: str) -> None:
    require(bool(re.fullmatch("[0-9a-f]{40}", pin)), "expected a full 40-hex SHA")
    non_src = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples"]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = HERE.relative_to(ROOT)
    frozen = [
        probe / f
        for f in (
            "interval_rle.rs",
            "tour_ext.rs",
            "tests.rs",
            "build_probe.py",
            "ab_driver.rs",
            "stage.py",
            "child.sh",
            "score.py",
            "test_score.py",
            "validate.py",
        )
    ]
    for rel, digest in plan["measure"]["builds"].items():
        actual = hashlib.sha256((ROOT / rel).read_bytes()).hexdigest()
        require(actual == digest, f"stale build digest for {rel}: {actual} != {digest}")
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
        ["git", "diff", "--exit-code", "--quiet", pin, "--", probe, *harness, REG.relative_to(ROOT)],
        cwd=ROOT,
        check=True,
    )
    print("Carried inputs", pin, coop.registration_digest(plan))


def verify(bundle: Path, plan: dict, pin: str) -> dict[str, list[dict[str, dict]]]:
    def read(name: str):
        return json.loads((bundle / name).read_text(encoding="utf-8"))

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
    expected_rounds = plan["batches"] * plan["rounds_per_batch"]
    expected_corpora = {Path(p).stem for p in m["files"]}

    by_corpus: dict[str, dict[tuple[int, int], dict[str, dict]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    corpus_hashes: dict[str, str] = {}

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
            require(s["termination"] == "success", "sample failed")
            corpus = Path(s["file"]).stem
            require(corpus in expected_corpora, f"unexpected corpus {corpus}")
            if corpus == "wikidata":
                require(s["hash"] == WIKIDATA_EXPECTED_HASH, "wrong wikidata hash")
            if corpus not in corpus_hashes:
                corpus_hashes[corpus] = s["hash"]
            else:
                require(s["hash"] == corpus_hashes[corpus], f"hash mismatch on {corpus}")
            arm = s["arm"].split("@")[0]
            require(arm in ARMS, f"unexpected arm {arm}")
            keys = (
                ("api_s", "read_s", "verify_s", "wall", "cpu", "rss_kb")
                if arm in WHOLE_ARMS
                else ("api_s", "read_s", "wall", "cpu", "rss_kb")
            )
            for key in keys:
                x = s[key]
                require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
            span_sum = s["read_s"] + s["api_s"] + (s["verify_s"] if arm in WHOLE_ARMS else 0.0)
            require(span_sum <= s["wall"] + 0.000052, f"impossible timing on {corpus}/{arm}")
            by_corpus[corpus][b, s["round"]][arm] = s

    out: dict[str, list[dict[str, dict]]] = {}
    for corpus in sorted(expected_corpora):
        pairs = by_corpus[corpus]
        require(len(pairs) == expected_rounds, f"incomplete pairs on {corpus}: {len(pairs)}")
        for pair in pairs.values():
            require(set(pair) == set(ARMS), f"incomplete arm grid on {corpus}")
        out[corpus] = [pairs[k] for k in sorted(pairs)]
    return out


def ratios_for(pairs: list[dict[str, dict]], metric: str) -> dict[str, tuple[float, float, float]]:
    def rel(a: str, b: str) -> list[float]:
        return [p[a][metric] / p[b][metric] for p in pairs]

    res = {
        f"{a}/{b}": cd.geo_ci(rel(a, b))
        for a, b in (
            ("ew_lent", "stock_lent"),
            ("w_lent", "stock_lent"),
            ("e_lent", "stock_lent"),
            ("ew_lent", "w_lent"),
            ("ew_lent", "e_lent"),
            ("ew_whole", "stock_whole"),
            ("w_whole", "stock_whole"),
            ("e_whole", "stock_whole"),
            ("ew_whole", "w_whole"),
            ("ew_whole", "e_whole"),
        )
    }
    res["interaction_ew_lent"] = cd.geo_ci(
        [
            (p["ew_lent"][metric] / p["w_lent"][metric])
            / (p["e_lent"][metric] / p["stock_lent"][metric])
            for p in pairs
        ]
    )
    res["interaction_ew_whole"] = cd.geo_ci(
        [
            (p["ew_whole"][metric] / p["w_whole"][metric])
            / (p["e_whole"][metric] / p["stock_whole"][metric])
            for p in pairs
        ]
    )
    return res


def decision(by_corpus: dict[str, list[dict[str, dict]]]) -> str:
    wiki = by_corpus["wikidata"]
    r_api = ratios_for(wiki, "api_s")
    r_wall = ratios_for(wiki, "wall")

    def improves(key: str) -> bool:
        point, _, hi = r_api[key]
        return point <= 0.98 and hi < 1.0

    def beats(key: str) -> bool:
        return r_api[key][2] < 1.0

    def adverse_api(key: str) -> bool:
        return r_api[key][1] > 1.0

    def adverse_wall(key: str) -> bool:
        return r_wall[key][1] > 1.0

    guard_fail_ew = False
    guard_fail_w = False
    for g in GUARDS:
        if g not in by_corpus:
            continue
        gr = ratios_for(by_corpus[g], "api_s")
        if gr["ew_lent/stock_lent"][1] > 1.05 or gr["ew_whole/stock_whole"][1] > 1.05:
            guard_fail_ew = True
        if gr["w_lent/stock_lent"][1] > 1.05 or gr["w_whole/stock_whole"][1] > 1.05:
            guard_fail_w = True

    ew_lent_rss = median(p["ew_lent"]["rss_kb"] / p["stock_lent"]["rss_kb"] for p in wiki)
    ew_whole_rss = median(p["ew_whole"]["rss_kb"] / p["stock_whole"]["rss_kb"] for p in wiki)
    w_lent_rss = median(p["w_lent"]["rss_kb"] / p["stock_lent"]["rss_kb"] for p in wiki)
    w_whole_rss = median(p["w_whole"]["rss_kb"] / p["stock_whole"]["rss_kb"] for p in wiki)

    ew_improves = improves("ew_whole/stock_whole") or improves("ew_lent/stock_lent")
    ew_adds_over_w = (beats("ew_whole/w_whole") or beats("ew_lent/w_lent")) and not (
        adverse_api("ew_whole/w_whole") or adverse_api("ew_lent/w_lent")
    )
    if ew_improves and ew_adds_over_w:
        if (
            adverse_api("ew_whole/stock_whole")
            or adverse_wall("ew_whole/stock_whole")
            or adverse_api("ew_lent/stock_lent")
            or adverse_wall("ew_lent/stock_lent")
        ):
            return "WALL-OR-WHOLE-CONFLICT"
        if guard_fail_ew:
            return "GUARD-CONFLICT"
        if ew_lent_rss > 1.05 or ew_whole_rss > 1.05:
            return "MEMORY-CONFLICT"
        return "DEVELOP-EW"

    w_improves = improves("w_whole/stock_whole") or improves("w_lent/stock_lent")
    if w_improves:
        if (
            adverse_api("w_whole/stock_whole")
            or adverse_wall("w_whole/stock_whole")
            or adverse_api("w_lent/stock_lent")
            or adverse_wall("w_lent/stock_lent")
        ):
            return "WALL-OR-WHOLE-CONFLICT"
        if guard_fail_w:
            return "GUARD-CONFLICT"
        if w_lent_rss > 1.05 or w_whole_rss > 1.05:
            return "MEMORY-CONFLICT"
        return "DEVELOP-W-ONLY"

    if (
        r_api["ew_whole/stock_whole"][1] > 0.98
        and r_api["ew_lent/stock_lent"][1] > 0.98
        and r_api["w_whole/stock_whole"][1] > 0.98
        and r_api["w_lent/stock_lent"][1] > 0.98
    ):
        return "RETIRE"
    return "UNRESOLVED"


def report(by_corpus: dict[str, list[dict[str, dict]]]) -> None:
    wiki = by_corpus["wikidata"]
    for arm in ARMS:
        vals = [p[arm] for p in wiki]
        api = median(v["api_s"] for v in vals)
        wall = median(v["wall"] for v in vals)
        rss = median(v["rss_kb"] for v in vals) / 1024.0
        print(
            f"wikidata {arm:12s} 10T wall={1000*wall:7.3f} ms  api={1000*api:7.3f} ms "
            f"({0.838800784/api:5.3f} GB/s)  RSS={rss:6.2f} MiB"
        )
    for metric in ("api_s", "wall", "cpu", "rss_kb"):
        for name, (pt, lo, hi) in ratios_for(wiki, metric).items():
            print(f"wikidata {metric:6s} {name:20s} {pt:.5f} [{lo:.5f}, {hi:.5f}]")
    for g in GUARDS:
        if g in by_corpus:
            gr = ratios_for(by_corpus[g], "api_s")
            for k in (
                "ew_lent/stock_lent",
                "w_lent/stock_lent",
                "ew_whole/stock_whole",
                "w_whole/stock_whole",
            ):
                pt, lo, hi = gr[k]
                print(f"guard {g:8s} api_s {k:20s} {pt:.5f} [{lo:.5f}, {hi:.5f}]")
    print("VERDICT", decision(by_corpus))


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bundle", nargs="?", type=Path)
    p.add_argument("pin")
    p.add_argument("--carry", action="store_true")
    args = p.parse_args()
    if args.carry == bool(args.bundle):
        p.error("use --carry PIN or BUNDLE PIN")
    plan = json.loads(REG.read_text(encoding="utf-8"))
    coop.validate(plan)
    require(not cm.validate_measure(plan), "invalid grid")
    carry(plan, args.pin)
    if args.bundle:
        report(verify(args.bundle, plan, args.pin))


if __name__ == "__main__":
    main()
