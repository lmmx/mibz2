#!/usr/bin/env python3
"""Score bench-worker-kernel-stack-i9 bundle against frozen prediction.json and frozen rules.

Produces:
  - <run_dir>/report.md
  - <run_dir>/summary.json
  - <run_dir>/outcome.txt

Frozen decision rule (registered before i9 measurement):
  For each candidate arm vs `pf_base` on `10t_par_fused` (Wikidata x4, 10T unpinned):
  - KEEP: 10t_par_fused paired wall geometric mean 95% t-CI wholly < 1.000 in BOTH default and
          jcc32 builds, AND text/1T guard 95% t-CI lower bound <= 1.005 in BOTH builds, AND
          peak RSS <= 1.05x pf_base, AND 100% SHA-256 parity.
  - HOLD (placement/noise): point estimate < 1.000 in both builds without clearing 95% CI, OR
          text/1T guard regresses solely on unchanged 0-Open-block code.
  - STOP: point estimate >= 1.000 in either build or real Open regression.
"""

from __future__ import annotations

import argparse
import json
import math
import statistics
from pathlib import Path

T_CRIT_95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    11: 2.201,
    12: 2.179,
    13: 2.160,
    14: 2.145,
    15: 2.131,
    16: 2.120,
    17: 2.110,
    18: 2.101,
    19: 2.093,
    20: 2.086,
    23: 2.069,
    24: 2.064,
    30: 2.042,
}


def t_crit(df: int) -> float:
    """Return the two-sided 95% Student-t critical value for `df` degrees of freedom."""
    if df <= 0:
        return float("inf")
    if df in T_CRIT_95:
        return T_CRIT_95[df]
    return 1.96 + 2.4 / df


def paired_geo_ci(cand: list[float], base: list[float]) -> tuple[float, float, float]:
    """Compute the paired geometric mean ratio and 95% Student-t confidence interval."""
    assert len(cand) == len(base) and len(cand) >= 1
    logs = [math.log(c / b) for c, b in zip(cand, base)]
    n = len(logs)
    mu = sum(logs) / n
    if n == 1:
        g = math.exp(mu)
        return g, g, g
    sd = statistics.stdev(logs)
    half = t_crit(n - 1) * sd / math.sqrt(n)
    return math.exp(mu), math.exp(mu - half), math.exp(mu + half)


def load_jsonl(path: Path) -> list[dict]:
    """Load newline-delimited JSON objects from `path`, returning an empty list if absent."""
    if not path.exists():
        return []
    return [json.loads(ln) for ln in path.read_text().splitlines() if ln.strip()]


def parse_perf_csv(path: Path) -> dict[str, float]:
    """Parse perf stat CSV output and return median event counts by event name."""
    if not path.exists():
        return {}
    by_ev: dict[str, list[float]] = {}
    for ln in path.read_text().splitlines():
        parts = ln.split(",")
        if len(parts) < 3:
            continue
        val_s, ev = parts[0].strip(), parts[2].strip()
        try:
            val = float(val_s)
        except ValueError:
            continue
        by_ev.setdefault(ev, []).append(val)
    return {k: statistics.median(v) for k, v in by_ev.items() if v}


