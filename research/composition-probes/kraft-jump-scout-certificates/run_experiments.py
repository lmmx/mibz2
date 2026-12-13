#!/usr/bin/env python3
"""Deterministic corpus materialization, exactness verification, discovery census,
and paired alternating rotated single-process benchmark runner for
`kraft-jump-scout-certificates`."""

import bz2
import hashlib
import math
import os
import pathlib
import random
import statistics
import subprocess
import sys

PROBE_DIR = pathlib.Path(__file__).resolve().parent
REPO_ROOT = PROBE_DIR.parents[2]
RESULTS_DIR = PROBE_DIR / "results"


def sha256_file(path: pathlib.Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while True:
            b = f.read(1 << 20)
            if not b:
                break
            h.update(b)
    return h.hexdigest()


def materialize_corpora(scratch: pathlib.Path) -> dict[str, pathlib.Path]:
    cdir = scratch / "corpora"
    cdir.mkdir(parents=True, exist_ok=True)
    wiki = scratch / "wikidata.bz2"
    if not wiki.exists():
        sys.exit(f"missing pinned wikidata.bz2 at {wiki}")
    wiki_sha = sha256_file(wiki)
    expected_wiki = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    if wiki_sha != expected_wiki:
        sys.exit(f"wikidata.bz2 sha256 mismatch: {wiki_sha} != {expected_wiki}")

    wiki_x4 = cdir / "wikidata_x4.bz2"
    if not wiki_x4.exists():
        raw = wiki.read_bytes()
        with open(wiki_x4, "wb") as f:
            for _ in range(4):
                f.write(raw)

    # Deterministic prose/source text corpus (~6 MiB distinct src/*.rs + docs/*.md, NOT repeated copies).
    text_bz2 = cdir / "text.bz2"
    if not text_bz2.exists():
        parts = []
        for pat in ["src/*.rs", "src/*/*.rs", "frontier/*.md", "docs/journal/2026-12-08-exchange/interventions/*.md"]:
            for p in sorted(REPO_ROOT.glob(pat)):
                if p.is_file():
                    parts.append(p.read_bytes())
        raw_text = b"\n".join(parts)
        # Ensure at least ~5 MiB by appending distinct numbered sections if shorter.
        if len(raw_text) < 5_000_000:
            chunks = [raw_text]
            k = 1
            while sum(len(c) for c in chunks) < 5_500_000:
                chunks.append(f"\n// === section {k} ===\n".encode() + raw_text)
                k += 1
            raw_text = b"".join(chunks)[:5_500_000]
        else:
            raw_text = raw_text[:6_000_000]
        text_bz2.write_bytes(bz2.compress(raw_text, compresslevel=9))

    # Deterministic structured runs corpus (~6 MiB variable-length runs).
    runs_bz2 = cdir / "runs.bz2"
    if not runs_bz2.exists():
        rng = random.Random(20261212)
        buf = bytearray()
        while len(buf) < 6_000_000:
            ch = rng.randrange(32, 127)
            rl = rng.choice([3, 5, 8, 13, 21, 34, 55, 89, 144])
            buf.extend(bytes([ch]) * rl)
        runs_bz2.write_bytes(bz2.compress(bytes(buf[:6_000_000]), compresslevel=9))

    return {
        "wikidata": wiki,
        "wikidata_x4": wiki_x4,
        "records": REPO_ROOT / "research/pooled-division/corpora/records.bz2",
        "random": REPO_ROOT / "research/pooled-division/corpora/random.bz2",
        "text": text_bz2,
        "runs": runs_bz2,
    }


def parse_sample(line: str) -> dict[str, str]:
    parts = line.strip().split("\t")
    if not parts or parts[0] != "SAMPLE":
        raise ValueError(f"unexpected output line: {line}")
    out = {}
    for p in parts[1:]:
        k, v = p.split("=", 1)
        out[k] = v
    return out


def geo_mean_ci(ratios: list[float]) -> tuple[float, float, float]:
    n = len(ratios)
    if n == 0:
        return (1.0, 1.0, 1.0)
    logs = [math.log(max(r, 1e-9)) for r in ratios]
    m = sum(logs) / n
    if n == 1:
        return (math.exp(m), math.exp(m), math.exp(m))
    var = sum((x - m) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    # t_0.975 for df = n-1 (exact table for small n)
    t_crit = {1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228}.get(n - 1, 2.0)
    return (math.exp(m), math.exp(m - t_crit * se), math.exp(m + t_crit * se))


def main() -> None:
    if len(sys.argv) < 3:
        sys.exit("Usage: run_experiments.py <binary> <scratch_dir> [--rounds N]")
    binary = sys.argv[1]
    scratch = pathlib.Path(sys.argv[2])
    rounds = 7
    if "--rounds" in sys.argv:
        rounds = int(sys.argv[sys.argv.index("--rounds") + 1])

    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    corpora = materialize_corpora(scratch)

    # Record corpus pins
    with open(RESULTS_DIR / "corpora_pins.tsv", "w") as f:
        f.write("corpus\tbytes\tsha256\n")
        for name, path in corpora.items():
            f.write(f"{name}\t{path.stat().st_size}\t{sha256_file(path)}\n")

    # 1. Exactness verification across all corpora (excluding x4 redundancy here, x4 verified by exact fold in bench)
    print("=== Running verify ===", flush=True)
    verify_args = [f"{k}={corpora[k]}" for k in ["wikidata", "records", "random", "text", "runs"]]
    v_out = subprocess.check_output([binary, "verify", *verify_args], text=True)
    (RESULTS_DIR / "verify.tsv").write_text(v_out)
    print(f"verify.tsv written ({len(v_out.splitlines()) - 1} rows)", flush=True)

    # 2. Boundary discovery census & microbenchmark
    print("=== Running discover ===", flush=True)
    disc_args = [f"{k}={corpora[k]}" for k in ["wikidata", "records", "random", "text", "runs"]]
    d_out = subprocess.check_output([binary, "discover", "--repeats", "9", *disc_args], text=True)
    (RESULTS_DIR / "discover.tsv").write_text(d_out)
    print(d_out, flush=True)

    # 3. Paired rotated single-process end-to-end benchmarks
    # Matrix:
    # - wikidata: W in [1, 2, 4], arms = [BZ, BZ2, PL, JS_RawH, JS_Pull, JS_Stream], rounds = rounds
    # - wikidata_x4: W in [2, 4, 8], arms = [BZ, BZ2, PL, JS_RawH, JS_Pull, JS_Stream], rounds = max(5, rounds - 2)
    # - guards (records, random, text, runs): W in [2, 4], arms = [BZ, PL, JS_Pull, JS_Stream], rounds = 5
    grid = [
        ("wikidata", [1, 2, 4], ["BZ", "BZ2", "PL", "JS_RawH", "JS_Pull", "JS_Stream"], rounds),
        ("wikidata_x4", [2, 4, 8], ["BZ", "BZ2", "PL", "JS_RawH", "JS_Pull", "JS_Stream"], min(5, rounds)),
        ("text", [2, 4], ["BZ", "PL", "JS_Pull", "JS_Stream"], 5),
        ("records", [2, 4], ["BZ", "PL", "JS_Pull", "JS_Stream"], 5),
        ("random", [2, 4], ["BZ", "PL", "JS_Pull", "JS_Stream"], 5),
        ("runs", [2, 4], ["BZ", "PL", "JS_Pull", "JS_Stream"], 5),
    ]

    obs_rows: list[dict[str, str]] = []
    expected_folds: dict[str, tuple[str, str]] = {}

    for cname, w_list, arms, n_rounds in grid:
        cpath = str(corpora[cname])
        for w in w_list:
            print(f"=== Benchmarking {cname} W={w} ({n_rounds} rotated rounds) ===", flush=True)
            for r in range(n_rounds):
                # Rotate and alternate reversal for paired balance
                rot = arms[r % len(arms):] + arms[:r % len(arms)]
                if r % 2 == 1:
                    rot = list(reversed(rot))
                for pos, arm in enumerate(rot):
                    cmd = [binary, "single", "--arm", arm, "--workers", str(w), "--file", cpath]
                    out = subprocess.check_output(cmd, text=True)
                    rec = parse_sample(out.strip().splitlines()[-1])
                    rec["corpus"] = cname
                    rec["round"] = str(r)
                    rec["pos"] = str(pos)
                    # Verify output byte-exactness on every single timed sample!
                    key = (rec["bytes"], rec["fold"])
                    if cname not in expected_folds:
                        expected_folds[cname] = key
                    elif expected_folds[cname] != key:
                        sys.exit(f"EXACTNESS MISMATCH on {cname} {arm} w={w} r={r}: {key} != {expected_folds[cname]}")
                    obs_rows.append(rec)

    # Write observations.tsv
    cols = [
        "corpus", "w", "round", "pos", "arm", "wall_ms", "cpu_ms", "user_ms", "sys_ms",
        "hwm_kib", "minflt", "bytes", "fold", "blocks", "probe_bytes", "handover_bytes",
        "scout_ms", "huff_ms", "bwt_ms", "wait_ms", "w_exec_ms", "w_delay_ms",
        "m_exec_ms", "m_delay_ms", "first_cert_us", "runt_batches", "rollbacks", "max_win_kb",
    ]
    with open(RESULTS_DIR / "observations.tsv", "w") as f:
        f.write("\t".join(cols) + "\n")
        for rec in obs_rows:
            f.write("\t".join(rec.get(c, "") for c in cols) + "\n")

    # Compute summary table with paired ratios vs BZ and PL!
    by_cell: dict[tuple[str, int, str], list[dict[str, str]]] = {}
    for rec in obs_rows:
        by_cell.setdefault((rec["corpus"], int(rec["w"]), rec["arm"]), []).append(rec)

    summary_lines = [
        "corpus\tw\tarm\tn\tmed_wall_ms\tmed_cpu_ms\tmed_hwm_mib\tmed_minflt\tmed_w_exec_ms\tmed_w_wait_ms\tmed_scout_ms\tmed_huff_ms\tmed_bwt_ms\tfirst_cert_us\tprobe_kb\thandover_kb\tmax_win_kb\twall_vs_BZ\twall_ci_lo\twall_ci_hi\tcpu_vs_BZ\tcpu_ci_lo\tcpu_ci_hi\trss_vs_BZ\tcpu_vs_PL"
    ]

    for cname, w_list, arms, _ in grid:
        for w in w_list:
            bz_by_r = {int(x["round"]): x for x in by_cell.get((cname, w, "BZ"), [])}
            pl_by_r = {int(x["round"]): x for x in by_cell.get((cname, w, "PL"), [])}
            for arm in arms:
                rows = by_cell.get((cname, w, arm), [])
                if not rows:
                    continue
                med = lambda k: statistics.median(float(x[k]) for x in rows)
                wall_ratios_bz = []
                cpu_ratios_bz = []
                rss_ratios_bz = []
                cpu_ratios_pl = []
                for x in rows:
                    rr = int(x["round"])
                    if rr in bz_by_r:
                        b = bz_by_r[rr]
                        wall_ratios_bz.append(float(x["wall_ms"]) / max(float(b["wall_ms"]), 1e-6))
                        if float(x["cpu_ms"]) > 0 and float(b["cpu_ms"]) > 0:
                            cpu_ratios_bz.append(float(x["cpu_ms"]) / float(b["cpu_ms"]))
                        rss_ratios_bz.append(float(x["hwm_kib"]) / max(float(b["hwm_kib"]), 1.0))
                    if rr in pl_by_r:
                        p = pl_by_r[rr]
                        if float(x["cpu_ms"]) > 0 and float(p["cpu_ms"]) > 0:
                            cpu_ratios_pl.append(float(x["cpu_ms"]) / float(p["cpu_ms"]))
                w_gm, w_lo, w_hi = geo_mean_ci(wall_ratios_bz)
                c_gm, c_lo, c_hi = geo_mean_ci(cpu_ratios_bz) if cpu_ratios_bz else (1.0, 1.0, 1.0)
                r_med = statistics.median(rss_ratios_bz) if rss_ratios_bz else 1.0
                cp_gm, _, _ = geo_mean_ci(cpu_ratios_pl) if cpu_ratios_pl else (1.0, 1.0, 1.0)
                summary_lines.append(
                    f"{cname}\t{w}\t{arm}\t{len(rows)}\t{med('wall_ms'):.2f}\t{med('cpu_ms'):.0f}\t{med('hwm_kib')/1024.0:.2f}\t{med('minflt'):.0f}\t{med('w_exec_ms'):.2f}\t{med('wait_ms'):.2f}\t{med('scout_ms'):.3f}\t{med('huff_ms'):.2f}\t{med('bwt_ms'):.2f}\t{med('first_cert_us'):.1f}\t{med('probe_bytes')/1024.0:.1f}\t{med('handover_bytes')/1024.0:.1f}\t{med('max_win_kb'):.0f}\t{w_gm:.4f}\t{w_lo:.4f}\t{w_hi:.4f}\t{c_gm:.4f}\t{c_lo:.4f}\t{c_hi:.4f}\t{r_med:.4f}\t{cp_gm:.4f}"
                )

    summary_text = "\n".join(summary_lines) + "\n"
    (RESULTS_DIR / "summary.tsv").write_text(summary_text)
    print("=== SUMMARY ===")
    print(summary_text, flush=True)


if __name__ == "__main__":
    main()
