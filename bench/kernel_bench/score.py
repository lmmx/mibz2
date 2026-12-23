#!/usr/bin/env python3
"""Render a Markdown/TSV summary from a bench-i9-kernel-bench bundle or batch JSON."""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import tarfile


def _load_bundle(path: Path) -> tuple[dict, list[dict]]:
    if path.suffix == ".json":
        row = json.loads(path.read_text())
        plan_path = path.parent / "plan.json"
        plan = json.loads(plan_path.read_text()) if plan_path.is_file() else {}
        return plan, [row]
    plan = {}
    batches = []
    with tarfile.open(path, "r:gz") as tf:
        for m in sorted(tf.getmembers(), key=lambda x: x.name):
            name = Path(m.name).name
            if name == "plan.json":
                plan = json.loads(tf.extractfile(m).read().decode())
            elif name.startswith("batch-") and name.endswith(".json"):
                batches.append(json.loads(tf.extractfile(m).read().decode()))
    batches.sort(key=lambda r: r.get("index", 0))
    return plan, batches


def _fmt(v, fmt="{:.2f}", default="-"):
    if v is None:
        return default
    return fmt.format(v)


def _fmt_int(v, default="-"):
    if v is None:
        return default
    return f"{int(round(v)):,}"


def render(plan: dict, batches: list[dict]) -> str:
    lines: list[str] = []
    lines.append("# `bench-i9-kernel-bench` Readback")
    lines.append("")
    if plan.get("question"):
        lines.append(f"**Question:** {plan['question']}")
        lines.append("")
    if plan.get("decision_rule"):
        lines.append(f"**Decision rule:** {plan['decision_rule']}")
        lines.append("")

    if batches:
        m = batches[0].get("machine", {})
        pmu = m.get("pmu", {})
        lines.append(
            f"- Host: `{m.get('host', '?')}` (`{m.get('machine', '?')}`, kernel `{m.get('kernel', '?')}`)"
        )
        lines.append(
            f"- PMU: available=`{pmu.get('available')}`, paranoid=`{pmu.get('perf_event_paranoid')}`, "
            f"passes=`{pmu.get('passes', [])}`"
        )
        if pmu.get("reason"):
            lines.append(f"- PMU note: {pmu['reason']}")
        lines.append(
            f"- Active batch effort: {sum(b.get('effort_seconds', 0.0) for b in batches):.1f} s"
        )
        lines.append("")

    # Group samples by (target, track, build)
    groups: dict[tuple[str, str, str], list[dict]] = {}
    for b in batches:
        for s in b.get("samples", []):
            key = (s["target"], s["track"], s["build"])
            groups.setdefault(key, []).append(s)

    for (target, track, build), rows in groups.items():
        tr_label = f" (track {track})" if track != "default" else ""
        base = rows[0]["baseline"]
        ex = rows[0]["exact_blocks"]
        lines.append(f"## `{target}`{tr_label} — build `{build}` (exact on {ex} Open Wikidata blocks)")
        lines.append("")
        lines.append(
            f"| Variant | Med ms | Paired vs `{base}` (min..max) | Cycles | Insns | IPC | BrMiss% | Ret% | BadSpec% | FE% | BE% |"
        )
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        for s in rows:
            p = s.get("paired_vs_baseline") or {}
            p_str = (
                f"{p['median']:.4f} ({p['min']:.4f}..{p['max']:.4f})"
                if "median" in p
                else "-"
            )
            c = s.get("counters") or {}
            td = c.get("topdown") or {}
            lines.append(
                f"| `{s['variant']}` | {s['median_ms']:.2f} | {p_str} | "
                f"{_fmt_int(c.get('cycles'))} | {_fmt_int(c.get('instructions'))} | "
                f"{_fmt(c.get('ipc'), '{:.3f}')} | {_fmt(c.get('branch_miss_pct'), '{:.2f}')} | "
                f"{_fmt(td.get('retiring_pct'), '{:.1f}')} | {_fmt(td.get('bad_spec_pct'), '{:.1f}')} | "
                f"{_fmt(td.get('frontend_pct'), '{:.1f}')} | {_fmt(td.get('backend_pct'), '{:.1f}')} |"
            )
        lines.append("")
    return "\n".join(lines)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("input", type=Path, help="final bundle .tar.gz or batch-0000.json")
    args = ap.parse_args()
    plan, batches = _load_bundle(args.input)
    print(render(plan, batches))
    return 0


if __name__ == "__main__":
    sys.exit(main())
