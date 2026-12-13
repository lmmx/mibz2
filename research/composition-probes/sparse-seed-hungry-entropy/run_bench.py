"""Corpus prep, exactness gate, Grid A/B runner, and statistical scorer."""

from __future__ import annotations

import bz2
import hashlib
import json
import random
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "sparse-seed-hungry-entropy"
CORPUS_DIR = OUT / "corpus"
BIN = OUT / "bin"
RES = HERE / "results"
RES.mkdir(parents=True, exist_ok=True)

PINNED_WIKIDATA_SHA = "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
PINNED_X4_FOLD = 2207528678264994632

OBS_HEADER = (
    "grid\tcorpus\trepeat\tbin\tarm\tkernel\tworkers\tround\tpos\t"
    "wall_ms\tcpu_ms\tsys_ms\tsched_cpu_ms\trss_kb\tminflt\tblocks\t"
    "bytes_probed\tprobe_pct\tfp_rej\thits_fin\thits_cert\thits_ent\t"
    "wasted\tprimary_scan\twork_sleeps\tfallback\t"
    "main_run_ms\tscan_run_ms\tscan_wait_ms\twork_run_ms\twork_wait_ms\t"
    "raw_bytes\tfold"
)


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def cmd_prep() -> None:
    """Build pinned wikidata.bz2, wikidata_1stream.bz2, and deterministic guard corpora."""
    CORPUS_DIR.mkdir(parents=True, exist_ok=True)
    win_dir = CORPUS_DIR / "windows" / "wikidata-20261019"
    assert win_dir.exists(), f"missing {win_dir}"

    wd_12 = CORPUS_DIR / "wikidata.bz2"
    wd_1 = CORPUS_DIR / "wikidata_1stream.bz2"
    subprocess.run(
        [str(BIN / "stock"), "build-wikidata", str(win_dir), str(wd_12), str(wd_1)],
        check=True,
    )
    got_sha = sha256_file(wd_12)
    assert got_sha == PINNED_WIKIDATA_SHA, f"wikidata.bz2 SHA mismatch: {got_sha}"

    # Verify Python bz2 parity on both 12-stream and 1-stream wikidata
    raw_12 = bz2.decompress(wd_12.read_bytes())
    raw_1 = bz2.decompress(wd_1.read_bytes())
    assert raw_12 == raw_1, "wikidata 1-stream vs 12-stream raw mismatch"
    assert len(raw_12) == 209_700_196, f"unexpected raw len {len(raw_12)}"
    del raw_12, raw_1

    # 1. text.bz2: ~18 MiB structured English-like prose (level 9)
    rng = random.Random(20261212)
    vocab = [
        b"the ", b"decoder ", b"entropy ", b"parallel ", b"stream ", b"block ",
        b"boundary ", b"certificate ", b"worker ", b"scanner ", b"cache ", b"memory ",
        b"throughput ", b"latency ", b"wikidata ", b"sequence ", b"interval ", b"order ",
        b"exact ", b"reconcile ", b"sparse ", b"seed ", b"chain ", b"window ",
        b"with ", b"without ", b"across ", b"between ", b"during ", b"under ",
        b"zero ", b"copy ", b"validation ", b"header ", b"magic ", b"bytes.\n",
    ]
    text_chunks = []
    tot = 0
    while tot < 18 * 1024 * 1024:
        line = b"".join(rng.choices(vocab, k=24))
        text_chunks.append(line)
        tot += len(line)
    (CORPUS_DIR / "text.bz2").write_bytes(bz2.compress(b"".join(text_chunks), compresslevel=9))

    # 2. random.bz2: 8 MiB incompressible random bytes (giant ~840 KiB blocks > 256/512 KiB stripes!)
    rnd = random.Random(20261213).randbytes(8 * 1024 * 1024)
    (CORPUS_DIR / "random.bz2").write_bytes(bz2.compress(rnd, compresslevel=9))

    # 3. runs.bz2: 26 MiB high-expansion runs (tests output buffer RSS bounds)
    rng_r = random.Random(20261214)
    runs_chunks = []
    tot = 0
    while tot < 26 * 1024 * 1024:
        b = bytes([rng_r.randrange(32, 126)])
        n = rng_r.choice([17, 64, 255, 1024, 4096, 16384])
        runs_chunks.append(b * n)
        tot += n
    (CORPUS_DIR / "runs.bz2").write_bytes(bz2.compress(b"".join(runs_chunks), compresslevel=9))

    # 4. multistream_mixed.bz2: levels 1, 3, 5, 9 + empty 0-block streams (levels 2 & 7)
    rng_m = random.Random(20261215)
    ms_parts = []
    for lvl, sz in [(1, 1_200_000), (2, 0), (3, 1_800_000), (5, 2_200_000), (7, 0), (9, 3_000_000)]:
        if sz == 0:
            ms_parts.append(bz2.compress(b"", compresslevel=lvl))
        else:
            payload = b"".join(rng_m.choices(vocab, k=sz // 8))
            ms_parts.append(bz2.compress(payload, compresslevel=lvl))
    (CORPUS_DIR / "multistream_mixed.bz2").write_bytes(b"".join(ms_parts))

    manifest = {}
    for name in (
        "wikidata.bz2",
        "wikidata_1stream.bz2",
        "text.bz2",
        "random.bz2",
        "runs.bz2",
        "multistream_mixed.bz2",
    ):
        p = CORPUS_DIR / name
        manifest[name] = {"bytes": p.stat().st_size, "sha256": sha256_file(p)}
    (RES / "corpora.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print("PREPARED CORPORA:")
    for k, v in manifest.items():
        print(f"  {k:24s} {v['bytes']:>10d} B  sha256={v['sha256'][:16]}")


def cmd_exact() -> None:
    """Run pre-timing exactness gate on both stock and overlay binaries."""
    logs = []
    for bname in ("stock", "overlay"):
        print(f"=== EXACTNESS ({bname}) ===", flush=True)
        r = subprocess.run(
            [str(BIN / bname), "exact", str(CORPUS_DIR)],
            check=True,
            capture_output=True,
            text=True,
        )
        print(r.stdout, end="")
        logs.append(f"=== {bname} ===\n{r.stdout}")
    (RES / "exact.txt").write_text("\n".join(logs), encoding="utf-8")


def cmd_grid_a(rounds: int) -> None:
    """Run Grid A discovery microbenchmark."""
    r = subprocess.run(
        [str(BIN / "stock"), "grid-a", str(CORPUS_DIR), str(rounds)],
        check=True,
        capture_output=True,
        text=True,
    )
    (RES / "grid_a.tsv").write_text(r.stdout, encoding="utf-8")
    print(f"WROTE {RES / 'grid_a.tsv'} ({len(r.stdout.splitlines()) - 1} rows)")


def run_one_obs(
    grid: str,
    corpus: str,
    repeat: int,
    bin_name: str,
    arm: str,
    kernel: str,
    workers: int,
    rnd: int,
    pos: int,
    expected_fold: int | None,
) -> str:
    p = CORPUS_DIR / corpus
    r = subprocess.run(
        [str(BIN / bin_name), "run", arm, kernel, str(workers), str(p), str(repeat)],
        check=True,
        capture_output=True,
        text=True,
    )
    line = r.stdout.strip()
    parts = line.split("\t")
    got_fold = int(parts[-1])
    if expected_fold is not None:
        assert got_fold == expected_fold, (
            f"FOLD MISMATCH {corpus}x{repeat} {bin_name} {arm}/{kernel}/w{workers}: "
            f"got {got_fold}, want {expected_fold}"
        )
    # line starts with arm\tkernel\tworkers\t... -> skip first 3 cols to avoid dup
    rest = "\t".join(parts[3:])
    return f"{grid}\t{corpus}\t{repeat}\t{bin_name}\t{arm}\t{kernel}\t{workers}\t{rnd}\t{pos}\t{rest}"


def cmd_grid_b(rounds_primary: int, rounds_guard: int) -> None:
    """Run balanced randomized fresh-process Grid B1 (wikidata x4) and B2 (guards)."""
    rng = random.Random(2026121201)
    out_path = RES / "grid_b.tsv"
    rows: list[str] = [OBS_HEADER]

    # Grid B1: Primary wikidata x4 across W in {1, 2, 4, 8}
    # Balanced across all arms x {C, FT} within each (W, round)
    b1_specs: list[tuple[str, str, str]] = [
        ("overlay", "BZ", "C"),
        ("overlay", "BZ", "FT"),
        ("overlay", "BZ2", "C"),
        ("overlay", "BZ2", "FT"),
        ("overlay", "P", "C"),
        ("overlay", "P", "FT"),
        ("overlay", "SP", "C"),
        ("overlay", "SP", "FT"),
        ("overlay", "BZ_slice", "C"),
        ("overlay", "BZ_slice", "FT"),
        ("overlay", "HSW", "C"),
        ("overlay", "HSW", "FT"),
        ("overlay", "HSE", "C"),
        ("overlay", "HSE", "FT"),
        # Unpatched stock-binary controls (zero overlay layout shift)
        ("stock", "BZ", "C"),
        ("stock", "P", "C"),
        ("stock", "SP", "C"),
        ("stock", "HSW", "C"),
    ]
    worker_list = [1, 2, 4, 8]
    total_b1 = rounds_primary * len(worker_list) * len(b1_specs)
    done = 0
    for r in range(1, rounds_primary + 1):
        for w in worker_list:
            order = list(b1_specs)
            rng.shuffle(order)
            for pos, (bname, arm, kern) in enumerate(order, 1):
                row = run_one_obs(
                    "B1_primary",
                    "wikidata.bz2",
                    4,
                    bname,
                    arm,
                    kern,
                    w,
                    r,
                    pos,
                    PINNED_X4_FOLD,
                )
                rows.append(row)
                done += 1
                if done % 20 == 0 or done == total_b1:
                    print(f"[B1] {done}/{total_b1} (r={r} w={w} {bname}:{arm}/{kern})", flush=True)
            # Flush checkpoint after each (r, w)
            out_path.write_text("\n".join(rows) + "\n", encoding="utf-8")

    # Grid B2: Guard corpora (wikidata_1stream, text, random, runs, multistream_mixed)
    guard_corpora = [
        ("wikidata_1stream.bz2", 1, ["C", "FT"]),
        ("text.bz2", 1, ["C"]),
        ("random.bz2", 1, ["C"]),
        ("runs.bz2", 1, ["C"]),
        ("multistream_mixed.bz2", 1, ["C"]),
    ]
    guard_arms = ["BZ", "P", "SP", "BZ_slice", "HSW", "HSE"]
    guard_folds: dict[str, int] = {}

    for cname, rep, kerns in guard_corpora:
        specs = [("overlay", a, k) for a in guard_arms for k in kerns]
        for r in range(1, rounds_guard + 1):
            for w in (2, 8):
                order = list(specs)
                rng.shuffle(order)
                for pos, (bname, arm, kern) in enumerate(order, 1):
                    row = run_one_obs(
                        "B2_guard",
                        cname,
                        rep,
                        bname,
                        arm,
                        kern,
                        w,
                        r,
                        pos,
                        guard_folds.get(cname),
                    )
                    if cname not in guard_folds:
                        guard_folds[cname] = int(row.split("\t")[-1])
                    rows.append(row)
        print(f"[B2] finished guard {cname}", flush=True)
        out_path.write_text("\n".join(rows) + "\n", encoding="utf-8")

    print(f"WROTE {out_path} ({len(rows) - 1} observations)")


def med(xs: list[float]) -> float:
    return statistics.median(xs) if xs else float("nan")


def cmd_analyze() -> None:
    """Summarize Grid A and Grid B and evaluate pre-registered gates G1, G2, G3."""
    lines: list[str] = []
    lines.append("# Statistical Summary: sparse-seed-hungry-entropy\n")

    # --- Grid A ---
    ga_path = RES / "grid_a.tsv"
    if ga_path.exists():
        rows = [l.split("\t") for l in ga_path.read_text().splitlines()[1:] if l.strip()]
        by_key: dict[tuple[str, str, int], list[dict]] = {}
        for r in rows:
            k = (r[0], r[1], int(r[2]))
            by_key.setdefault(k, []).append(
                {
                    "wall_ms": float(r[4]),
                    "cpu_ms": float(r[5]),
                    "probed": int(r[6]),
                    "total": int(r[7]),
                    "pct": float(r[8]),
                    "seeds": int(r[9]),
                    "fp": int(r[10]),
                    "gbps": float(r[11]),
                }
            )
        lines.append("## Grid A: Boundary Discovery Microbenchmark (Medians across rounds)\n")
        lines.append("| Corpus | T | `pooled` wall (ms) | `f4_blk` wall (ms) | `seed_256k` wall (ms) | `seed_512k` wall (ms) | `seed_512k` probe % | Speedup `pooled / seed_512k` | `seed_512k` eff GB/s |")
        lines.append("|---|---:|---:|---:|---:|---:|---:|---:|---:|")
        for corpus in ("wikidata_x4", "wikidata_1stream", "text", "random", "runs", "multistream_mixed"):
            for t in (1, 2):
                p = by_key.get((corpus, "pooled", t), [])
                f4 = by_key.get((corpus, "f4_blk", t), [])
                s2 = by_key.get((corpus, "seed_256k", t), [])
                s5 = by_key.get((corpus, "seed_512k", t), [])
                if not p or not s5:
                    continue
                pw = med([x["wall_ms"] for x in p])
                f4w = med([x["wall_ms"] for x in f4])
                s2w = med([x["wall_ms"] for x in s2])
                s5w = med([x["wall_ms"] for x in s5])
                pct = s5[0]["pct"]
                spd = pw / max(s5w, 1e-6)
                gbps = med([x["gbps"] for x in s5])
                lines.append(
                    f"| `{corpus}` | {t} | {pw:.3f} | {f4w:.3f} | {s2w:.3f} | **{s5w:.3f}** | {pct:.2f}% | **{spd:.1f}x** | {gbps:.1f} |"
                )
        lines.append("")

    # --- Grid B ---
    gb_path = RES / "grid_b.tsv"
    if gb_path.exists():
        raw = [l.split("\t") for l in gb_path.read_text().splitlines()[1:] if l.strip()]
        obs = []
        for r in raw:
            obs.append(
                {
                    "grid": r[0],
                    "corpus": r[1],
                    "repeat": int(r[2]),
                    "bin": r[3],
                    "arm": r[4],
                    "kernel": r[5],
                    "w": int(r[6]),
                    "round": int(r[7]),
                    "wall": float(r[9]),
                    "cpu": float(r[10]),
                    "sys": float(r[11]),
                    "sched_cpu": float(r[12]),
                    "rss": int(r[13]),
                    "minflt": int(r[14]),
                    "blocks": int(r[15]),
                    "probed": int(r[16]),
                    "probe_pct": float(r[17]),
                    "fp_rej": int(r[18]),
                    "hits_fin": int(r[19]),
                    "hits_cert": int(r[20]),
                    "hits_ent": int(r[21]),
                    "wasted": int(r[22]),
                    "primary_scan": int(r[23]),
                    "work_sleeps": int(r[24]),
                    "fallback": int(r[25]),
                    "main_run": float(r[26]),
                    "scan_run": float(r[27]),
                    "scan_wait": float(r[28]),
                    "work_run": float(r[29]),
                    "work_wait": float(r[30]),
                }
            )

        lines.append("## Grid B1: Primary `wikidata x4` (1,724 blocks, 838.8 MB, Medians across rounds)\n")
        for w in (1, 2, 4, 8):
            lines.append(f"### W = {w}\n")
            lines.append("| Bin | Arm | Kern | Wall (ms) | CPU ticks (ms) | Sys (ms) | Sched CPU (ms) | Scan run (ms) | Work run (ms) | RSS (MiB) | minflt | Probe % | Primary / Hits (fin+cert+ent) / Wasted | Sleeps |")
            lines.append("|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|")
            sub = [x for x in obs if x["grid"] == "B1_primary" and x["w"] == w]
            keys = sorted({(x["bin"], x["arm"], x["kernel"]) for x in sub})
            for b, a, k in keys:
                xs = [x for x in sub if x["bin"] == b and x["arm"] == a and x["kernel"] == k]
                wm = med([x["wall"] for x in xs])
                cm = med([x["cpu"] for x in xs])
                sm = med([x["sys"] for x in xs])
                scm = med([x["sched_cpu"] for x in xs])
                sr = med([x["scan_run"] for x in xs])
                wr = med([x["work_run"] for x in xs])
                rss = med([x["rss"] for x in xs]) / 1024.0
                flt = int(med([x["minflt"] for x in xs]))
                pp = med([x["probe_pct"] for x in xs])
                ps = int(med([x["primary_scan"] for x in xs]))
                hf = int(med([x["hits_fin"] for x in xs]))
                hc = int(med([x["hits_cert"] for x in xs]))
                he = int(med([x["hits_ent"] for x in xs]))
                ws = int(med([x["wasted"] for x in xs]))
                sl = int(med([x["work_sleeps"] for x in xs]))
                lines.append(
                    f"| `{b}` | `{a}` | `{k}` | {wm:.1f} | {cm:.0f} | {sm:.0f} | {scm:.1f} | {sr:.1f} | {wr:.1f} | {rss:.1f} | {flt} | {pp:.2f}% | {ps} / {hf}+{hc}+{he} / {ws} | {sl} |"
                )
            lines.append("")

        # Paired ratio table on B1 at W=4 and W=8
        lines.append("### Paired Ratios on `wikidata x4` (overlay binary, per-round median ratios)\n")
        lines.append("| W | Comparison | CPU Ratio (med [min,max]) | Wall Ratio (med [min,max]) | RSS Ratio (med) | Wins (CPU) |")
        lines.append("|---:|---|---:|---:|---:|---:|")
        pairs = [
            ("SP/C vs P/C", ("overlay", "SP", "C"), ("overlay", "P", "C")),
            ("SP/FT vs P/FT", ("overlay", "SP", "FT"), ("overlay", "P", "FT")),
            ("SP/FT vs BZ/C", ("overlay", "SP", "FT"), ("overlay", "BZ", "C")),
            ("HSW/C vs BZ_slice/C", ("overlay", "HSW", "C"), ("overlay", "BZ_slice", "C")),
            ("HSW/FT vs BZ_slice/FT", ("overlay", "HSW", "FT"), ("overlay", "BZ_slice", "FT")),
            ("HSW/FT vs BZ/C", ("overlay", "HSW", "FT"), ("overlay", "BZ", "C")),
            ("HSE/C vs BZ_slice/C", ("overlay", "HSE", "C"), ("overlay", "BZ_slice", "C")),
            ("HSE/FT vs BZ_slice/FT", ("overlay", "HSE", "FT"), ("overlay", "BZ_slice", "FT")),
            ("FT/C within BZ", ("overlay", "BZ", "FT"), ("overlay", "BZ", "C")),
            ("FT/C within BZ_slice", ("overlay", "BZ_slice", "FT"), ("overlay", "BZ_slice", "C")),
            ("FT/C within HSW", ("overlay", "HSW", "FT"), ("overlay", "HSW", "C")),
            ("FT/C within SP", ("overlay", "SP", "FT"), ("overlay", "SP", "C")),
            ("SP/C vs BZ/C (stock)", ("stock", "SP", "C"), ("stock", "BZ", "C")),
            ("HSW/C vs BZ/C (stock)", ("stock", "HSW", "C"), ("stock", "BZ", "C")),
            ("SP/C vs P/C (stock)", ("stock", "SP", "C"), ("stock", "P", "C")),
        ]
        for w in (1, 2, 4, 8):
            sub = [x for x in obs if x["grid"] == "B1_primary" and x["w"] == w]
            by_arm_rnd = {(x["bin"], x["arm"], x["kernel"], x["round"]): x for x in sub}
            rounds = sorted({x["round"] for x in sub})
            for label, num_k, den_k in pairs:
                cr, wr, rr = [], [], []
                for r in rounds:
                    a = by_arm_rnd.get((*num_k, r))
                    b = by_arm_rnd.get((*den_k, r))
                    if a and b and b["cpu"] > 0 and b["wall"] > 0 and b["rss"] > 0:
                        cr.append(a["cpu"] / b["cpu"])
                        wr.append(a["wall"] / b["wall"])
                        rr.append(a["rss"] / b["rss"])
                if not cr:
                    continue
                wins = sum(1 for v in cr if v < 1.0)
                lines.append(
                    f"| {w} | {label} | **{med(cr):.4f}** [{min(cr):.4f},{max(cr):.4f}] | "
                    f"{med(wr):.4f} [{min(wr):.4f},{max(wr):.4f}] | {med(rr):.4f} | {wins}/{len(cr)} |"
                )
        lines.append("")

        # Guard summary
        lines.append("## Grid B2: Guard Corpora (Medians, `overlay`)\n")
        lines.append("| Corpus | W | Arm | Kern | Wall (ms) | CPU (ms) | Scan run (ms) | RSS (MiB) | Probe % | Hits / Wasted | Fallback |")
        lines.append("|---|---:|---|---|---:|---:|---:|---:|---:|---|---:|")
        sub2 = [x for x in obs if x["grid"] == "B2_guard"]
        gkeys = sorted({(x["corpus"], x["w"], x["arm"], x["kernel"]) for x in sub2})
        for c, w, a, k in gkeys:
            xs = [x for x in sub2 if x["corpus"] == c and x["w"] == w and x["arm"] == a and x["kernel"] == k]
            hits = int(med([x["hits_fin"] + x["hits_cert"] + x["hits_ent"] for x in xs]))
            wst = int(med([x["wasted"] for x in xs]))
            fb = sum(x["fallback"] for x in xs)
            lines.append(
                f"| `{c}` | {w} | `{a}` | `{k}` | {med([x['wall'] for x in xs]):.1f} | "
                f"{med([x['cpu'] for x in xs]):.0f} | {med([x['scan_run'] for x in xs]):.1f} | "
                f"{med([x['rss'] for x in xs]) / 1024.0:.1f} | {med([x['probe_pct'] for x in xs]):.2f}% | "
                f"{hits} / {wst} | {fb} |"
            )

    summary = "\n".join(lines) + "\n"
    (RES / "SUMMARY.md").write_text(summary, encoding="utf-8")
    print(summary)


def main() -> None:
    cmd = sys.argv[1] if len(sys.argv) > 1 else ""
    if cmd == "prep":
        cmd_prep()
    elif cmd == "exact":
        cmd_exact()
    elif cmd == "grid-a":
        rounds = int(sys.argv[2]) if len(sys.argv) > 2 else 9
        cmd_grid_a(rounds)
    elif cmd == "grid-b":
        rp = int(sys.argv[2]) if len(sys.argv) > 2 else 3
        rg = int(sys.argv[3]) if len(sys.argv) > 3 else 3
        cmd_grid_b(rp, rg)
    elif cmd == "analyze":
        cmd_analyze()
    else:
        print("usage: run_bench.py <prep|exact|grid-a|grid-b|analyze>", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
