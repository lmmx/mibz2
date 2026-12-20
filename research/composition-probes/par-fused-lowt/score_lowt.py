#!/usr/bin/env python3
"""Score bench-par-fused-lowt-i9 under docs/team/PERFORMANCE-POLICY.md.

Covers 1-4T pinned & unpinned plus all_6t (1c_1t, all_1t, 2c_2t, all_2t, 3c_3t, all_3t,
4c_4t, all_4t, all_6t) across text, runs, pattern, wikidata (x1), and wikidata_x4 (4c_4t,
all_4t, all_6t) in default and jcc32 builds.

Evaluates both:
- strict core budget (par_fused_into / par_fused_inmem: threads total OS threads);
- spare-core parity (par_fused_spare_into / par_fused_spare_inmem: (threads+1).min(phys)
  total OS threads when 2 <= threads < phys_cores unpinned, matching StreamDecoder's
  threads workers + 1 dedicated scanner thread).

Reports wall, CPU, cpu/wall core utilization, peak OS threads, and peak RSS per cell, and
emits an actionable verdict (PROMOTE_LOWT_STRICT_ALL / PROMOTE_LOWT_SPARE_ALL /
PROMOTE_LOWT_SCOPED(...) / HOLD).
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import json
import math
from pathlib import Path
import statistics
import sys
from typing import Any

_T95 = {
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
    21: 2.080,
    22: 2.074,
    23: 2.069,
    24: 2.064,
    25: 2.060,
    26: 2.056,
    27: 2.052,
    28: 2.048,
    29: 2.045,
    30: 2.042,
    40: 2.021,
    50: 2.009,
    60: 2.000,
}

PRIMARY_CORPORA = {"wikidata", "wikidata_x4", "text"}
WIKIDATA_CORPORA = {"wikidata", "wikidata_x4"}
SECONDARY_CORPORA = {"runs", "pattern"}
PLACEMENT_ORDER = [
    "1c_1t",
    "all_1t",
    "2c_2t",
    "all_2t",
    "3c_3t",
    "all_3t",
    "4c_4t",
    "all_4t",
    "all_6t",
]
SPARE_PLACEMENTS = {"all_2t", "all_3t", "all_4t", "all_6t"}
COMPARISONS = [
    ("par_fused_into", "stream_default"),
    ("par_fused_inmem", "inmem_default"),
    ("par_fused_spare_into", "stream_default"),
    ("par_fused_spare_inmem", "inmem_default"),
]


def t_crit_95(df: int) -> float:
    """Two-sided 95% Student-t critical value for df degrees of freedom."""
    if df <= 0:
        return float("inf")
    if df in _T95:
        return _T95[df]
    if df > 60:
        return 1.960
    keys = sorted(_T95)
    for lo, hi in zip(keys, keys[1:]):
        if lo < df < hi:
            frac = (df - lo) / (hi - lo)
            return _T95[lo] + frac * (_T95[hi] - _T95[lo])
    return 1.960


def paired_geomean_ci(cand_vals: list[float], base_vals: list[float]) -> dict[str, Any]:
    """Geometric mean and 95% Student-t CI of paired cand/base ratios."""
    pairs = [(c, b) for c, b in zip(cand_vals, base_vals) if c > 0.0 and b > 0.0]
    n = len(pairs)
    if n == 0:
        return {"n": 0, "ratio": None, "ci_lo": None, "ci_hi": None}
    logs = [math.log(c / b) for c, b in pairs]
    mean = sum(logs) / n
    if n == 1:
        r = math.exp(mean)
        return {"n": 1, "ratio": r, "ci_lo": r, "ci_hi": r}
    sd = statistics.stdev(logs)
    half = t_crit_95(n - 1) * sd / math.sqrt(n)
    return {
        "n": n,
        "ratio": math.exp(mean),
        "ci_lo": math.exp(mean - half),
        "ci_hi": math.exp(mean + half),
    }


def load_jsonl(path: Path) -> list[dict[str, Any]]:
    """Read newline-delimited JSON objects from path."""
    return [
        json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()
    ]


def check_malformed_parity(run_dir: Path) -> tuple[bool, list[dict[str, Any]], list[str]]:
    """Verify every build's malformed-input parity suite recorded zero mismatches."""
    path = run_dir / "malformed_parity.jsonl"
    if not path.exists():
        return False, [], ["malformed_parity.jsonl missing"]
    recs = load_jsonl(path)
    issues: list[str] = []
    if not recs:
        issues.append("malformed_parity.jsonl empty")
    for rec in recs:
        if not rec.get("passed", False) or rec.get("mismatches", 1) != 0:
            issues.append(f"malformed parity failed for build={rec.get('build')}: {rec}")
    return (len(issues) == 0), recs, issues


