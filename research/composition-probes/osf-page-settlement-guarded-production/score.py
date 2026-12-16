#!/usr/bin/env python3
"""Verify and score the cooperative i9 bundle for bench-osf-settled-guarded-i9."""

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

RECIPE = "bench-osf-settled-guarded-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")

EXPECTED_HASH = {
    "wikidata": "0bb184f44d120804",
    "text": "fc777964fd9417b8",
    "runs": "2327458fba6bc7db",
    "random": "bb2c86aa2b3fdab2",
}
EXPECTED_ARMS = {
    "stock-whole",
    "settle-whole",
    "selfdesc-whole",
    "composed-whole",
    "stock-lent",
    "composed-lent",
}
EXPECTED_THREADS = (10,)
GUARDS = ("text", "runs", "random")
WIKIDATA_X4_BYTES = 838_800_784


def require(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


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
            "page_cursor.rs",
            "selfdesc16.rs",
            "live_stock.rs",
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


def verify(bundle: Path, plan: dict, pin: str) -> dict[tuple[str, int], list[dict[str, dict]]]:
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
            last["attempt"],
            identity["registration"],
            plan["batches"] - 1,
            plan["batches"],
        ),
        "not final",
    )
    rows = coop.verify(bundle, plan, identity)
    m = plan["measure"]
    expected_rounds = plan["batches"] * plan["rounds_per_batch"]
    grid: dict[tuple[str, int, int, int], dict[str, dict]] = defaultdict(dict)

    for b, row in enumerate(rows):
        machine = row["machine"]
        env = machine.get("env") or {}
        require(
            env.get("cores") == 10 and len(env.get("cpus_allowed") or []) == 20,
            "not unrestricted 10-core/20-CPU i9 topology",
        )
        require(
            (env.get("cpu_quota") or {}).get("state") == "unlimited",
            "CPU quota active; direct placement requires unlimited quota",
        )
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(
                bool(re.fullmatch("[0-9a-f]{64}", sha)) and m["builds"].get(path, sha) == sha,
                "executable digest mismatch",
            )
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        for s in row["samples"]:
            require(s["file"] in m["files"], f"unexpected corpus path {s['file']}")
            stem = Path(s["file"]).stem
            require(stem in EXPECTED_HASH, f"unexpected corpus stem {stem}")
            require(
                s["termination"] == "success" and s["hash"] == EXPECTED_HASH[stem],
                f"wrong hash or error on {stem}",
            )
            arm = s["arm"].split("@")[0]
            require(arm in EXPECTED_ARMS, f"unexpected arm {arm}")
            keys = ("api_s", "read_s", "last_byte_s", "wall", "cpu", "rss_kb")
            if arm.endswith("-whole"):
                keys = (*keys, "verify_s")
            for key in keys:
                x = s.get(key)
                require(type(x) in (float, int) and math.isfinite(x) and x > 0, f"invalid {key}")
            end = s["read_s"] + s["api_s"] + (s["verify_s"] if arm.endswith("-whole") else 0.0)
            require(end <= s["wall"] + 0.0001, "impossible timing")
            grid[(stem, s["threads"], b, s["round"])][arm] = s

    by_cell: dict[tuple[str, int], list[dict[str, dict]]] = {}
    for stem in EXPECTED_HASH:
        for t in EXPECTED_THREADS:
            cell_keys = sorted(k for k in grid if k[0] == stem and k[1] == t)
            require(len(cell_keys) == expected_rounds, f"incomplete pairs for {stem}/{t}T")
            pairs = []
            for k in cell_keys:
                require(set(grid[k]) == EXPECTED_ARMS, f"incomplete arms for {k}")
                pairs.append(grid[k])
            by_cell[(stem, t)] = pairs
    return by_cell


