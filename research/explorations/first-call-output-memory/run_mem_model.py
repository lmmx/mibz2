#!/usr/bin/env python3
"""Run mem_model in fresh subprocesses with rotated arm order and summarize results."""
import json
import math
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
BIN = HERE.parents[2] / "target" / "first-call-output-memory" / "mem_model"
OUT_JSONL = HERE / "results" / "mem_model.jsonl"
OUT_MD = HERE / "results" / "mem_model.md"

ARMS_T4 = [
    "prefault_write",
    "prefault_ntwrite",
    "fresh_touch_1b",
    "fresh_write",
    "fresh_write_crc32k",
    "fresh_write_crc8k",
    "fresh_ntwrite",
    "fresh_mpw_only_880k",
    "fresh_mpw_write_880k",
    "fresh_mpw_write_128k",
    "fresh_mpw_write_64k",
    "fresh_mpw_write_4m",
    "fresh_mpw_ntwrite_880k",
    "fresh_all_mpw_then_write",
    "fresh_all_mpw_then_ntwrite",
    "ptl_adjacent",
    "ptl_strided",
    "reuse_pass2_write",
    "reuse_pass2_ntwrite",
    "overlap_compute_only",
    "overlap_fresh_write_only",
    "overlap_interleaved",
]

ARMS_T1 = [
    "prefault_write",
    "prefault_ntwrite",
    "fresh_touch_1b",
    "fresh_write",
    "fresh_write_crc32k",
    "fresh_write_crc8k",
    "fresh_ntwrite",
    "fresh_mpw_only_880k",
    "fresh_mpw_write_880k",
    "fresh_mpw_write_128k",
    "fresh_mpw_write_64k",
    "fresh_mpw_write_4m",
    "fresh_mpw_ntwrite_880k",
    "fresh_all_mpw_then_write",
    "fresh_all_mpw_then_ntwrite",
    "reuse_pass2_write",
    "reuse_pass2_ntwrite",
]

T_CRIT_95 = {4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365}


def paired_ratio_ci(num_vals, den_vals):
    logs = [math.log(n / d) for n, d in zip(num_vals, den_vals)]
    k = len(logs)
    m = sum(logs) / k
    if k < 2:
        g = math.exp(m)
        return g, g, g
    var = sum((x - m) ** 2 for x in logs) / (k - 1)
    se = math.sqrt(var / k)
    t = T_CRIT_95.get(k - 1, 2.0)
    return math.exp(m), math.exp(m - t * se), math.exp(m + t * se)


def run_suite(rounds_t4=7, rounds_t1=5):
    OUT_JSONL.parent.mkdir(parents=True, exist_ok=True)
    # Selftest first
    st = subprocess.run([str(BIN), "--selftest"], text=True, capture_output=True, check=True)
    print(st.stdout.strip(), flush=True)

    rows = []
    with open(OUT_JSONL, "w") as f:
        for threads, arms, rounds in [(4, ARMS_T4, rounds_t4), (1, ARMS_T1, rounds_t1)]:
            for r in range(rounds):
                order = arms[r % len(arms):] + arms[:r % len(arms)]
                for arm in order:
                    p = subprocess.run([str(BIN), arm, str(threads)], text=True, capture_output=True, check=True)
                    row = json.loads(p.stdout)
                    row["round"] = r
                    rows.append(row)
                    f.write(json.dumps(row) + "\n")
                f.flush()
                print(f"T={threads} round {r+1}/{rounds} done", flush=True)
    return rows