def evaluate_policy_subset(
    cells: dict[tuple[str, str, str], dict[str, Any]],
    placements: list[str],
    builds: list[str],
    comp_key: str,
) -> dict[str, Any]:
    """Evaluate PERFORMANCE-POLICY.md §2 rules 1-4 for one comparison over a placement subset."""
    wikidata_losses: list[str] = []
    wikidata_gains_5pct: list[tuple[str, float]] = []
    primary_gains_any: list[str] = []
    text_losses: list[tuple[str, float, float]] = []
    text_max_loss = 0.0
    secondary_gt5: list[tuple[str, str, str, float]] = []
    secondary_gt10: list[str] = []
    rss_gt10_over64: list[str] = []
    rss_gt10_notes: list[str] = []
    cpu_notes: list[str] = []
    best_primary_gain: dict[tuple[str, str], float] = defaultdict(float)

    for b in builds:
        for pl in placements:
            for (cb, corpus, cpl), cell in cells.items():
                if cb != b or cpl != pl:
                    continue
                c = cell["comparisons"].get(comp_key)
                if not c or c["wall"]["ratio"] is None:
                    continue
                w = c["wall"]
                r, lo, hi = w["ratio"], w["ci_lo"], w["ci_hi"]
                label = f"{b}/{corpus}/{pl}"

                if corpus in PRIMARY_CORPORA:
                    if hi < 1.0:
                        primary_gains_any.append(label)
                        best_primary_gain[(b, pl)] = max(best_primary_gain[(b, pl)], 1.0 - r)
                    if corpus in WIKIDATA_CORPORA:
                        if lo > 1.0:
                            wikidata_losses.append(f"{label} {r:.4f} [{lo:.4f}, {hi:.4f}]")
                        if hi <= 0.95:
                            wikidata_gains_5pct.append((label, 1.0 - hi))
                    elif corpus == "text":
                        if lo > 1.0:
                            loss = r - 1.0
                            text_max_loss = max(text_max_loss, loss)
                            text_losses.append((label, r, c["wall_delta_ms"]))
                elif corpus in SECONDARY_CORPORA:
                    if r > 1.10:
                        secondary_gt10.append(f"{label} {r:.4f} [{lo:.4f}, {hi:.4f}]")
                    elif r > 1.05:
                        secondary_gt5.append((b, pl, label, r))

                rss_r = c["rss_ratio"]
                rss_mib = c["rss_delta_mib"]
                if rss_r is not None and rss_r > 1.10:
                    note = f"{label} {rss_r:.4f}x ({rss_mib:+.2f} MiB)"
                    rss_gt10_notes.append(note)
                    if rss_mib > 64.0:
                        rss_gt10_over64.append(note)

                cpu = c["cpu"]
                if cpu["ratio"] is not None and cpu["ci_lo"] is not None and cpu["ci_lo"] > 1.05:
                    cpu_notes.append(
                        f"{label} cpu {cpu['ratio']:.4f} [{cpu['ci_lo']:.4f}, {cpu['ci_hi']:.4f}] vs wall {r:.4f}"
                    )

    reasons: list[str] = []
    if not primary_gains_any:
        reasons.append("rule 1: no primary wall gain beyond noise")
    if wikidata_losses:
        reasons.append("rule 2: Wikidata wall loss beyond noise: " + "; ".join(wikidata_losses))

    if text_losses:
        best_wd_cons = max((g for _, g in wikidata_gains_5pct), default=0.0)
        envelope_ok = (
            not wikidata_losses
            and all(r <= 1.05 for _, r, _ in text_losses)
            and bool(wikidata_gains_5pct)
            and best_wd_cons >= 3.0 * text_max_loss
        )
        if not envelope_ok:
            desc = "; ".join(f"{l} {r:.4f} ({d:+.2f} ms)" for l, r, d in text_losses)
            reasons.append(f"rule 2: text loss outside delegated envelope: {desc}")

    if secondary_gt10:
        reasons.append("rule 3: secondary wall > +10%: " + "; ".join(secondary_gt10))
    for b, pl, label, r in secondary_gt5:
        loss = r - 1.0
        if best_primary_gain[(b, pl)] < 2.0 * loss:
            reasons.append(
                f"rule 3: secondary {label} {r:.4f} (+{loss * 100:.1f}%) exceeds 5% without >=2x primary gain at {b}/{pl}"
            )

    if rss_gt10_over64:
        reasons.append("rule 4: RSS growth > 64 MiB: " + "; ".join(rss_gt10_over64))
    elif rss_gt10_notes and not wikidata_gains_5pct:
        reasons.append(
            "rule 4: RSS > +10% without >=5% primary wall gain beyond noise: "
            + "; ".join(rss_gt10_notes)
        )

    return {
        "passes": len(reasons) == 0,
        "reasons": reasons,
        "primary_gains": len(primary_gains_any),
        "wikidata_losses": wikidata_losses,
        "text_losses": [f"{l} {r:.4f} ({d:+.2f} ms)" for l, r, d in text_losses],
        "rss_gt10": rss_gt10_notes,
        "cpu_notes": cpu_notes,
    }


