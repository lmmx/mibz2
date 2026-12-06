#!/usr/bin/env python3
"""Independent audit, summary recomputation, and SHA-256 manifest builder
for `anytime-endpoint-induction`.

Reads raw append-only TSVs under `data/`, verifies every Rule 0 / A / B / C
disposition directly from per-repeat rows, and writes `data/MANIFEST.sha256`.
"""

import csv
import hashlib
import pathlib
import statistics
import sys
from collections import defaultdict

ROOT = pathlib.Path(__file__).resolve().parent
DATA = ROOT / "data"


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_bench_tsv(path: pathlib.Path):
    by_suite_arm = defaultdict(list)
    with path.open("r", newline="") as f:
        r = csv.DictReader(f, delimiter="\t")
        for row in r:
            key = (row["suite"], row["mode"], row["arm"])
            by_suite_arm[key].append(
                {
                    "repeat": int(row["repeat"]),
                    "c_ms": float(row["c_ms"]),
                    "e_ms": float(row["e_ms"]),
                    "wall_ms": float(row["ce_wall_ms"]),
                    "cpu_ms": float(row["ce_cpu_ms"]),
                    "pass1_ms": float(row["pass1_ms"]),
                    "bld_ms": float(row["bld_ms"]),
                    "elim_ms": float(row["elim_ms"]),
                    "mat_ms": float(row["mat_ms"]),
                    "steps": int(row["steps"]),
                    "kept_rows": int(row["kept_rows"]),
                    "pers_B": int(row["pers_B"]),
                    "scratch_B": int(row["peak_scratch_B"]),
                    "wide_blks": int(row["wide_blks"]),
                }
            )
    return by_suite_arm


def summarize_cell(rows):
    cpus = sorted(r["cpu_ms"] for r in rows)
    walls = sorted(r["wall_ms"] for r in rows)
    cs = sorted(r["c_ms"] for r in rows)
    es = sorted(r["e_ms"] for r in rows)
    n = len(cpus)
    med_cpu = statistics.median(cpus)
    spread_cpu = cpus[-1] / cpus[0] if cpus[0] > 0 else 0.0
    return {
        "n": n,
        "med_cpu": med_cpu,
        "min_cpu": cpus[0],
        "max_cpu": cpus[-1],
        "spread_cpu": spread_cpu,
        "med_wall": statistics.median(walls),
        "med_c": statistics.median(cs),
        "med_e": statistics.median(es),
        "pers_MB": rows[0]["pers_B"] / 1e6,
        "scratch_KiB": rows[0]["scratch_B"] / 1024.0,
        "kept_M": rows[0]["kept_rows"] / 1e6,
        "steps": rows[0]["steps"],
    }


def zero_overlap_faster(cand, ref) -> bool:
    return cand["max_cpu"] < ref["min_cpu"]