def summarize(rows):
    by_key = defaultdict(list)
    for r in rows:
        by_key[(r["threads"], r["arm"])].append(r)

    def med(key, field):
        return statistics.median(x[field] for x in by_key[key])

    lines = [
        "# Standalone Memory Physics & Overlap Model (VM)",
        "",
        "Host: 4-vCPU Intel Xeon KVM VM (Skylake-SP class, family 6 model 85, Linux 6.18.65, 2 MiB L2/core, 38.5 MiB L3, `thp=[madvise]`, `defrag=[madvise]`).",
        "Buffer: 838,803,456 B (204,786 x 4 KiB pages; matches Wikidata x4's 838,800,784 B rounded to page). One fresh subprocess per `(arm, threads, round)`.",
        "",
        "VM timings are exploratory physics measurements, NOT i9-10900K results.",
        "",
    ]

    for threads, arms, rounds in [(4, ARMS_T4, 7), (1, ARMS_T1, 5)]:
        fresh_arms = [a for a in arms if not a.startswith("reuse_") and not a.startswith("overlap_")]
        reuse_arms = [a for a in arms if a.startswith("reuse_")]
        lines.append(f"## First-Call Arms (`T={threads}`, n={rounds} rotated rounds)")
        lines.append("")
        lines.append("| Arm | call_ms med | [min..max] | GB/s | vs `fresh_write` [95% CI] | prov_ms | store_ms | drop_ms | user_ms | sys_ms | minflt | mpw_calls | mpw_fails | RSS KiB |")
        lines.append("|---|---:|---|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
        base_vals = [x["call_ms"] for x in sorted(by_key[(threads, "fresh_write")], key=lambda z: z["round"])]
        for a in fresh_arms:
            xs = sorted(by_key[(threads, a)], key=lambda z: z["round"])
            vals = [x["call_ms"] for x in xs]
            g, lo, hi = paired_ratio_ci(vals, base_vals)
            lines.append(
                f"| `{a}` | {statistics.median(vals):.2f} | [{min(vals):.1f}..{max(vals):.1f}] | "
                f"{med((threads, a), 'gb_s'):.2f} | {g:.3f} [{lo:.3f}, {hi:.3f}] | "
                f"{med((threads, a), 'prov_ms'):.2f} | {med((threads, a), 'store_ms'):.2f} | "
                f"{med((threads, a), 'drop_ms'):.2f} | {med((threads, a), 'user_ms'):.1f} | "
                f"{med((threads, a), 'sys_ms'):.1f} | {med((threads, a), 'minflt'):.0f} | "
                f"{med((threads, a), 'mpw_calls'):.0f} | {med((threads, a), 'mpw_fails'):.0f} | "
                f"{med((threads, a), 'rss_kb'):.0f} |"
            )
        lines.append("")
        lines.append(f"### Reusable-Buffer Arms (Pass 2, Strictly Separate, `T={threads}`)")
        lines.append("")
        lines.append("| Arm | call_ms med | [min..max] | GB/s | drop_ms | user_ms | sys_ms | minflt | pass1_ms (excl.) |")
        lines.append("|---|---:|---|---:|---:|---:|---:|---:|---:|")
        for a in reuse_arms:
            xs = sorted(by_key[(threads, a)], key=lambda z: z["round"])
            vals = [x["call_ms"] for x in xs]
            lines.append(
                f"| `{a}` | {statistics.median(vals):.2f} | [{min(vals):.1f}..{max(vals):.1f}] | "
                f"{med((threads, a), 'gb_s'):.2f} | {med((threads, a), 'drop_ms'):.2f} | "
                f"{med((threads, a), 'user_ms'):.1f} | {med((threads, a), 'sys_ms'):.1f} | "
                f"{med((threads, a), 'minflt'):.0f} | {med((threads, a), 'pass1_ms'):.2f} |"
            )
        lines.append("")

    # Overlap section (T=4)
    lines.append("## Overlap Model (`T=4`, 932 synthetic blocks, n=7 rotated rounds)")
    lines.append("")
    comp = med((4, "overlap_compute_only"), "call_ms")
    wrt = med((4, "overlap_fresh_write_only"), "call_ms")
    inter = med((4, "overlap_interleaved"), "call_ms")
    lines.append("| Arm | call_ms med | [min..max] | user_ms | sys_ms | minflt | drop_ms |")
    lines.append("|---|---:|---|---:|---:|---:|---:|")
    for a in ["overlap_compute_only", "overlap_fresh_write_only", "overlap_interleaved"]:
        xs = sorted(by_key[(4, a)], key=lambda z: z["round"])
        vals = [x["call_ms"] for x in xs]
        lines.append(
            f"| `{a}` | {statistics.median(vals):.2f} | [{min(vals):.1f}..{max(vals):.1f}] | "
            f"{med((4, a), 'user_ms'):.1f} | {med((4, a), 'sys_ms'):.1f} | "
            f"{med((4, a), 'minflt'):.0f} | {med((4, a), 'drop_ms'):.2f} |"
        )
    lines.append("")
    lines.append(f"- Sequential sum (`compute_only + fresh_write_only`): **{comp + wrt:.2f} ms**")
    lines.append(f"- Interleaved (`compute(b)` then `fresh_write(b)`): **{inter:.2f} ms**")
    lines.append(f"- Delta (`interleaved - sum`): **{inter - (comp + wrt):+.2f} ms** ({100.0 * inter / (comp + wrt):.1f}% of sum)")
    lines.append(f"- Overlap efficiency vs `max(comp, wrt)`: {inter:.2f} vs {max(comp, wrt):.2f} ms")
    lines.append("")

    OUT_MD.write_text("\n".join(lines) + "\n")
    print(f"Wrote {OUT_MD}")


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--summarize":
        rows = [json.loads(line) for line in OUT_JSONL.read_text().splitlines() if line.strip()]
        summarize(rows)
        return
    rows = run_suite()
    summarize(rows)


if __name__ == "__main__":
    main()