def score_run(run_dir: Path) -> dict[str, Any]:
    """Score run_dir/ab.jsonl and malformed_parity.jsonl under PERFORMANCE-POLICY.md."""
    ab_path = run_dir / "ab.jsonl"
    rows = load_jsonl(ab_path)
    if not rows:
        raise ValueError(f"no rows in {ab_path}")

    malformed_ok, malformed_recs, malformed_issues = check_malformed_parity(run_dir)

    grouped: dict[tuple[str, str, str], dict[str, dict[int, dict[str, Any]]]] = defaultdict(
        lambda: defaultdict(dict)
    )
    builds_seen: list[str] = []
    placements_seen: set[str] = set()
    out_bytes_by_corpus: dict[str, set[int]] = defaultdict(set)

    for r in rows:
        b = r["build"]
        c = r["corpus"]
        pl = r["placement"]
        arm = r["mode"]
        rd = int(r["round"])
        if b not in builds_seen:
            builds_seen.append(b)
        placements_seen.add(pl)
        grouped[(b, c, pl)][arm][rd] = r
        out_bytes_by_corpus[c].add(int(r["out_bytes"]))

    exact_issues = [
        f"inconsistent decoded byte counts on {corpus}: {sorted(sizes)}"
        for corpus, sizes in sorted(out_bytes_by_corpus.items())
        if len(sizes) != 1
    ]

    ordered_placements = [p for p in PLACEMENT_ORDER if p in placements_seen] + sorted(
        p for p in placements_seen if p not in PLACEMENT_ORDER
    )

    cells: dict[tuple[str, str, str], dict[str, Any]] = {}
    for key, by_arm in sorted(grouped.items()):
        b, corpus, pl = key
        arms_summary: dict[str, Any] = {}
        for arm, by_rd in sorted(by_arm.items()):
            samples = [by_rd[rd] for rd in sorted(by_rd)]
            walls_ms = [s["wall_s"] * 1000.0 for s in samples]
            cpus_ms = [s["cpu_s"] * 1000.0 for s in samples]
            rss_mib = [s["rss_kb"] / 1024.0 for s in samples]
            minflts = [s["minflt"] for s in samples]
            peak_th = [s.get("peak_os_threads", 0) for s in samples]
            out_b = samples[0]["out_bytes"]
            med_w = statistics.median(walls_ms)
            med_c = statistics.median(cpus_ms)
            arms_summary[arm] = {
                "n": len(samples),
                "threads": samples[0]["threads"],
                "out_bytes": out_b,
                "wall_med_ms": med_w,
                "wall_min_ms": min(walls_ms),
                "gb_s_med": (out_b / 1e9) / (med_w / 1000.0) if med_w > 0 else 0.0,
                "cpu_med_ms": med_c,
                "cpu_wall_med": (med_c / med_w) if med_w > 0 else 0.0,
                "peak_os_threads_med": int(statistics.median(peak_th)),
                "rss_med_mib": statistics.median(rss_mib),
                "minflt_med": int(statistics.median(minflts)),
            }

        comps: dict[str, Any] = {}
        for cand, base in COMPARISONS:
            ckey = f"{cand}_vs_{base}"
            if cand not in by_arm or base not in by_arm:
                continue
            common_rds = sorted(set(by_arm[cand]) & set(by_arm[base]))
            cw = [by_arm[cand][rd]["wall_s"] for rd in common_rds]
            bw = [by_arm[base][rd]["wall_s"] for rd in common_rds]
            cc = [by_arm[cand][rd]["cpu_s"] for rd in common_rds]
            bc = [by_arm[base][rd]["cpu_s"] for rd in common_rds]
            c_rss = statistics.median(by_arm[cand][rd]["rss_kb"] for rd in common_rds) / 1024.0
            b_rss = statistics.median(by_arm[base][rd]["rss_kb"] for rd in common_rds) / 1024.0
            comps[ckey] = {
                "wall": paired_geomean_ci(cw, bw),
                "wall_delta_ms": (statistics.median(cw) - statistics.median(bw)) * 1000.0,
                "cpu": paired_geomean_ci(cc, bc),
                "rss_ratio": (c_rss / b_rss) if b_rss > 0 else None,
                "rss_delta_mib": c_rss - b_rss,
            }

        cells[key] = {"arms": arms_summary, "comparisons": comps}

    per_placement: dict[str, dict[str, Any]] = {}
    strict_pass: list[str] = []
    spare_pass: list[str] = []
    for pl in ordered_placements:
        s_into_by_b = {
            b: evaluate_policy_subset(cells, [pl], [b], "par_fused_into_vs_stream_default")
            for b in builds_seen
        }
        s_inmem_by_b = {
            b: evaluate_policy_subset(cells, [pl], [b], "par_fused_inmem_vs_inmem_default")
            for b in builds_seen
        }
        s_reasons = [f"{b}(into): {r}" for b in builds_seen for r in s_into_by_b[b]["reasons"]] + [
            f"{b}(inmem): {r}" for b in builds_seen for r in s_inmem_by_b[b]["reasons"]
        ]
        entry: dict[str, Any] = {
            "strict_into": s_into_by_b,
            "strict_inmem": s_inmem_by_b,
            "strict_reasons": s_reasons,
            "strict_pass": not s_reasons,
        }
        if entry["strict_pass"]:
            strict_pass.append(pl)
        if pl in SPARE_PLACEMENTS:
            sp_into_by_b = {
                b: evaluate_policy_subset(
                    cells, [pl], [b], "par_fused_spare_into_vs_stream_default"
                )
                for b in builds_seen
            }
            sp_inmem_by_b = {
                b: evaluate_policy_subset(
                    cells, [pl], [b], "par_fused_spare_inmem_vs_inmem_default"
                )
                for b in builds_seen
            }
            sp_reasons = [
                f"{b}(into): {r}" for b in builds_seen for r in sp_into_by_b[b]["reasons"]
            ] + [f"{b}(inmem): {r}" for b in builds_seen for r in sp_inmem_by_b[b]["reasons"]]
            entry["spare_into"] = sp_into_by_b
            entry["spare_inmem"] = sp_inmem_by_b
            entry["spare_reasons"] = sp_reasons
            entry["spare_pass"] = not sp_reasons
            if entry["spare_pass"]:
                spare_pass.append(pl)
        per_placement[pl] = entry

    hard_ok = malformed_ok and not exact_issues
    spare_expected = [p for p in ordered_placements if p in SPARE_PLACEMENTS]
    non_spare = [p for p in ordered_placements if p not in SPARE_PLACEMENTS]
    if not hard_ok:
        verdict = "HOLD"
    elif strict_pass == ordered_placements:
        verdict = "PROMOTE_LOWT_STRICT_ALL"
    elif all(p in strict_pass for p in non_spare) and all(p in spare_pass for p in spare_expected):
        verdict = "PROMOTE_LOWT_SPARE_ALL"
    elif strict_pass or spare_pass:
        verdict = (
            f"PROMOTE_LOWT_SCOPED(strict={','.join(strict_pass)};spare={','.join(spare_pass)})"
        )
    else:
        verdict = "HOLD"

    return {
        "verdict": verdict,
        "hard_ok": hard_ok,
        "builds": builds_seen,
        "placements": ordered_placements,
        "strict_pass": strict_pass,
        "spare_pass": spare_pass,
        "malformed_ok": malformed_ok,
        "malformed_recs": malformed_recs,
        "malformed_issues": malformed_issues,
        "exact_issues": exact_issues,
        "per_placement": per_placement,
        "cells": {f"{b}|{c}|{pl}": v for (b, c, pl), v in cells.items()},
    }


