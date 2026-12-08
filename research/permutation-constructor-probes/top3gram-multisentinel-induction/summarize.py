#!/usr/bin/env python3
"""Independent reproducible verifier and summary calculator for Stage 2/3 v5 TSV evidence."""

from __future__ import annotations

import csv
import hashlib
import json
import statistics
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"


def load_tsv(path: Path) -> list[dict[str, str]]:
    with path.open("r", encoding="utf-8") as fh:
        return list(csv.DictReader(fh, delimiter="\t"))


def med_min_max(vals: list[float]) -> tuple[float, float, float]:
    return statistics.median(vals), min(vals), max(vals)


def summarize_heldout(label: str, path: Path) -> dict:
    rows = load_tsv(path)
    out: dict = {"label": label, "file": path.name, "modes": {}}
    for mode in ("WARM", "EVICT64"):
        mrows = [r for r in rows if r["mode"] == mode]
        arms = list(dict.fromkeys(r["arm"] for r in mrows))
        by_arm: dict[str, list[dict[str, str]]] = {
            a: [r for r in mrows if r["arm"] == a] for a in arms
        }
        ctrl_ce = [float(r["ce_cpu_ms"]) for r in by_arm["ctrl_open_fwd_4lane"]]
        ctrl_ce_med, ctrl_ce_min, ctrl_ce_max = med_min_max(ctrl_ce)
        ctrl_spread = ctrl_ce_max / ctrl_ce_min
        valid = ctrl_spread <= 1.25

        v4d_c = [float(r["c_cpu_ms"]) for r in by_arm["v4d_endpoint_direct7"]]
        v4d_c_med, v4d_c_min, v4d_c_max = med_min_max(v4d_c)
        v4d_ce_med = statistics.median(
            float(r["ce_cpu_ms"]) for r in by_arm["v4d_endpoint_direct7"]
        )
        v4d_ew_med = statistics.median(
            float(r["e_wall_ms"]) for r in by_arm["v4d_endpoint_direct7"]
        )
        v4d_ec_med = statistics.median(
            float(r["e_cpu_ms"]) for r in by_arm["v4d_endpoint_direct7"]
        )
        v4d_tot_b = int(by_arm["v4d_endpoint_direct7"][0]["tot_bytes"])
        v4d_pk = float(by_arm["v4d_endpoint_direct7"][0]["pk_avg_kib"])

        v2_c_med = (
            statistics.median(float(r["c_cpu_ms"]) for r in by_arm["v2_back_trie_mlp4"])
            if "v2_back_trie_mlp4" in by_arm
            else None
        )

        arm_stats = {}
        for a in arms:
            rs = by_arm[a]
            c_vals = [float(r["c_cpu_ms"]) for r in rs]
            e_vals = [float(r["e_cpu_ms"]) for r in rs]
            ce_vals = [float(r["ce_cpu_ms"]) for r in rs]
            cw_vals = [float(r["c_wall_ms"]) for r in rs]
            ew_vals = [float(r["e_wall_ms"]) for r in rs]
            cew_vals = [float(r["ce_wall_ms"]) for r in rs]
            c_med, c_min, c_max = med_min_max(c_vals)
            e_med, _, _ = med_min_max(e_vals)
            ce_med, ce_min, ce_max = med_min_max(ce_vals)
            cw_med, _, _ = med_min_max(cw_vals)
            ew_med, _, _ = med_min_max(ew_vals)
            cew_med, _, _ = med_min_max(cew_vals)
            tot_b = int(rs[0]["tot_bytes"])
            pk_avg = float(rs[0]["pk_avg_kib"])
            pk_max = float(rs[0]["pk_max_kib"])
            cap_max = float(rs[0]["cap_max_kib"])
            arm_stats[a] = {
                "c_cpu_med": c_med,
                "c_cpu_min": c_min,
                "c_cpu_max": c_max,
                "e_cpu_med": e_med,
                "ce_cpu_med": ce_med,
                "ce_cpu_min": ce_min,
                "ce_cpu_max": ce_max,
                "c_wall_med": cw_med,
                "e_wall_med": ew_med,
                "ce_wall_med": cew_med,
                "c_over_v4d": c_med / v4d_c_med,
                "ce_over_v4d": ce_med / v4d_ce_med,
                "c_over_v2": (c_med / v2_c_med) if v2_c_med else None,
                "ce_over_ctrl4": ce_med / ctrl_ce_med,
                "e_wall_over_v4d": ew_med / v4d_ew_med,
                "e_cpu_over_v4d": e_med / v4d_ec_med,
                "zero_overlap_vs_v4d": c_max < v4d_c_min,
                "gap_below_v4d_ms": v4d_c_min - c_max,
                "tot_bytes": tot_b,
                "tot_bytes_le_v4d": tot_b <= v4d_tot_b,
                "pk_avg_kib": pk_avg,
                "pk_avg_le_v4d": pk_avg <= v4d_pk,
                "pk_max_kib": pk_max,
                "cap_max_kib": cap_max,
                "steps": int(rs[0]["steps"]),
                "rules": int(rs[0]["rules"]),
                "surviving": int(rs[0]["surviving"]),
                "spirals": int(rs[0]["spirals"]),
                "declined": int(rs[0]["declined"]),
            }
        out["modes"][mode] = {
            "ctrl4_spread": ctrl_spread,
            "valid": valid,
            "arms": arm_stats,
        }
    return out


