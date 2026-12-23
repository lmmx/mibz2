#!/usr/bin/env python3
"""Verify and score the final bench-direct-output-hugetlb-i9 physical evidence bundle.

Checks registration digest, pin identity, roles, finality, batch checksums, grid
completeness, carry invariance, exact output hashes/byte counts, THP policy consistency,
GLIBC_TUNABLES arm assignment, direct-route verification, page faults, system time, RSS,
VmPeak, AnonHugePages, and paired geometric ratios with 95% Student-t intervals.
"""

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
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "bench"))
import cooperative as coop  # noqa: E402
import coop_decoder as cd  # noqa: E402
import coop_measure as cm  # noqa: E402
import primary_tradeoff as pt  # noqa: E402

RECIPE = "bench-direct-output-hugetlb-i9"
REG = ROOT / "bench/cooperative" / (RECIPE + ".json")

# Wikidata is expanded 4x in-memory inside every child (838,800,784 B, matching #3437).
EXPECT_HASH = {
    "wikidata": "0bb184f44d120804",
    "text-x8": "826eacf18008d332",
    "text": "fc777964fd9417b8",
    "random": "bb2c86aa2b3fdab2",
}
EXPECT_BYTES = {
    "wikidata": 838_800_784,
    "text-x8": 63_501_400,
    "text": 7_937_675,
    "random": 2_000_000,
}

PRIMARY = ("wikidata", 10)
HUGETLB_ARMS = {"direct-hugetlb"}
CONTRAST = "direct-hugetlb/direct-plain"
CONTRASTS = ((CONTRAST, "direct-plain", "direct-hugetlb"),)


def require(ok: bool, message: str) -> None:
    if not ok:
        raise ValueError(message)


def arm_short(arm: str) -> str:
    return arm.split("@", 1)[0]


def carry(plan: dict, pin: str) -> None:
    require(bool(re.fullmatch("[0-9a-f]{40}", pin)), "expected a full 40-hex SHA")
    src = ["src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "examples"]
    harness = [
        "bench/" + n + ".py"
        for n in ("cooperative", "coop_measure", "coop_decoder", "primary_tradeoff")
    ]
    probe = HERE.relative_to(ROOT)
    frozen = [probe / f for f in ("stage.py", "child.sh")]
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
            str(probe / "stage.py"),
            str(probe / "child.sh"),
            str(probe / "score.py"),
            *harness,
            str(REG.relative_to(ROOT)),
        ],
        cwd=ROOT,
        check=True,
    )
    print("Carried inputs", pin, coop.registration_digest(plan))


def _pos_num(v: object) -> bool:
    return type(v) in (float, int) and math.isfinite(v) and v > 0


def _nonneg_num(v: object) -> bool:
    return type(v) in (float, int) and math.isfinite(v) and v >= 0