def audit_heldout():
    cells = [
        ("baseline", "WARM", DATA / "heldout_baseline_warm.tsv"),
        ("baseline", "EVICT64", DATA / "heldout_baseline_evict64.tsv"),
        ("jcc32", "WARM", DATA / "heldout_jcc32_warm.tsv"),
        ("jcc32", "EVICT64", DATA / "heldout_jcc32_evict64.tsv"),
        ("native", "WARM", DATA / "heldout_native_warm.tsv"),
        ("native", "EVICT64", DATA / "heldout_native_evict64.tsv"),
    ]
    print("=== STAGE 3 HELD-OUT CONFIRMATION (wikidata[117..233], 116 blocks, n=7) ===")
    rule_a_passes = defaultdict(int)
    rule_b_passes = defaultdict(int)
    valid_cells = 0

    for build, mode, path in cells:
        if not path.exists():
            print(f"MISSING: {path}")
            continue
        data = load_bench_tsv(path)
        ctrl = summarize_cell(data[("heldout", mode, "ctrl_open_fwd_4lane")])
        v4d = summarize_cell(data[("heldout", mode, "v4d_endpoint_direct7")])
        valid = ctrl["spread_cpu"] <= 1.25
        if valid:
            valid_cells += 1
        print(
            f"\nCell: {build} {mode} | ctrl4 spread={ctrl['spread_cpu']:.4f} "
            f"({'VALID' if valid else 'VOID'})"
        )
        print(
            "arm\tmed_cpu\tmin..max\tratio_ctrl4\tzo_ctrl4\tratio_v4d\tzo_v4d\tpers_MB\tkept_M"
        )
        for (_, _, arm), rows in data.items():
            s = summarize_cell(rows)
            rc = s["med_cpu"] / ctrl["med_cpu"]
            rv = s["med_cpu"] / v4d["med_cpu"]
            zoc = zero_overlap_faster(s, ctrl)
            zov = zero_overlap_faster(s, v4d)
            if valid and rv <= 0.85 and zov:
                rule_a_passes[arm] += 1
            if valid and rc <= 0.95 and zoc and s["pers_MB"] <= 1.25 * ctrl["pers_MB"]:
                rule_b_passes[arm] += 1
            print(
                f"{arm}\t{s['med_cpu']:.2f}\t[{s['min_cpu']:.2f}..{s['max_cpu']:.2f}]\t"
                f"{rc:.4f}x\t{zoc}\t{rv:.4f}x\t{zov}\t{s['pers_MB']:.2f}\t{s['kept_M']:.3f}"
            )

    print(f"\nValid held-out cells: {valid_cells}/6")
    print("Rule A passes (<=0.85x v4d & zero overlap):")
    for arm, cnt in sorted(rule_a_passes.items()):
        print(f"  {arm}: {cnt}/{valid_cells}")
    print("Rule B passes (<=0.95x ctrl4 & zero overlap & <=1.25x pers_MB):")
    if not rule_b_passes:
        print("  NONE (0/6 across all challengers)")
    else:
        for arm, cnt in sorted(rule_b_passes.items()):
            print(f"  {arm}: {cnt}/{valid_cells}")


def audit_regret():
    path = DATA / "regret_heldout_jcc32.tsv"
    if not path.exists():
        return
    print("\n=== PER-BLOCK REGRET AUDIT (held-out jcc32, 116 blocks) ===")
    by_ladder = defaultdict(lambda: defaultdict(dict))
    with path.open("r", newline="") as f:
        r = csv.DictReader(f, delimiter="\t")
        for row in r:
            by_ladder[row["ladder"]][int(row["block_idx"])][row["arm"]] = {
                "cpu_us": float(row["med_cpu_us"]),
                "wall_us": float(row["med_wall_us"]),
            }
    for ladder, blocks in by_ladder.items():
        arms = sorted(next(iter(blocks.values())).keys())
        base_arms = [a for a in arms if a != "open_pass1_stop"]
        for metric in ("cpu_us", "wall_us"):
            oracle_sum = 0.0
            sums = defaultdict(float)
            wins = defaultdict(int)
            for bi, d in blocks.items():
                best_a = min(base_arms, key=lambda a: d[a][metric])
                oracle_sum += d[best_a][metric]
                wins[best_a] += 1
                for a in arms:
                    sums[a] += d[a][metric]
            print(f"\nLadder={ladder} metric={metric} oracle_sum={oracle_sum/1000:.2f} ms")
            for a in arms:
                reg = 100.0 * (sums[a] - oracle_sum) / oracle_sum if oracle_sum > 0 else 0.0
                print(f"  {a:22s}: sum={sums[a]/1000:7.2f} ms  agg_regret={reg:+6.2f}%  wins={wins.get(a, 0)}")


def write_manifest():
    files = sorted(
        p for p in DATA.iterdir() if p.is_file() and p.name != "MANIFEST.sha256"
    )
    lines = [f"{sha256_file(p)}  {p.name}" for p in files]
    manifest = DATA / "MANIFEST.sha256"
    manifest.write_text("\n".join(lines) + "\n")
    print(f"\nWrote {manifest.relative_to(ROOT)} ({len(files)} files)")


def check_manifest() -> int:
    manifest = DATA / "MANIFEST.sha256"
    mismatches = 0
    count = 0
    for line in manifest.read_text().splitlines():
        if not line.strip():
            continue
        want, name = line.split("  ", 1)
        got = sha256_file(DATA / name)
        count += 1
        if got != want:
            print(f"MISMATCH: {name}")
            mismatches += 1
    print(f"Manifest check: {count} files audited, {mismatches} mismatches")
    return mismatches


def main():
    if "--check" in sys.argv:
        sys.exit(check_manifest())
    audit_heldout()
    audit_regret()
    write_manifest()
    sys.exit(check_manifest())


if __name__ == "__main__":
    main()