def summarize_guards(label: str, path: Path) -> dict:
    rows = load_tsv(path)
    out: dict = {"label": label, "file": path.name, "corpora": {}}
    for corpus in ("guard_runs", "guard_random", "guard_text"):
        crows = [r for r in rows if r["corpus"] == corpus]
        arms = list(dict.fromkeys(r["arm"] for r in crows))
        by_arm = {a: [r for r in crows if r["arm"] == a] for a in arms}
        ctrl_ce = [float(r["ce_cpu_ms"]) for r in by_arm["ctrl_open_fwd_4lane"]]
        ctrl_med, ctrl_min, ctrl_max = med_min_max(ctrl_ce)
        spread = ctrl_max / ctrl_min
        valid = spread <= 1.25
        arm_stats = {}
        for a in arms:
            rs = by_arm[a]
            c_med = statistics.median(float(r["c_cpu_ms"]) for r in rs)
            ce_med = statistics.median(float(r["ce_cpu_ms"]) for r in rs)
            cew_med = statistics.median(float(r["ce_wall_ms"]) for r in rs)
            arm_stats[a] = {
                "c_cpu_med": c_med,
                "ce_cpu_med": ce_med,
                "ce_wall_med": cew_med,
                "ce_over_ctrl4": ce_med / ctrl_med,
                "declined": int(rs[0]["declined"]),
                "tot_bytes": int(rs[0]["tot_bytes"]),
            }
        out["corpora"][corpus] = {
            "ctrl4_spread": spread,
            "valid": valid,
            "arms": arm_stats,
        }
    return out


def write_manifest() -> Path:
    manifest = DATA / "MANIFEST.sha256"
    files = sorted(
        p for p in DATA.iterdir() if p.is_file() and p.name != "MANIFEST.sha256"
    )
    lines = []
    for p in files:
        h = hashlib.sha256(p.read_bytes()).hexdigest()
        lines.append(f"{h}  {p.name}")
    manifest.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return manifest