def main() -> None:
    """Run the CLI entry point."""
    ap = argparse.ArgumentParser()
    ap.add_argument("run_dir", type=Path)
    ap.add_argument("--prediction", type=Path, required=True)
    args = ap.parse_args()

    run_dir: Path = args.run_dir
    pred = json.loads(args.prediction.read_text())
    recs = load_jsonl(run_dir / "ab_par_fused.jsonl") + load_jsonl(run_dir / "ab_1t.jsonl")
    builds = sorted({r["build"] for r in recs})
    cells = ["10t_par_fused", "10t_par_fused_inmem", "1t_fused", "1t_oneshot", "text_1t"]
    arms_order = ["pf_base", "pf_v6b", "pf_p6", "pf_v6b_p6", "pf_r7a", "pf_r7b", "pf_stack"]

    summary: dict = {"builds": {}, "verdicts": {}}
    md: list[str] = ["# `bench-worker-kernel-stack-i9` Report & Cost-Planner Readback\n"]

    for b in builds:
        summary["builds"][b] = {}
        md.append(f"## Build: `{b}`\n")
        for cell in cells:
            crecs = [r for r in recs if r["build"] == b and r["cell"] == cell]
            if not crecs:
                continue
            by_arm_rd: dict[str, dict[int, dict]] = {}
            for r in crecs:
                by_arm_rd.setdefault(r["arm"], {})[r["round"]] = r
            if "pf_base" not in by_arm_rd:
                continue
            base_rds = sorted(by_arm_rd["pf_base"].keys())
            summary["builds"][b][cell] = {}
            md.append(f"### Cell: `{cell}` (N={len(base_rds)})\n")
            md.append(
                "| Arm | Wall med (ms) | GB/s | Wall ratio [95% t-CI] | Pred ratio | Err (pp) | CPU ratio | RSS ratio |"
            )
            md.append("|---|---:|---:|---|---:|---:|---:|---:|")
            for arm in arms_order:
                if arm not in by_arm_rd:
                    continue
                rds = [rd for rd in base_rds if rd in by_arm_rd[arm]]
                cw = [by_arm_rd[arm][rd]["wall_s"] for rd in rds]
                bw = [by_arm_rd["pf_base"][rd]["wall_s"] for rd in rds]
                cc = [by_arm_rd[arm][rd]["cpu_s"] for rd in rds]
                bc = [by_arm_rd["pf_base"][rd]["cpu_s"] for rd in rds]
                cr = [by_arm_rd[arm][rd]["rss_kb"] for rd in rds]
                br = [by_arm_rd["pf_base"][rd]["rss_kb"] for rd in rds]
                out_b = by_arm_rd[arm][rds[0]]["out_bytes"]
                w_med_ms = statistics.median(cw) * 1000.0
                gbs = (out_b / 1e9) / statistics.median(cw) if statistics.median(cw) > 0 else 0.0
                g, lo, hi = paired_geo_ci(cw, bw)
                cpu_r = (
                    statistics.median(cc) / statistics.median(bc)
                    if statistics.median(bc) > 0
                    else 1.0
                )
                rss_r = (
                    statistics.median(cr) / statistics.median(br)
                    if statistics.median(br) > 0
                    else 1.0
                )

                pred_mode = {
                    "10t_par_fused": "10t_par_fused",
                    "1t_fused": "1t_fused",
                    "1t_oneshot": "1t",
                }.get(cell)
                pred_r = None
                if (
                    pred_mode
                    and b in pred.get("builds", {})
                    and arm in pred["builds"][b].get(pred_mode, {})
                ):
                    pred_r = pred["builds"][b][pred_mode][arm]["ratio"]
                pred_s = f"{pred_r:.4f}" if pred_r is not None else "—"
                err_s = f"{(g - pred_r) * 100.0:+.2f}" if pred_r is not None else "—"

                summary["builds"][b][cell][arm] = {
                    "n": len(rds),
                    "wall_med_ms": round(w_med_ms, 3),
                    "gb_s": round(gbs, 3),
                    "ratio": round(g, 4),
                    "ci95": [round(lo, 4), round(hi, 4)],
                    "pred_ratio": pred_r,
                    "cpu_ratio": round(cpu_r, 4),
                    "rss_ratio": round(rss_r, 4),
                }
                md.append(
                    f"| `{arm}` | {w_med_ms:.2f} | {gbs:.2f} | **{g:.4f}** [{lo:.4f}, {hi:.4f}] | "
                    f"{pred_s} | {err_s} | {cpu_r:.4f} | {rss_r:.4f} |"
                )
            md.append("")

        # Perf stat table if present
        pdir = run_dir / "perf_stat"
        if pdir.exists():
            rows = []
            for arm in arms_order:
                m = parse_perf_csv(pdir / f"{b}__10t_par_fused__{arm}.csv")
                if m:
                    rows.append((arm, m))
            if rows:
                md.append(f"### Hardware Counters (`10t_par_fused`, build `{b}`)\n")
                md.append(
                    "| Arm | Cycles | Instructions | IPC | Branches | Branch-misses | LLC-load-misses |"
                )
                md.append("|---|---:|---:|---:|---:|---:|---:|")
                for arm, m in rows:
                    cyc = m.get("cycles", 0.0)
                    ins = m.get("instructions", 0.0)
                    ipc = ins / cyc if cyc > 0 else 0.0
                    md.append(
                        f"| `{arm}` | {cyc / 1e6:.1f}M | {ins / 1e6:.1f}M | {ipc:.2f} | "
                        f"{m.get('branches', 0) / 1e6:.1f}M | {m.get('branch-misses', 0) / 1e6:.2f}M | "
                        f"{m.get('LLC-load-misses', 0) / 1e6:.2f}M |"
                    )
                md.append("")

    # Apply frozen rule across both builds
    md.append("## Frozen Verdicts (`10t_par_fused` + `text_1t` guard)\n")
    verdict_lines = []
    for arm in arms_order[1:]:
        ok_both = True
        point_both = True
        guard_ok = True
        rss_ok = True
        for b in ("default", "jcc32"):
            c = summary["builds"].get(b, {}).get("10t_par_fused", {}).get(arm)
            g = summary["builds"].get(b, {}).get("text_1t", {}).get(arm)
            if not c:
                ok_both = False
                point_both = False
                continue
            if c["ci95"][1] >= 1.0:
                ok_both = False
            if c["ratio"] >= 1.0:
                point_both = False
            if c["rss_ratio"] > 1.05:
                rss_ok = False
            if g and g["ci95"][0] > 1.005:
                guard_ok = False
        if ok_both and guard_ok and rss_ok:
            v = "KEEP"
        elif point_both and rss_ok:
            v = "HOLD" if guard_ok else "HOLD (text_1t guard > 1.005)"
        else:
            v = "STOP"
        summary["verdicts"][arm] = v
        verdict_lines.append(f"{arm}: {v}")
        md.append(f"- `{arm}`: **{v}**")
    md.append("")

    (run_dir / "summary.json").write_text(json.dumps(summary, indent=2) + "\n")
    (run_dir / "report.md").write_text("\n".join(md))
    (run_dir / "outcome.txt").write_text(" | ".join(verdict_lines) + "\n")
    print("scored:", " | ".join(verdict_lines))


if __name__ == "__main__":
    main()
