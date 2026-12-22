#!/usr/bin/env python3
"""Verify and benchmark K0_stock, K1_chunked_mpw_128k, K2_tile_nt_stream (default + jcc32)."""
import json
import math
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
STAGED = REPO / "target" / "first-call-output-memory" / "staged-kernels"
OUT_JSONL = HERE / "results" / "kernels.jsonl"
OUT_MD = HERE / "results" / "kernels.md"
CHECKS_TXT = HERE / "results" / "checks.txt"

BINS = {
    "default": STAGED / "default" / "release" / "examples" / "kernel_probe",
    "jcc32": STAGED / "jcc32" / "release" / "examples" / "kernel_probe",
}

FIRST_CORPORA = {
    "wikidata-x4": (REPO / "target/first-call-output-memory/corpora/wikidata-x4.bz2", 7),
    "wikidata-distinct-1200": (REPO / "target/first-call-output-memory/corpora/wikidata-distinct-1200.bz2", 7),
    "text-x8": (REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2", 5),
    "text": (REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", 5),
    "random": (REPO / "research/pooled-division/corpora/random.bz2", 5),
    "records": (REPO / "research/pooled-division/corpora/records.bz2", 5),
}

REUSE_CORPORA = {
    "wikidata-x4": (REPO / "target/first-call-output-memory/corpora/wikidata-x4.bz2", 7),
    "wikidata-distinct-1200": (REPO / "target/first-call-output-memory/corpora/wikidata-distinct-1200.bz2", 7),
    "text-x8": (REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2", 5),
}

ALL_VERIFY = dict(FIRST_CORPORA)
ALL_VERIFY["runs"] = (REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2", 0)
ALL_VERIFY["pattern"] = (REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2", 0)

FIRST_ARMS = ["K0_stock", "K1_chunked_mpw_128k", "K2_tile_nt_stream"]
REUSE_ARMS = ["K0_reuse", "K1_reuse", "K2_reuse"]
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


def run_checks():
    log = []
    def emit(s):
        print(s, flush=True)
        log.append(s)

    emit("=== 1. Exactness verification (all 8 corpora, both builds, fresh + reuse) ===")
    for build, exe in BINS.items():
        for name, (path, _) in ALL_VERIFY.items():
            p = subprocess.run([str(exe), "verify", "4", str(path)], text=True, capture_output=True, check=True)
            emit(f"  {build} {name}: {p.stdout.strip()}")

    emit("=== 2. Simulated madvise refusal (K1_chunked_mpw_128k, default build) ===")
    for name in ["wikidata-x4", "wikidata-distinct-1200", "text-x8"]:
        path, _ = FIRST_CORPORA[name]
        p = subprocess.run([str(BINS["default"]), "refusal", "4", str(path)], text=True, capture_output=True, check=True)
        emit(f"  refusal {name}: {p.stdout.strip()}")

    emit("=== 3. 1,000 seeded malformed mutants (default build, K0/K1/K2 vs decode) ===")
    wiki_x1 = REPO / "target/first-call-output-memory/corpora/wikidata.bz2"
    text_f = REPO / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
    rand_f = REPO / "research/pooled-division/corpora/random.bz2"
    p = subprocess.run(
        [str(BINS["default"]), "mutants", "4", "20261222", "1000", str(wiki_x1), str(text_f), str(rand_f)],
        text=True, capture_output=True, check=True,
    )
    emit(f"  mutants: {p.stdout.strip()}")

    emit("=== 4. RLIMIT_AS parity (default build) ===")
    for label, limit_kb, cname in [
        ("384MiB_text-x8", 393216, "text-x8"),
        ("512MiB_wikidata-x4", 524288, "wikidata-x4"),
    ]:
        path, _ = FIRST_CORPORA[cname]
        rcs = {}
        for arm in FIRST_ARMS:
            p = subprocess.run(
                ["bash", "-c", f"ulimit -v {limit_kb} && {BINS['default']} {arm} 4 {path}"],
                text=True, capture_output=True,
            )
            rcs[arm] = p.returncode
        same = len(set(rcs.values())) == 1
        emit(f"  rlimit {label}: {rcs} parity={'PASS' if same else 'FAIL'}")
        assert same, f"RLIMIT_AS parity mismatch on {label}: {rcs}"

    emit("=== 5. strace madvise/mremap check (default build) ===")
    for arm in ["K1_chunked_mpw_128k", "K2_tile_nt_stream"]:
        for cname in ["wikidata-x4", "text-x8"]:
            path, _ = FIRST_CORPORA[cname]
            p = subprocess.run(
                ["strace", "-e", "trace=madvise,mremap", "-f", str(BINS["default"]), arm, "4", str(path)],
                text=True, capture_output=True,
            )
            mpw_ok = p.stderr.count("MADV_POPULATE_WRITE) = 0")
            mpw_err = sum(1 for l in p.stderr.splitlines() if "MADV_POPULATE_WRITE" in l and ") = -" in l)
            mremap_err = sum(1 for l in p.stderr.splitlines() if "mremap(" in l and ") = -" in l)
            emit(f"  strace {arm} {cname}: rc={p.returncode} mpw_ok={mpw_ok} mpw_err={mpw_err} mremap_err={mremap_err}")
            assert p.returncode == 0 and mremap_err == 0

    CHECKS_TXT.write_text("\n".join(log) + "\n")
    print(f"Wrote {CHECKS_TXT}", flush=True)


def run_timings():
    rows = []
    with open(OUT_JSONL, "w") as f:
        for build in ["default", "jcc32"]:
            exe = BINS[build]
            # First-call suite
            for cname, (path, rounds) in FIRST_CORPORA.items():
                for r in range(rounds):
                    order = FIRST_ARMS[r % len(FIRST_ARMS):] + FIRST_ARMS[:r % len(FIRST_ARMS)]
                    for arm in order:
                        p = subprocess.run([str(exe), arm, "4", str(path)], text=True, capture_output=True, check=True)
                        row = json.loads(p.stdout)
                        row["suite"] = "first_call"
                        row["build"] = build
                        row["corpus"] = cname
                        row["round"] = r
                        rows.append(row)
                        f.write(json.dumps(row) + "\n")
                    f.flush()
                print(f"first_call {build} {cname} ({rounds} rounds) done", flush=True)

            # Reusable-buffer suite (strictly separate)
            for cname, (path, rounds) in REUSE_CORPORA.items():
                for r in range(rounds):
                    order = REUSE_ARMS[r % len(REUSE_ARMS):] + REUSE_ARMS[:r % len(REUSE_ARMS)]
                    for arm in order:
                        p = subprocess.run([str(exe), arm, "4", str(path)], text=True, capture_output=True, check=True)
                        for line in p.stdout.splitlines():
                            row = json.loads(line)
                            row["suite"] = "reuse"
                            row["build"] = build
                            row["corpus"] = cname
                            row["round"] = r
                            rows.append(row)
                            f.write(json.dumps(row) + "\n")
                    f.flush()
                print(f"reuse {build} {cname} ({rounds} rounds) done", flush=True)
    return rows


def summarize(rows):
    fc = defaultdict(list)
    ru = defaultdict(list)
    for r in rows:
        if r["suite"] == "first_call":
            fc[(r["build"], r["corpus"], r["arm"])].append(r)
        else:
            ru[(r["build"], r["corpus"], r["arm"], r["pass"])].append(r)

    def med(lst, field):
        return statistics.median(x[field] for x in lst)

    lines = [
        "# Research Kernel Results: `K1_chunked_mpw_128k` and `K2_tile_nt_stream` (VM, `workers=4`)",
        "",
        "Host: 4-vCPU Intel Xeon KVM VM (Linux `6.18.65`, 2 MiB L2/core, 38.5 MiB L3, `thp=[madvise]`, `defrag=[madvise]`).",
        "Frozen predictions commit: `3362137326439e0739d496b547d869f0e950ada6` (`PREDICTIONS.md`, committed BEFORE any kernel timing).",
        "Staged source pin: `4d84d9448edd36b86dda62a448cad677af9017c6` (zero edits to repo `src/`).",
        "VM timings are exploratory screens, NOT i9-10900K results. First-call and reusable-buffer tables are strictly separate.",
        "",
        "## 1. First-Call Results (Fresh Output, Single Call per Subprocess)",
        "",
    ]

    verdicts = {"k1_x4": {}, "k1_dist": {}, "k1_guards": [], "k1_rss_ok": True, "k2_x4": {}, "k2_reuse_x4": {}}

    for build in ["default", "jcc32"]:
        lines.append(f"### Build: `{build}`")
        lines.append("")
        lines.append("| Corpus | Arm | call_ms med | vs `K0_stock` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB | mpw_calls / bytes / fails | nt_bytes |")
        lines.append("|---|---|---:|---|---:|---:|---:|---:|---:|---|---:|")
        for cname in FIRST_CORPORA:
            base_rows = sorted(fc[(build, cname, "K0_stock")], key=lambda z: z["round"])
            base_vals = [x["call_ms"] for x in base_rows]
            base_rss = med(base_rows, "rss_kb")
            for arm in FIRST_ARMS:
                xs = sorted(fc[(build, cname, arm)], key=lambda z: z["round"])
                vals = [x["call_ms"] for x in xs]
                g, lo, hi = paired_ratio_ci(vals, base_vals)
                rss = med(xs, "rss_kb")
                if arm == "K1_chunked_mpw_128k":
                    if cname == "wikidata-x4":
                        verdicts["k1_x4"][build] = (g, lo, hi, statistics.median(vals) / statistics.median(base_vals))
                    elif cname == "wikidata-distinct-1200":
                        verdicts["k1_dist"][build] = (g, lo, hi, statistics.median(vals) / statistics.median(base_vals))
                    else:
                        verdicts["k1_guards"].append((build, cname, g, lo, hi))
                    if rss > base_rss * 1.01:
                        verdicts["k1_rss_ok"] = False
                if arm == "K2_tile_nt_stream" and cname == "wikidata-x4":
                    verdicts["k2_x4"][build] = (g, lo, hi)
                lines.append(
                    f"| `{cname}` | `{arm}` | {statistics.median(vals):.2f} | {g:.4f} [{lo:.4f}, {hi:.4f}] | "
                    f"{med(xs, 'drop_ms'):.2f} | {med(xs, 'user_ms'):.1f} | {med(xs, 'sys_ms'):.1f} | "
                    f"{med(xs, 'minflt'):.0f} | {rss:.0f} | "
                    f"{med(xs, 'mpw_calls'):.0f} / {med(xs, 'mpw_bytes'):.0f} / {med(xs, 'mpw_fails'):.0f} | "
                    f"{med(xs, 'nt_bytes'):.0f} |"
                )
        lines.append("")

    # Strictly separate reusable-buffer table (Pass 1)
    lines.append("## 2. Reusable-Buffer Results (Pass 1 = Second Call, Strictly Separate)")
    lines.append("")
    lines.append("| Build | Corpus | Arm | p1 call_ms med | vs `K0_reuse` p1 [95% CI] | user_ms | sys_ms | minflt | RSS KiB | mpw_calls | nt_bytes | p0 call_ms (excl.) |")
    lines.append("|---|---|---|---:|---|---:|---:|---:|---:|---:|---:|---:|")
    for build in ["default", "jcc32"]:
        for cname in REUSE_CORPORA:
            base_rows = sorted(ru[(build, cname, "K0_reuse", 1)], key=lambda z: z["round"])
            base_vals = [x["call_ms"] for x in base_rows]
            for arm in REUSE_ARMS:
                xs = sorted(ru[(build, cname, arm, 1)], key=lambda z: z["round"])
                p0 = sorted(ru[(build, cname, arm, 0)], key=lambda z: z["round"])
                vals = [x["call_ms"] for x in xs]
                g, lo, hi = paired_ratio_ci(vals, base_vals)
                if arm == "K2_reuse" and cname == "wikidata-x4":
                    verdicts["k2_reuse_x4"][build] = (g, lo, hi, statistics.median(vals) / statistics.median(base_vals))
                lines.append(
                    f"| `{build}` | `{cname}` | `{arm}` | {statistics.median(vals):.2f} | {g:.4f} [{lo:.4f}, {hi:.4f}] | "
                    f"{med(xs, 'user_ms'):.1f} | {med(xs, 'sys_ms'):.1f} | {med(xs, 'minflt'):.0f} | "
                    f"{med(xs, 'rss_kb'):.0f} | {med(xs, 'mpw_calls'):.0f} | {med(xs, 'nt_bytes'):.0f} | "
                    f"{med(p0, 'call_ms'):.2f} |"
                )
    lines.append("")

    # Score frozen rules
    k1_ok = (
        all(verdicts["k1_x4"][b][2] < 0.985 for b in ["default", "jcc32"])
        and all(verdicts["k1_dist"][b][3] <= 0.98 for b in ["default", "jcc32"])
        and all(lo <= 1.03 for (_, _, _, lo, _) in verdicts["k1_guards"])
        and verdicts["k1_rss_ok"]
    )
    k2_fc_ok = all(verdicts["k2_x4"][b][2] < 0.98 for b in ["default", "jcc32"])
    k2_ru_ok = all(verdicts["k2_reuse_x4"][b][3] <= 0.99 for b in ["default", "jcc32"])

    lines.append("## 3. Frozen Rule Verdicts (`PREDICTIONS.md` @ `336213732643`)")
    lines.append("")
    lines.append(f"- **`K1_chunked_mpw_128k` (first-call):** **{'KEEP' if k1_ok else 'STOP'}**")
    for b in ["default", "jcc32"]:
        g, lo, hi, mr = verdicts["k1_x4"][b]
        lines.append(f"  - `wikidata-x4` `{b}`: gmean {g:.4f} [{lo:.4f}, {hi:.4f}] (bar hi < 0.985: {'PASS' if hi < 0.985 else 'FAIL'})")
        gd, lod, hid, mrd = verdicts["k1_dist"][b]
        lines.append(f"  - `wikidata-distinct-1200` `{b}`: gmean {gd:.4f} [{lod:.4f}, {hid:.4f}], med ratio {mrd:.4f} (bar <= 0.98: {'PASS' if mrd <= 0.98 else 'FAIL'})")
    bad_guards = [(b, c, lo) for (b, c, _, lo, _) in verdicts["k1_guards"] if lo > 1.03]
    lines.append(f"  - Guard regressions (CI lo > 1.03): {bad_guards if bad_guards else 'none (PASS)'}")
    lines.append(f"  - Peak RSS <= 1.01x K0: {'PASS' if verdicts['k1_rss_ok'] else 'FAIL'}")
    lines.append(f"- **`K2_tile_nt_stream` (first-call):** **{'KEEP' if k2_fc_ok else 'STOP'}**")
    for b in ["default", "jcc32"]:
        g, lo, hi = verdicts["k2_x4"][b]
        lines.append(f"  - `wikidata-x4` `{b}`: gmean {g:.4f} [{lo:.4f}, {hi:.4f}] (bar hi < 0.98: {'PASS' if hi < 0.98 else 'FAIL'})")
    lines.append(f"- **`K2_tile_nt_stream` (reusable-buffer pass 1, separate):** **{'OPENING' if k2_ru_ok else 'STOP'}**")
    for b in ["default", "jcc32"]:
        g, lo, hi, mr = verdicts["k2_reuse_x4"][b]
        lines.append(f"  - `wikidata-x4` `{b}`: gmean {g:.4f} [{lo:.4f}, {hi:.4f}], med ratio {mr:.4f} (bar <= 0.99: {'PASS' if mr <= 0.99 else 'FAIL'})")
    lines.append("")

    OUT_MD.write_text("\n".join(lines) + "\n")
    print(f"Wrote {OUT_MD}", flush=True)


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "--summarize":
        rows = [json.loads(line) for line in OUT_JSONL.read_text().splitlines() if line.strip()]
        summarize(rows)
        return
    run_checks()
    rows = run_timings()
    summarize(rows)


if __name__ == "__main__":
    main()