def verify(bundle: Path, plan: dict, pin: str) -> dict:
    def read(name: str) -> dict:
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
    short_arms = [arm_short(a) for a in m["arms"]]

    cells: dict[tuple[str, int], dict[tuple[int, int], dict[str, dict]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    thp_seen: set[tuple[str, str]] = set()

    for b, row in enumerate(rows):
        machine = row["machine"]
        require(machine["files"] == m["files"], "corpus digest mismatch")
        for path in [m["ab"], *m["builds"]]:
            sha = machine["executables"][path]
            require(
                bool(re.fullmatch("[0-9a-f]{64}", sha)) and m["builds"].get(path, sha) == sha,
                f"executable digest mismatch on {path}",
            )
        require(row["effort_seconds"] <= plan["batch_seconds"], "batch overrun")
        samples = row["samples"]
        raw = row.get("raw")
        require(isinstance(raw, list) and len(raw) == len(samples), "raw/samples mismatch")

        for s, r in zip(samples, raw):
            name = Path(s["file"]).stem
            short = arm_short(s["arm"])
            require(
                r.get("round") == s["round"]
                and r.get("arm") == s["arm"]
                and r.get("threads") == s["threads"]
                and r.get("corpus") == name,
                f"raw record mismatch on {name} round {s['round']}",
            )
            require(
                s["termination"] == "success"
                and s["hash"] == EXPECT_HASH[name]
                and r.get("out") == EXPECT_BYTES[name],
                f"failed run or wrong bytes/hash on {name} {short}",
            )
            spans = ("read_s", "api_s", "verify_s")
            for key in (*spans, "wall", "cpu", "rss_kb"):
                require(_pos_num(s.get(key)), f"invalid {key} on {name} {short}")
            require(
                sum(s[k] for k in spans) <= s["wall"] + 0.000052,
                f"impossible timing spans on {name} {short}",
            )
            for key in ("user_s", "sys_s", "minflt", "majflt", "anon_huge_kib"):
                require(_nonneg_num(r.get(key)), f"missing/invalid raw {key} on {name} {short}")
            for key in ("vm_hwm_kib", "vm_peak_kib"):
                require(_pos_num(r.get(key)), f"missing/invalid raw {key} on {name} {short}")

            want_tun = "glibc.malloc.hugetlb=1" if short in HUGETLB_ARMS else ""
            require(
                r.get("glibc_tunables") == want_tun,
                f"wrong GLIBC_TUNABLES on {short}: {r.get('glibc_tunables')!r} != {want_tun!r}",
            )
            used = r.get("used_direct")
            require(isinstance(used, bool), f"missing route on {name} {short}: {used!r}")
            require(
                used or (name, s["threads"]) != PRIMARY,
                f"direct route refused on primary {name} {s['threads']}T {short}",
            )
            thp = (str(r.get("thp_enabled", "")), str(r.get("thp_defrag", "")))
            require(all(thp) and "unknown" not in thp, f"missing THP policy: {thp}")
            thp_seen.add(thp)

            merged = dict(s)
            for key in (
                "user_s",
                "sys_s",
                "minflt",
                "majflt",
                "vm_hwm_kib",
                "vm_peak_kib",
                "anon_huge_kib",
                "used_direct",
            ):
                merged[key] = r[key]
            cells[name, s["threads"]][b, s["round"]][short] = merged

    require(len(thp_seen) == 1, f"THP policy changed across runs: {thp_seen}")
    thp_enabled, thp_defrag = next(iter(thp_seen))

    arm_medians: dict[tuple[str, int], dict[str, dict]] = {}
    contrasts: dict[str, dict[tuple[str, int], dict]] = {c[0]: {} for c in CONTRASTS}

    for cell_key, pairs in sorted(cells.items()):
        ordered_pairs = [pairs[k] for k in sorted(pairs)]
        for pair in ordered_pairs:
            require(
                set(pair) == set(short_arms),
                f"incomplete pair on {cell_key}: {sorted(pair)}",
            )
            routes = {pair[a]["used_direct"] for a in short_arms}
            require(len(routes) == 1, f"route differs between arms on {cell_key}: {routes}")
        arm_medians[cell_key] = {}
        for a in short_arms:
            xs = [p[a] for p in ordered_pairs]
            arm_medians[cell_key][a] = {
                "n": len(xs),
                "api_ms": median(x["api_s"] for x in xs) * 1e3,
                "wall_ms": median(x["wall"] for x in xs) * 1e3,
                "cpu_ms": median(x["cpu"] for x in xs) * 1e3,
                "user_ms": median(x["user_s"] for x in xs) * 1e3,
                "sys_ms": median(x["sys_s"] for x in xs) * 1e3,
                "minflt": median(x["minflt"] for x in xs),
                "majflt": median(x["majflt"] for x in xs),
                "rss_mib": median(x["rss_kb"] for x in xs) / 1024.0,
                "vm_hwm_mib": median(x["vm_hwm_kib"] for x in xs) / 1024.0,
                "vm_peak_mib": median(x["vm_peak_kib"] for x in xs) / 1024.0,
                "anon_huge_mib": median(x["anon_huge_kib"] for x in xs) / 1024.0,
            }
        for cname, base_arm, cand_arm in CONTRASTS:
            contrasts[cname][cell_key] = _pair_stats(
                [p[base_arm] for p in ordered_pairs],
                [p[cand_arm] for p in ordered_pairs],
            )

    return {
        "thp_enabled": thp_enabled,
        "thp_defrag": thp_defrag,
        "arms": short_arms,
        "medians": arm_medians,
        "contrasts": contrasts,
    }


def _pair_stats(base_rows: list[dict], cand_rows: list[dict]) -> dict:
    out: dict = {}
    for key in ("api_s", "wall", "cpu"):
        ratios = [y[key] / x[key] for x, y in zip(base_rows, cand_rows)]
        g, lo, hi = cd.geo_ci(ratios)
        out[key] = dict(
            point=g,
            lo=lo,
            hi=hi,
            base=median(x[key] for x in base_rows),
            cand=median(x[key] for x in cand_rows),
        )
    # System time and minor faults can occasionally be zero on tiny files; guard ratios safely
    for key in ("sys_s", "minflt"):
        if all(x[key] > 0 and y[key] > 0 for x, y in zip(base_rows, cand_rows)):
            ratios = [y[key] / x[key] for x, y in zip(base_rows, cand_rows)]
            g, lo, hi = cd.geo_ci(ratios)
        else:
            mb = median(x[key] for x in base_rows)
            mc = median(x[key] for x in cand_rows)
            g = (mc / mb) if mb > 0 else float("nan")
            lo = hi = g
        out[key] = dict(
            point=g,
            lo=lo,
            hi=hi,
            base=median(x[key] for x in base_rows),
            cand=median(x[key] for x in cand_rows),
        )
    rb = [x["rss_kb"] / 1024.0 for x in base_rows]
    rc = [x["rss_kb"] / 1024.0 for x in cand_rows]
    pb = [x["vm_peak_kib"] / 1024.0 for x in base_rows]
    pc = [x["vm_peak_kib"] / 1024.0 for x in cand_rows]
    out["rss"] = median(rc) / median(rb)
    out["rss_delta_mib"] = median(rc) - median(rb)
    out["rss_worst_mib"] = max(rc) - min(rb)
    out["vm_peak_delta_mib"] = median(pc) - median(pb)
    return out


def classify_contrast(cells: dict[tuple[str, int], dict]) -> tuple[str, list[str]]:
    """Frozen mechanism verdict for one candidate/baseline contrast."""
    p = cells[PRIMARY]
    notes: list[str] = []
    if p["api_s"]["lo"] > 1.0:
        return "SLOWER", ["primary Wikidata x4 10T API slower beyond noise"]
    if p["api_s"]["hi"] >= 1.0:
        return "NOT-ESTABLISHED", ["primary Wikidata x4 10T API 95% CI includes 1.0"]

    primary_cells = {k: v for k, v in cells.items() if k[0] != "random"}
    flags: set[str] = set()
    for metric in ("api_s", "wall"):
        pt_cells = [
            dict(corpus="text" if name == "text-x8" else name, threads=t, **v[metric])
            for (name, t), v in primary_cells.items()
        ]
        status, lines = pt.assess(pt_cells)
        notes.append(f"primary {metric}: {status}")
        notes.extend(lines)
        if status == "owner":
            flags.add("OWNER-GUARD")
        for (name, t), v in cells.items():
            if name != "random":
                continue
            g = v[metric]["point"]
            if g > 1.10:
                flags.add("OWNER-RANDOM")
            elif g > 1.05:
                gains = [1 - c["point"] for c in pt_cells if c["threads"] == t and c["hi"] < 1]
                exc = g <= 1.06 and bool(gains) and all(c["lo"] <= 1 for c in pt_cells)
                if not exc and max(gains, default=0) < 2 * (g - 1):
                    flags.add("DEFER-RANDOM")
    if any(v["rss"] > 1.10 for v in cells.values()):
        substantial = p["api_s"]["hi"] < 1.0 and p["api_s"]["point"] <= 0.95
        if substantial and max(v["rss_worst_mib"] for v in cells.values()) <= 64.0:
            notes.append("RSS >10% accepted by rule 4 (<=64 MiB, >=5% primary gain)")
        else:
            flags.add("WEIGH-MEMORY")

    if flags:
        return "GAIN-WITH-GUARDS:" + ",".join(sorted(flags)), notes
    return "ESTABLISHED-GAIN", notes


def report(res: dict) -> None:
    print(f"THP policy: enabled={res['thp_enabled']} defrag={res['thp_defrag']}")
    print("\n## Per-arm medians")
    print(
        "| file | T | arm | API ms | API GB/s | wall ms | user ms | sys ms | "
        "minflt | RSS MiB | VmPeak MiB | AnonHuge MiB |"
    )
    print("|---|--:|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|")
    for (name, t), amap in sorted(res["medians"].items()):
        for a in res["arms"]:
            m = amap[a]
            rate = (
                f"{(EXPECT_BYTES[name] / 1e9) / (m['api_ms'] / 1e3):.3f}"
                if name == "wikidata"
                else "-"
            )
            print(
                f"| {name} | {t} | {a} | {m['api_ms']:.2f} | {rate} | {m['wall_ms']:.2f} | "
                f"{m['user_ms']:.1f} | {m['sys_ms']:.1f} | {m['minflt']:.0f} | "
                f"{m['vm_hwm_mib']:.1f} | {m['vm_peak_mib']:.1f} | {m['anon_huge_mib']:.1f} |"
            )

    print("\n## Paired contrasts (Wikidata x4 10T primary + guards)")
    for cname, _, _ in CONTRASTS:
        cells = res["contrasts"][cname]
        status, notes = classify_contrast(cells)
        p = cells[PRIMARY]
        print(f"\n### {cname} -> **{status}**")
        print(
            "| file | T | API ratio [95% CI] | wall ratio [95% CI] | sys ratio | minflt ratio | RSS % (Δ, worst MiB) | Δ VmPeak MiB |"
        )
        print("|---|--:|---|---|---|---|---|---|")
        for (name, t), v in sorted(cells.items()):
            fa = f"{v['api_s']['base'] * 1e3:.2f}→{v['api_s']['cand'] * 1e3:.2f} {v['api_s']['point']:.4f} [{v['api_s']['lo']:.4f},{v['api_s']['hi']:.4f}]"
            fw = f"{v['wall']['point']:.4f} [{v['wall']['lo']:.4f},{v['wall']['hi']:.4f}]"
            fs = f"{v['sys_s']['base'] * 1e3:.0f}→{v['sys_s']['cand'] * 1e3:.0f} ({v['sys_s']['point']:.3f})"
            ff = f"{v['minflt']['base']:.0f}→{v['minflt']['cand']:.0f} ({v['minflt']['point']:.3f})"
            fr = f"{v['rss'] - 1:+.2%} ({v['rss_delta_mib']:+.1f}, {v['rss_worst_mib']:+.1f})"
            print(
                f"| {name} | {t} | {fa} | {fw} | {fs} | {ff} | {fr} | {v['vm_peak_delta_mib']:+.1f} |"
            )
        if notes:
            print("Notes:", "; ".join(notes))
        delta_ms = (p["api_s"]["base"] - p["api_s"]["cand"]) * 1e3
        print(
            f"Primary API delta: {delta_ms:+.2f} ms (base {p['api_s']['base'] * 1e3:.2f} -> cand {p['api_s']['cand'] * 1e3:.2f} ms)"
        )
        print(trap_split(p))


def trap_split(p: dict) -> str:
    """Descriptive only (not part of the verdict): kernel time saved per eliminated fault.

    Zeroing is paid per byte under either page size, so system time saved per fault removed
    prices the trap (entry, walk, accounting) beside the zeroing that remains.
    """
    d_sys = (p["sys_s"]["base"] - p["sys_s"]["cand"]) * 1e3
    d_flt = p["minflt"]["base"] - p["minflt"]["cand"]
    per = f"{d_sys * 1e3 / d_flt:.3f} us per fault removed" if d_flt > 0 else "no faults removed"
    left = p["sys_s"]["cand"] * 1e3
    return f"Trap split: sys {d_sys:+.1f} ms over {d_flt:+.0f} faults ({per}); {left:.1f} ms sys remains"


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bundle", nargs="?", type=Path)
    p.add_argument("pin")
    p.add_argument("--carry", action="store_true")
    args = p.parse_args()
    if args.carry == bool(args.bundle):
        p.error("use --carry PIN or BUNDLE PIN")
    plan = json.loads(REG.read_text())
    coop.validate(plan)
    require(not cm.validate_measure(plan), "invalid measure grid")
    carry(plan, args.pin)
    if args.bundle:
        report(verify(args.bundle, plan, args.pin))


if __name__ == "__main__":
    main()