def whole_ratios(pairs: list[dict[str, dict]], metric: str) -> dict[str, tuple[float, float, float]]:
    def rel(a: str, b: str) -> list[float]:
        return [p[f"{a}-whole"][metric] / p[f"{b}-whole"][metric] for p in pairs]

    out = {
        f"{a}/{b}": cd.geo_ci(rel(a, b))
        for a, b in (
            ("settle", "stock"),
            ("selfdesc", "stock"),
            ("composed", "stock"),
            ("composed", "selfdesc"),
            ("composed", "settle"),
        )
    }
    out["interaction"] = cd.geo_ci(
        [
            (p["composed-whole"][metric] * p["stock-whole"][metric])
            / (p["settle-whole"][metric] * p["selfdesc-whole"][metric])
            for p in pairs
        ]
    )
    return out


def lent_ratios(pairs: list[dict[str, dict]], metric: str) -> dict[str, tuple[float, float, float]]:
    return {
        "composed/stock": cd.geo_ci(
            [p["composed-lent"][metric] / p["stock-lent"][metric] for p in pairs]
        )
    }


def _passes_guards(
    by_cell: dict[tuple[str, int], list[dict[str, dict]]], cand: str
) -> tuple[bool, bool]:
    """Return (guards_ok, memory_ok) across all corpora, modes for `cand`, and thread counts."""
    guards_ok = True
    memory_ok = True
    modes = ("whole", "lent") if cand == "composed" else ("whole",)
    for stem in EXPECTED_HASH:
        for t in EXPECTED_THREADS:
            pairs = by_cell[(stem, t)]
            for mode in modes:
                rss_med = median(
                    p[f"{cand}-{mode}"]["rss_kb"] / p[f"stock-{mode}"]["rss_kb"] for p in pairs
                )
                if rss_med > 1.05:
                    memory_ok = False
                if stem in GUARDS:
                    ratios = whole_ratios(pairs, "wall") if mode == "whole" else lent_ratios(pairs, "wall")
                    _, lo, _ = ratios[f"{cand}/stock"]
                    if lo > 1.02:
                        guards_ok = False
    return guards_ok, memory_ok


def decision(by_cell: dict[tuple[str, int], list[dict[str, dict]]]) -> str:
    w10 = by_cell[("wikidata", 10)]
    w10_whole_api = whole_ratios(w10, "api_s")
    w10_whole_wall = whole_ratios(w10, "wall")
    w10_lent_api = lent_ratios(w10, "api_s")
    w10_lent_wall = lent_ratios(w10, "wall")

    def improves(r: tuple[float, float, float], thr: float) -> bool:
        return r[0] <= thr and r[2] < 1.0

    def adverse(r: tuple[float, float, float]) -> bool:
        return r[1] > 1.0

    conflicts: list[str] = []

    # 1. Composed (`settle + selfdesc`) must clear over stock AND show established incremental
    #    gains over BOTH `selfdesc` alone (settlement pays its way) and `settle` alone.
    comp_ok = (
        improves(w10_whole_api["composed/stock"], 0.97)
        and w10_whole_api["composed/selfdesc"][2] < 1.0
        and w10_whole_api["composed/settle"][2] < 1.0
        and not adverse(w10_whole_wall["composed/stock"])
        and not adverse(w10_whole_wall["composed/selfdesc"])
        and not adverse(w10_lent_api["composed/stock"])
        and not adverse(w10_lent_wall["composed/stock"])
    )
    if comp_ok:
        g_ok, m_ok = _passes_guards(by_cell, "composed")
        if m_ok and g_ok:
            return "ADVANCE-COMPOSED"
        conflicts.append("MEMORY-CONFLICT" if not m_ok else "GUARD-CONFLICT")

    # 2. If settlement does not add incrementally over `selfdesc` (or `composed` trips a guard),
    #    evaluate `selfdesc` alone without masking it behind `composed`.
    sd_ok = improves(w10_whole_api["selfdesc/stock"], 0.97) and not adverse(
        w10_whole_wall["selfdesc/stock"]
    )
    if sd_ok:
        g_ok, m_ok = _passes_guards(by_cell, "selfdesc")
        if m_ok and g_ok:
            return "ADVANCE-SELFDESC"
        conflicts.append("MEMORY-CONFLICT" if not m_ok else "GUARD-CONFLICT")

    # 3. If `selfdesc` fails a guard (or is null), evaluate guarded `settle` alone.
    set_ok = improves(w10_whole_api["settle/stock"], 0.98) and not adverse(
        w10_whole_wall["settle/stock"]
    )
    if set_ok:
        g_ok, m_ok = _passes_guards(by_cell, "settle")
        if m_ok and g_ok:
            return "ADVANCE-SETTLE"
        conflicts.append("MEMORY-CONFLICT" if not m_ok else "GUARD-CONFLICT")

    if conflicts:
        return conflicts[0]

    if (
        w10_whole_api["composed/stock"][1] > 0.98
        and w10_whole_api["selfdesc/stock"][1] > 0.98
        and w10_whole_api["settle/stock"][1] > 0.98
    ):
        return "RETIRE"
    return "UNRESOLVED"