def main() -> int:
    s1 = json.loads((DATA / "stage1_verify.json").read_text(encoding="utf-8"))
    print(f"Stage 1 Python verify: {s1['total_checks']} checks, {s1['failures']} failures")

    train = summarize_heldout("train_baseline", DATA / "train_screen_baseline.tsv")
    base = summarize_heldout("heldout_baseline", DATA / "heldout_baseline.tsv")
    nat = summarize_heldout("heldout_native", DATA / "heldout_native.tsv")
    gb = summarize_guards("guards_baseline", DATA / "guards_baseline.tsv")
    gn = summarize_guards("guards_native", DATA / "guards_native.tsv")

    print("\n=== STAGE 3 HELD-OUT SUMMARY (v5h_fused_surgical vs v4d_endpoint_direct7 & controls) ===")
    rule_a_cells = 0
    rule_b_cells = 0
    valid_cells = 0
    for ds in (base, nat):
        for mode in ("WARM", "EVICT64"):
            m = ds["modes"][mode]
            v5h = m["arms"]["v5h_fused_surgical"]
            v4d = m["arms"]["v4d_endpoint_direct7"]
            v2 = m["arms"]["v2_back_trie_mlp4"]
            c4 = m["arms"]["ctrl_open_fwd_4lane"]
            status = "VALID" if m["valid"] else "VOID"
            if m["valid"]:
                valid_cells += 1
            pass_a = (
                m["valid"]
                and v5h["c_over_v4d"] <= 0.80
                and v5h["zero_overlap_vs_v4d"]
                and v5h["tot_bytes_le_v4d"]
                and v5h["e_wall_over_v4d"] <= 1.05
            )
            pass_b = m["valid"] and v5h["ce_over_ctrl4"] <= 0.95
            if pass_a:
                rule_a_cells += 1
            if pass_b:
                rule_b_cells += 1
            print(
                f"{ds['label']:16s} {mode:7s} [{status} sp={m['ctrl4_spread']:.4f}] | "
                f"v5h C={v5h['c_cpu_med']:6.2f} [{v5h['c_cpu_min']:6.2f}..{v5h['c_cpu_max']:6.2f}] "
                f"vs v4d {v4d['c_cpu_med']:6.2f} [{v4d['c_cpu_min']:6.2f}..{v4d['c_cpu_max']:6.2f}] | "
                f"C/v4d={v5h['c_over_v4d']:.4f} zo={v5h['zero_overlap_vs_v4d']} "
                f"(gap={v5h['gap_below_v4d_ms']:+.2f}ms) | "
                f"C/v2={v5h['c_over_v2']:.4f} | CE/ctrl4={v5h['ce_over_ctrl4']:.4f} "
                f"({v5h['ce_cpu_med']:.2f} vs {c4['ce_cpu_med']:.2f}) | "
                f"Ew/v4d={v5h['e_wall_over_v4d']:.4f} Ec/v4d={v5h['e_cpu_over_v4d']:.4f} | "
                f"pk={v5h['pk_avg_kib']:.1f}<=v4d({v4d['pk_avg_kib']:.1f}) "
                f"cap={v5h['cap_max_kib']:.1f}<=v4d({v4d['cap_max_kib']:.1f}) | "
                f"v2_C={v2['c_cpu_med']:.2f}"
            )

    print(f"\nVALID cells: {valid_cells}/4 | Rule A (primary <=0.80x zo): {rule_a_cells}/4 | Rule B (<=0.95x ctrl4): {rule_b_cells}/4")

    print("\n=== STAGE 3 GUARDS SUMMARY ===")
    for g in (gb, gn):
        for cname in ("guard_runs", "guard_random", "guard_text"):
            c = g["corpora"][cname]
            v5h = c["arms"]["v5h_fused_surgical"]
            v4d = c["arms"]["v4d_endpoint_direct7"]
            c4 = c["arms"]["ctrl_open_fwd_4lane"]
            st = "VALID" if c["valid"] else "VOID"
            print(
                f"{g['label']:16s} {cname:12s} [{st} sp={c['ctrl4_spread']:.4f}] | "
                f"ctrl4={c4['ce_cpu_med']:5.2f}ms | v4d={v4d['ce_cpu_med']:5.2f}ms ({v4d['ce_over_ctrl4']:.4f}x) | "
                f"v5h={v5h['ce_cpu_med']:5.2f}ms ({v5h['ce_over_ctrl4']:.4f}x, dec={v5h['declined']}/8)"
            )

    print("\n=== STAGE 2 TRAIN PROGRESSION (EVICT64, baseline) ===")
    tm = train["modes"]["EVICT64"]
    print(f"ctrl4_spread={tm['ctrl4_spread']:.4f} valid={tm['valid']}")
    for a, st in tm["arms"].items():
        print(
            f"  {a:22s} C={st['c_cpu_med']:6.2f} [{st['c_cpu_min']:6.2f}..{st['c_cpu_max']:6.2f}] "
            f"C/v4d={st['c_over_v4d']:.4f} CE/ctrl4={st['ce_over_ctrl4']:.4f} "
            f"steps={st['steps']:8d} rules={st['rules']:7d} pk={st['pk_avg_kib']:6.1f} cap={st['cap_max_kib']:7.1f}"
        )

    manifest = write_manifest()
    print(f"\nWrote {manifest} ({len(manifest.read_text().splitlines())} entries)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