def render_markdown(res: dict[str, Any]) -> str:
    """Format a markdown readback report."""
    lines = [
        "# `bench-par-fused-lowt-i9` Readback Report",
        "",
        f"- **Verdict:** **`{res['verdict']}`**",
        f"- **§1 Hard gates:** exactness={'PASS' if not res['exact_issues'] else 'FAIL'}, "
        f"malformed-input parity={'PASS' if res['malformed_ok'] else 'FAIL'}",
        "",
        "## Per-Placement Policy Status",
        "",
        "| Placement | Strict (`into` / `inmem`) | Spare-Core Parity (`into` / `inmem`) |",
        "|---|---|---|",
    ]
    for pl in res["placements"]:
        pp = res["per_placement"][pl]
        s_txt = "PASS" if pp["strict_pass"] else "; ".join(pp["strict_reasons"])
        if "spare_pass" in pp:
            sp_txt = "PASS" if pp["spare_pass"] else "; ".join(pp["spare_reasons"])
        else:
            sp_txt = "— (strict = spare)"
        lines.append(f"| `{pl}` | {s_txt} | {sp_txt} |")

    for b in res["builds"]:
        lines.extend(
            [
                "",
                f"## Build: `{b}`",
                "",
                "| Corpus | Placement | `stream` ms (cpu/w, thr) | `par_fused` ms (cpu/w, thr) | `spare` ms (cpu/w, thr) | strict `into/stream` | spare `into/stream` | strict `inmem/inmem` | spare `inmem/inmem` |",
                "|---|---|---:|---:|---:|---|---|---|---|",
            ]
        )
        for key, cell in sorted(res["cells"].items()):
            cb, corpus, pl = key.split("|")
            if cb != b:
                continue
            arms = cell["arms"]
            comps = cell["comparisons"]

            def fmt_arm(name: str) -> str:
                a = arms.get(name)
                if not a:
                    return "—"
                return f"{a['wall_med_ms']:.2f} ({a['cpu_wall_med']:.2f}×, {a['peak_os_threads_med']}T)"

            def fmt_ratio(ck: str) -> str:
                c = comps.get(ck)
                if not c or c["wall"]["ratio"] is None:
                    return "—"
                w = c["wall"]
                return f"**{w['ratio']:.4f}** [{w['ci_lo']:.4f}, {w['ci_hi']:.4f}]"

            lines.append(
                f"| `{corpus}` | `{pl}` | {fmt_arm('stream_default')} "
                f"| {fmt_arm('par_fused_into')} | {fmt_arm('par_fused_spare_into')} "
                f"| {fmt_ratio('par_fused_into_vs_stream_default')} "
                f"| {fmt_ratio('par_fused_spare_into_vs_stream_default')} "
                f"| {fmt_ratio('par_fused_inmem_vs_inmem_default')} "
                f"| {fmt_ratio('par_fused_spare_inmem_vs_inmem_default')} |"
            )
    lines.append("")
    return "\n".join(lines)


def main() -> int:
    """CLI entry point: score run_dir and write JSON, markdown report, and outcome.txt."""
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("run_dir", type=Path)
    args = ap.parse_args()
    res = score_run(args.run_dir)
    (args.run_dir / "lowt_scores.json").write_text(
        json.dumps(res, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    (args.run_dir / "report.md").write_text(render_markdown(res), encoding="utf-8")
    outcome = f"VERDICT={res['verdict']} hard_ok={res['hard_ok']} builds={','.join(res['builds'])}"
    (args.run_dir / "outcome.txt").write_text(outcome + "\n", encoding="utf-8")
    print(outcome)
    return 0


if __name__ == "__main__":
    sys.exit(main())