def report(by_cell: dict[tuple[str, int], list[dict[str, dict]]]) -> None:
    for stem in ("wikidata", *GUARDS):
        for t in EXPECTED_THREADS:
            pairs = by_cell[(stem, t)]
            print(f"=== {stem} {t}T whole ===")
            for arm in ("stock", "settle", "selfdesc", "composed"):
                vals = [p[f"{arm}-whole"] for p in pairs]
                api = median(v["api_s"] for v in vals)
                wall = median(v["wall"] for v in vals)
                cpu = median(v["cpu"] for v in vals)
                rss = median(v["rss_kb"] for v in vals) / 1024.0
                extra = (
                    f" api_gbs={WIKIDATA_X4_BYTES / (api * 1e9):.3f}"
                    f" wall_gbs={WIKIDATA_X4_BYTES / (wall * 1e9):.3f}"
                    if stem == "wikidata"
                    else ""
                )
                print(
                    f"  {arm:8s} api={1000*api:.3f} ms wall={1000*wall:.3f} ms"
                    f" cpu={1000*cpu:.1f} ms rss={rss:.2f} MiB{extra}"
                )
            for metric in ("api_s", "wall", "cpu", "rss_kb"):
                for name, (pt, lo, hi) in whole_ratios(pairs, metric).items():
                    print(f"  {metric:6s} {name:18s} {pt:.5f} [{lo:.5f}, {hi:.5f}]")
            print(f"=== {stem} {t}T lent ===")
            for arm in ("stock", "composed"):
                vals = [p[f"{arm}-lent"] for p in pairs]
                api = median(v["api_s"] for v in vals)
                wall = median(v["wall"] for v in vals)
                cpu = median(v["cpu"] for v in vals)
                rss = median(v["rss_kb"] for v in vals) / 1024.0
                print(
                    f"  {arm:8s} api={1000*api:.3f} ms wall={1000*wall:.3f} ms"
                    f" cpu={1000*cpu:.1f} ms rss={rss:.2f} MiB"
                )
            for metric in ("api_s", "wall", "cpu", "rss_kb"):
                for name, (pt, lo, hi) in lent_ratios(pairs, metric).items():
                    print(f"  {metric:6s} {name:18s} {pt:.5f} [{lo:.5f}, {hi:.5f}]")
    print("VERDICT", decision(by_cell))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("bundle", nargs="?", type=Path)
    ap.add_argument("pin")
    ap.add_argument("--carry", action="store_true")
    args = ap.parse_args()
    if args.carry == bool(args.bundle):
        ap.error("use --carry PIN or BUNDLE PIN")
    plan = json.loads(REG.read_text(encoding="utf-8"))
    coop.validate(plan)
    require(not cm.validate_measure(plan), "invalid grid")
    carry(plan, args.pin)
    if args.bundle:
        report(verify(args.bundle, plan, args.pin))


if __name__ == "__main__":
    main()
