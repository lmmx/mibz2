#!/usr/bin/env python3
"""Run matched direct-route decomposition probe (both default and jcc32) and summarize."""
import json
import math
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
STAGED = REPO / "target" / "first-call-output-memory" / "staged-decomp"
OUT_JSONL = HERE / "results" / "decomp.jsonl"
OUT_MD = HERE / "results" / "decomp.md"
CENSUS_MD = HERE / "results" / "census.md"
STRACE_MD = HERE / "results" / "strace_audit.md"

BINS = {
    "default": STAGED / "default" / "release" / "examples" / "decomp_probe",
    "jcc32": STAGED / "jcc32" / "release" / "examples" / "decomp_probe",
}

CORPORA = {
    "wikidata-x4": (REPO / "target/first-call-output-memory/corpora/wikidata-x4.bz2", 7),
    "wikidata-distinct-1200": (REPO / "target/first-call-output-memory/corpora/wikidata-distinct-1200.bz2", 7),
    "text-x8": (REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2", 5),
    "text": (REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", 5),
    "random": (REPO / "research/pooled-division/corpora/random.bz2", 5),
    "records": (REPO / "research/pooled-division/corpora/records.bz2", 5),
}

ALL_VERIFY_CORPORA = dict(CORPORA)
ALL_VERIFY_CORPORA["runs"] = (REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2", 0)
ALL_VERIFY_CORPORA["pattern"] = (REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2", 0)

ARMS = ["D0_fresh", "D1_prefault_cold", "D2_scratch_sink", "D3_timed_fresh", "D3_timed_prefault", "D4_reuse"]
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


def run_verify():
    print("=== Exactness verification (all 8 corpora, both builds) ===", flush=True)
    for build, exe in BINS.items():
        for name, (path, _) in ALL_VERIFY_CORPORA.items():
            if name in ("runs", "pattern"):
                # Expected to refuse direct route (compression > 24x cap) and pass fallback.
                p0 = subprocess.run([str(exe), "D0_fresh", "4", str(path)], text=True, capture_output=True)
                assert p0.returncode != 0 and "direct refused" in p0.stderr, f"{name} unexpected: {p0.stderr}"
                pf = subprocess.run([str(exe), "D_fallback", "4", str(path)], text=True, capture_output=True, check=True)
                print(f"  {build} {name}: direct=REFUSED(expected) fallback={pf.stdout.strip()}", flush=True)
                continue
            p = subprocess.run([str(exe), "verify", "4", str(path)], text=True, capture_output=True, check=True)
            print(f"  {build} {name}: {p.stdout.strip()}", flush=True)


def run_census():
    print("=== Route census (default build, all 8 corpora) ===", flush=True)
    exe = BINS["default"]
    lines = [
        "# Direct-Route Census (`decode_parallel` Forced `workers=4`, Pin `4d84d9448edd`)",
        "",
        "| Corpus | out_len B | shape_cap B | cap/out | blocks | Program (n / B / %) | SettledCopy (n / B / %) | LiteralCopy (n / B / %) | RlePlan (n / B / %) | Same-worker | Cross-worker | Cross % |",
        "|---|---:|---:|---:|---:|---|---|---|---|---:|---:|---:|",
    ]
    for name, (path, _) in ALL_VERIFY_CORPORA.items():
        if name in ("runs", "pattern"):
            lines.append(f"| `{name}` | — | — | — | — | direct refused (falls back to `decode_parallel_shaped`) | — | — | — | — | — | — |")
            continue
        p = subprocess.run([str(exe), "D3_timed_fresh", "4", str(path)], text=True, capture_output=True, check=True)
        r = json.loads(p.stdout)
        out = max(r["out_len"], 1)
        tot_f = max(r["same_worker_finishes"] + r["cross_worker_handoffs"], 1)
        lines.append(
            f"| `{name}` | {r['out_len']:,} | {r['shape_capacity']:,} | {r['shape_capacity']/out:.3f} | {r['blocks_total']} | "
            f"{r['n_program']} / {r['bytes_program']:,} / {100*r['bytes_program']/out:.2f}% | "
            f"{r['n_settled_copy']} / {r['bytes_settled_copy']:,} / {100*r['bytes_settled_copy']/out:.3f}% | "
            f"{r['n_literal_copy']} / {r['bytes_literal_copy']:,} / {100*r['bytes_literal_copy']/out:.3f}% | "
            f"{r['n_rle_plan']} / {r['bytes_rle_plan']:,} / {100*r['bytes_rle_plan']/out:.3f}% | "
            f"{r['same_worker_finishes']} | {r['cross_worker_handoffs']} | {100*r['cross_worker_handoffs']/tot_f:.1f}% |"
        )
    CENSUS_MD.write_text("\n".join(lines) + "\n")
    print(f"Wrote {CENSUS_MD}", flush=True)


def run_strace():
    print("=== strace syscall audit (D0_fresh, default build) ===", flush=True)
    exe = BINS["default"]
    lines = [
        "# Syscall Audit: `D0_fresh` Allocation & Shrink (`strace -e mmap,mremap,munmap,madvise,brk -f`)",
        "",
    ]
    for name in ["wikidata-x4", "wikidata-distinct-1200", "text-x8", "text", "random"]:
        path, _ = CORPORA[name]
        cmd = ["strace", "-e", "trace=mmap,mremap,munmap,madvise,brk", "-f", str(exe), "D0_fresh", "4", str(path)]
        p = subprocess.run(cmd, text=True, capture_output=True)
        # Keep only interesting lines: large mmap (>=1 MiB), any mremap, any madvise, any EFAULT/ENOMEM/EINVAL, munmap (>=1 MiB)
        interesting = []
        mremap_errs = 0
        for line in p.stderr.splitlines():
            if "EFAULT" in line or "ENOMEM" in line or "EINVAL" in line:
                if "mremap" in line:
                    mremap_errs += 1
                interesting.append(line)
            elif "mremap(" in line or "madvise(" in line:
                interesting.append(line)
            elif "mmap(" in line or "munmap(" in line:
                # Filter by size >= 1 MiB heuristic
                for tok in line.split(","):
                    tok = tok.strip()
                    if tok.isdigit() and int(tok) >= 1048576:
                        interesting.append(line)
                        break
                    if tok.endswith(")") and tok[:-1].strip().isdigit() and int(tok[:-1].strip()) >= 1048576:
                        interesting.append(line)
                        break
        lines.append(f"## `{name}` (rc={p.returncode}, mremap_errs={mremap_errs})")
        lines.append("")
        lines.append("```text")
        if len(interesting) > 40:
            lines.extend(interesting[:20])
            lines.append(f"... ({len(interesting)-40} lines omitted) ...")
            lines.extend(interesting[-20:])
        else:
            lines.extend(interesting)
        lines.append("```")
        lines.append("")
    STRACE_MD.write_text("\n".join(lines) + "\n")
    print(f"Wrote {STRACE_MD}", flush=True)


def run_timings():
    rows = []
    with open(OUT_JSONL, "w") as f:
        for build in ["default", "jcc32"]:
            exe = BINS[build]
            for name, (path, rounds) in CORPORA.items():
                for r in range(rounds):
                    order = ARMS[r % len(ARMS):] + ARMS[:r % len(ARMS)]
                    for arm in order:
                        p = subprocess.run([str(exe), arm, "4", str(path)], text=True, capture_output=True, check=True)
                        for line in p.stdout.splitlines():
                            row = json.loads(line)
                            row["build"] = build
                            row["corpus"] = name
                            row["round"] = r
                            rows.append(row)
                            f.write(json.dumps(row) + "\n")
                    f.flush()
                print(f"timing {build} {name} ({rounds} rounds) done", flush=True)
        # Fallback route (3 rounds on wikidata-x4, default build only, clearly separate)
        path, _ = CORPORA["wikidata-x4"]
        for r in range(3):
            p = subprocess.run([str(BINS["default"]), "D_fallback", "4", str(path)], text=True, capture_output=True, check=True)
            row = json.loads(p.stdout)
            row["build"] = "default"
            row["corpus"] = "wikidata-x4"
            row["round"] = r
            rows.append(row)
            f.write(json.dumps(row) + "\n")
        print("timing default wikidata-x4 D_fallback (3 rounds) done", flush=True)
    return rows


def summarize(rows):
    by_key = defaultdict(list)
    for r in rows:
        arm_k = f"{r['arm']}_p{r['pass']}" if r["arm"] == "D4_reuse" else r["arm"]
        by_key[(r["build"], r["corpus"], arm_k)].append(r)

    def med(key, field):
        xs = by_key.get(key, [])
        if not xs:
            return 0.0
        return statistics.median(x[field] for x in xs)

    lines = [
        "# Matched `decode_parallel` Direct-Route Decomposition (VM, `workers=4`)",
        "",
        "Host: 4-vCPU Intel Xeon KVM VM (Linux 6.18.65, 2 MiB L2/core, 38.5 MiB L3, `thp=[madvise]`, `defrag=[madvise]`).",
        "Pin: `4d84d9448edd36b86dda62a448cad677af9017c6` (staged copy in `target/first-call-output-memory/staged-decomp`, zero repo `src/` edits).",
        "VM timings are exploratory, NOT i9-10900K results. First-call and reusable-buffer rows are strictly separated.",
        "",
    ]

    first_arms = ["D0_fresh", "D1_prefault_cold", "D2_scratch_sink", "D3_timed_fresh", "D3_timed_prefault", "D4_reuse_p0"]
    for build in ["default", "jcc32"]:
        lines.append(f"## First-Call Matched Arms — `{build}` build")
        lines.append("")
        for cname, (_, rounds) in CORPORA.items():
            lines.append(f"### `{cname}` (n={rounds} rotated rounds)")
            lines.append("")
            lines.append("| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |")
            lines.append("|---|---:|---|---:|---:|---:|---:|---:|")
            base = [x["call_ms"] for x in sorted(by_key[(build, cname, "D0_fresh")], key=lambda z: z["round"])]
            for a in first_arms:
                k = (build, cname, a)
                if not by_key.get(k):
                    continue
                xs = sorted(by_key[k], key=lambda z: z["round"])
                vals = [x["call_ms"] for x in xs]
                g, lo, hi = paired_ratio_ci(vals, base)
                lines.append(
                    f"| `{a}` | {statistics.median(vals):.2f} | {g:.4f} [{lo:.4f}, {hi:.4f}] | "
                    f"{med(k, 'drop_ms'):.2f} | {med(k, 'user_ms'):.1f} | {med(k, 'sys_ms'):.1f} | "
                    f"{med(k, 'minflt'):.0f} | {med(k, 'rss_kb'):.0f} |"
                )
            lines.append("")

            # Phase breakdown for D3_timed_fresh and D3_timed_prefault
            lines.append(f"#### `{cname}` (`{build}`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)")
            lines.append("")
            lines.append("| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |")
            lines.append("|---|---:|---:|---:|")
            kf = (build, cname, "D3_timed_fresh")
            kp = (build, cname, "D3_timed_prefault")
            for field in [
                "call_ms", "candidates_ms", "decode_new_ms", "budget_ms", "try_zeroed_ms",
                "resize_decoders_ms", "epoch_wall_ms", "valid_ms", "shrink_ms", "drop_ms",
                "plan_ms", "finish_total_ms", "finish_program_ms", "prog_spell_ms", "prog_crc_ms",
                "finish_settled_copy_ms", "finish_literal_copy_ms", "finish_rle_plan_ms", "pool_wait_ms",
            ]:
                vf, vp = med(kf, field), med(kp, field)
                lines.append(f"| `{field}` | {vf:.2f} | {vp:.2f} | {vf - vp:+.2f} |")
            lines.append("")

    # Separate reusable-buffer table
    lines.append("## Reusable-Buffer Results (Pass 1 = Second Call, Strictly Separate)")
    lines.append("")
    lines.append("| Build | Corpus | `D4_reuse_p1` call_ms | vs `D0_fresh` [95% CI] | user_ms | sys_ms | minflt | RSS KiB |")
    lines.append("|---|---|---:|---|---:|---:|---:|---:|")
    for build in ["default", "jcc32"]:
        for cname in CORPORA:
            k = (build, cname, "D4_reuse_p1")
            b = (build, cname, "D0_fresh")
            if not by_key.get(k):
                continue
            vals = [x["call_ms"] for x in sorted(by_key[k], key=lambda z: z["round"])]
            base = [x["call_ms"] for x in sorted(by_key[b], key=lambda z: z["round"])]
            g, lo, hi = paired_ratio_ci(vals, base)
            lines.append(
                f"| `{build}` | `{cname}` | {statistics.median(vals):.2f} | {g:.4f} [{lo:.4f}, {hi:.4f}] | "
                f"{med(k, 'user_ms'):.1f} | {med(k, 'sys_ms'):.1f} | {med(k, 'minflt'):.0f} | {med(k, 'rss_kb'):.0f} |"
            )
    lines.append("")

    # Fallback route comparison
    fb = by_key.get(("default", "wikidata-x4", "D_fallback"), [])
    if fb:
        lines.append("## Fallback Route Reference (`decode_parallel_shaped` / `src/whole.rs`, `default`, `wikidata-x4`, n=3)")
        lines.append("")
        lines.append("Separate API/path from direct route (shown for path trace only, NOT a matched direct-route arm):")
        lines.append(
            f"- `call_ms` med: **{statistics.median(x['call_ms'] for x in fb):.2f} ms**, "
            f"`drop_ms`: {statistics.median(x['drop_ms'] for x in fb):.2f} ms, "
            f"`user_ms`: {statistics.median(x['user_ms'] for x in fb):.1f}, "
            f"`sys_ms`: {statistics.median(x['sys_ms'] for x in fb):.1f}, "
            f"`minflt`: {statistics.median(x['minflt'] for x in fb):.0f}, "
            f"`rss_kb`: {statistics.median(x['rss_kb'] for x in fb):.0f}"
        )
        lines.append("")

    OUT_MD.write_text("\n".join(lines) + "\n")
    print(f"Wrote {OUT_MD}", flush=True)


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--summarize":
        rows = [json.loads(line) for line in OUT_JSONL.read_text().splitlines() if line.strip()]
        summarize(rows)
        return
    run_verify()
    run_census()
    run_strace()
    rows = run_timings()
    summarize(rows)


if __name__ == "__main__":
    main()
