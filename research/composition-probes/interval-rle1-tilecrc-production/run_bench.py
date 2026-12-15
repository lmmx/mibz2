#!/usr/bin/env python3
"""Paired fresh-process benchmark & exactness runner for `interval-rle1-tilecrc-production`.

Uses `os.wait4` for exact child user+sys CPU time, monotonic wall time, peak RSS (KiB),
and minor page faults (`ru_minflt`). Runs interleaved round-reversed arms so thermal/load
drift cancels across pairs. Computes paired geometric-mean ratios with 95% t-intervals.
"""
from __future__ import annotations

import hashlib
import math
import os
import resource
import subprocess
import sys
import time
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
REPO_ROOT = PROBE_DIR.parents[2]
BIN_DIR = REPO_ROOT / "target" / "interval-rle1-tilecrc-production" / "bin"
RESULTS_DIR = PROBE_DIR / "results"

T_CRIT_95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 15: 2.131, 19: 2.093,
}


def t_crit(df: int) -> float:
    if df <= 0:
        return float("nan")
    if df in T_CRIT_95:
        return T_CRIT_95[df]
    keys = sorted(T_CRIT_95)
    for k in keys:
        if k >= df:
            return T_CRIT_95[k]
    return 1.96


def run_once(exe: Path, mode: str, corpus: Path, threads: int, reps: int) -> dict:
    cmd = [str(exe), mode, str(corpus), str(threads), str(reps)]
    t0 = time.monotonic()
    p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(p.pid, 0)
    wall_ms = (time.monotonic() - t0) * 1e3
    stdout = p.stdout.read() if p.stdout else ""
    stderr = p.stderr.read() if p.stderr else ""
    if p.stdout:
        p.stdout.close()
    if p.stderr:
        p.stderr.close()
    if status != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\nstderr:\n{stderr}\nstdout:\n{stdout}")
    kv = {}
    for tok in stdout.strip().splitlines()[-1].split("\t")[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            kv[k] = v
    user_ms = ru.ru_utime * 1e3
    sys_ms = ru.ru_stime * 1e3
    cpu_ms = user_ms + sys_ms
    return {
        "cpu_ms": cpu_ms,
        "user_ms": user_ms,
        "sys_ms": sys_ms,
        "wall_ms": float(kv["wall_ms"]),
        "proc_wall_ms": wall_ms,
        "rss_kib": ru.ru_maxrss,
        "minflt": ru.ru_minflt,
        "bytes": int(kv["bytes"]),
        "fold": int(kv["fold"]),
    }


def paired_gm_ci(cand: list[float], base: list[float]) -> tuple[float, float, float, int]:
    assert len(cand) == len(base) and len(cand) >= 2
    logs = [math.log(c / b) for c, b in zip(cand, base)]
    n = len(logs)
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    tc = t_crit(n - 1)
    wins = sum(1 for c, b in zip(cand, base) if c < b)
    return math.exp(mean), math.exp(mean - tc * se), math.exp(mean + tc * se), wins


def median(xs: list[float]) -> float:
    s = sorted(xs)
    m = len(s)
    return s[m // 2] if m % 2 == 1 else 0.5 * (s[m // 2 - 1] + s[m // 2])


def run_verify(arms: list[str]) -> None:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    corpora = [
        ("wikidata", REPO_ROOT / "corpora" / "wikidata.bz2"),
        ("text", REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"),
        ("runs", REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2"),
        ("pattern", REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2"),
        ("records", REPO_ROOT / "research/pooled-division/corpora/records.bz2"),
        ("random", REPO_ROOT / "research/pooled-division/corpora/random.bz2"),
    ]
    rows = ["corpus\troute\tarm\tbytes\tfold\tstatus"]
    for cname, cpath in corpora:
        for mode, threads in [("seq", 1), ("pool_lent", 2), ("pool_lent", 4), ("whole", 2), ("whole", 4)]:
            ref = None
            for arm in arms:
                r = run_once(BIN_DIR / arm, mode, cpath, threads, 1)
                if ref is None:
                    ref = (r["bytes"], r["fold"])
                else:
                    assert (r["bytes"], r["fold"]) == ref, (
                        f"MISMATCH {cname} {mode} {threads}T {arm}: got {(r['bytes'], r['fold'])} != {ref}"
                    )
                rows.append(f"{cname}\t{mode}_{threads}w\t{arm}\t{r['bytes']}\t{r['fold']}\tOK")
            print(f"[verify OK] {cname:10s} {mode:10s} {threads}W bytes={ref[0]} fold={ref[1]}", flush=True)

    # Malformed fixture parity
    mal_dir = REPO_ROOT / "research/composition-probes/fused-adaptive-open-stack/data/malformed"
    for fpath in sorted(mal_dir.glob("*.bz2")):
        ref_line = None
        for arm in arms:
            out = subprocess.check_output(
                [str(BIN_DIR / arm), "verify_err", str(fpath)], text=True
            ).strip()
            if ref_line is None:
                ref_line = out
            else:
                assert out == ref_line, f"MALFORMED MISMATCH {fpath.name} {arm}: {out} != {ref_line}"
        rows.append(f"malformed:{fpath.name}\tall\tall\t0\t0\t{ref_line}")
        print(f"[malformed OK] {fpath.name:28s} {ref_line}", flush=True)

    (RESULTS_DIR / "verify.tsv").write_text("\n".join(rows) + "\n", encoding="utf-8")


def run_paired(
    tag: str,
    corpus: Path,
    mode: str,
    threads: int,
    reps: int,
    rounds: int,
    arms: list[str],
    base_arm: str,
) -> dict:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    # 1 warmup on base_arm to warm OS page cache
    warm = run_once(BIN_DIR / base_arm, mode, corpus, threads, reps)
    ref_bytes, ref_fold = warm["bytes"], warm["fold"]

    data: dict[str, list[dict]] = {a: [] for a in arms}
    raw_lines = ["round\torder\tarm\tcpu_ms\tuser_ms\tsys_ms\twall_ms\trss_kib\tminflt\tbytes\tfold"]

    for rnd in range(rounds):
        order = list(arms) if rnd % 2 == 0 else list(reversed(arms))
        for pos, arm in enumerate(order):
            r = run_once(BIN_DIR / arm, mode, corpus, threads, reps)
            assert (r["bytes"], r["fold"]) == (ref_bytes, ref_fold), (
                f"MISMATCH in {tag} rnd={rnd} {arm}: {(r['bytes'], r['fold'])} != {(ref_bytes, ref_fold)}"
            )
            data[arm].append(r)
            raw_lines.append(
                f"{rnd}\t{pos}\t{arm}\t{r['cpu_ms']:.3f}\t{r['user_ms']:.3f}\t{r['sys_ms']:.3f}\t"
                f"{r['wall_ms']:.3f}\t{r['rss_kib']}\t{r['minflt']}\t{r['bytes']}\t{r['fold']}"
            )
        summary_rnd = " | ".join(
            f"{a}: cpu={data[a][-1]['cpu_ms']:.1f}(u={data[a][-1]['user_ms']:.1f},s={data[a][-1]['sys_ms']:.1f}) wall={data[a][-1]['wall_ms']:.1f}"
            for a in arms
        )
        print(f"  [{tag} r{rnd + 1}/{rounds}] {summary_rnd}", flush=True)

    (RESULTS_DIR / f"{tag}.tsv").write_text("\n".join(raw_lines) + "\n", encoding="utf-8")

    base_cpu = [r["cpu_ms"] for r in data[base_arm]]
    base_usr = [r["user_ms"] for r in data[base_arm]]
    base_wall = [r["wall_ms"] for r in data[base_arm]]
    base_rss = [r["rss_kib"] for r in data[base_arm]]

    print(f"\n=== SUMMARY {tag} ({mode} {threads}W reps={reps} rounds={rounds} bytes={ref_bytes}) ===", flush=True)
    out_summary = {}
    for arm in arms:
        ac = [r["cpu_ms"] for r in data[arm]]
        au = [r["user_ms"] for r in data[arm]]
        asys = [r["sys_ms"] for r in data[arm]]
        aw = [r["wall_ms"] for r in data[arm]]
        ar = [r["rss_kib"] for r in data[arm]]
        af = [r["minflt"] for r in data[arm]]
        if arm == base_arm:
            print(
                f"  {arm:10s}: med_cpu={median(ac):8.1f} (u={median(au):7.1f} s={median(asys):6.1f})  "
                f"med_wall={median(aw):8.1f} ms  med_rss={median(ar)/1024:6.1f} MiB  med_flt={median(af):7.0f}",
                flush=True,
            )
            out_summary[arm] = {"med_cpu": median(ac), "med_user": median(au), "med_wall": median(aw), "med_rss_mib": median(ar) / 1024}
        else:
            cg, cl, ch, cw = paired_gm_ci(ac, base_cpu)
            ug, ul, uh, uw = paired_gm_ci(au, base_usr)
            wg, wl, wh, ww = paired_gm_ci(aw, base_wall)
            rg, _, _, _ = paired_gm_ci(ar, base_rss)
            print(
                f"  {arm:10s}: med_cpu={median(ac):8.1f} cpu/{base_arm}={cg:.4f} [{cl:.4f}, {ch:.4f}] ({cw}/{rounds})  "
                f"usr/{base_arm}={ug:.4f} [{ul:.4f}, {uh:.4f}] ({uw}/{rounds})  "
                f"wall/{base_arm}={wg:.4f} ({ww}/{rounds})  rss/{base_arm}={rg:.4f}",
                flush=True,
            )
            out_summary[arm] = {
                "med_cpu": median(ac),
                "med_user": median(au),
                "med_wall": median(aw),
                "cpu_gm": cg, "cpu_lo": cl, "cpu_hi": ch, "cpu_wins": cw,
                "user_gm": ug, "user_lo": ul, "user_hi": uh, "user_wins": uw,
                "wall_gm": wg, "wall_lo": wl, "wall_hi": wh, "wall_wins": ww,
                "rss_gm": rg, "med_rss_mib": median(ar) / 1024,
            }
    return out_summary


def ensure_text_x8() -> Path:
    dst = REPO_ROOT / "corpora" / "text_x8.bz2"
    if not dst.exists():
        src = REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"
        raw = src.read_bytes()
        dst.write_bytes(raw * 8)
    return dst


def main() -> None:
    cmd = sys.argv[1]
    wiki_x4 = REPO_ROOT / "corpora" / "wikidata_x4.bz2"
    if cmd == "verify":
        arms = sys.argv[2:] or ["S", "W", "E", "EW"]
        run_verify(arms)
    elif cmd == "stage1":
        arms = ["S", "EW", "EW_T16", "EW_SKIP0"]
        run_paired("stage1_pool_lent_2w", wiki_x4, "pool_lent", 2, 1, 5, arms, "S")
        run_paired("stage1_seq_1w", wiki_x4, "seq", 1, 1, 5, arms, "S")
    elif cmd == "stage2":
        arms = sys.argv[2:] or ["S", "W", "E", "EW"]
        run_paired("stage2_pool_lent_2w", wiki_x4, "pool_lent", 2, 1, 8, arms, "S")
        run_paired("stage2_pool_lent_4w", wiki_x4, "pool_lent", 4, 1, 8, arms, "S")
        run_paired("stage2_whole_2w", wiki_x4, "whole", 2, 1, 8, arms, "S")
        run_paired("stage2_whole_4w", wiki_x4, "whole", 4, 1, 8, arms, "S")
        run_paired("stage2_seq_1w", wiki_x4, "seq", 1, 1, 8, arms, "S")
    elif cmd == "jcc":
        run_paired("stage2_jcc_pool_lent_2w", wiki_x4, "pool_lent", 2, 1, 6, ["S_JCC", "EW_JCC"], "S_JCC")
        run_paired("stage2_jcc_whole_2w", wiki_x4, "whole", 2, 1, 6, ["S_JCC", "EW_JCC"], "S_JCC")
    elif cmd == "guards":
        arms = sys.argv[2:] or ["S", "W", "EW"]
        text_x8 = ensure_text_x8()
        guards = [
            ("text", REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2", 4),
            ("text_x8", text_x8, 1),
            ("runs", REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2", 32),
            ("pattern", REPO_ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2", 16),
            ("records", REPO_ROOT / "research/pooled-division/corpora/records.bz2", 4),
            ("random", REPO_ROOT / "research/pooled-division/corpora/random.bz2", 4),
        ]
        for gname, gpath, reps in guards:
            run_paired(f"guard_{gname}_pool2w", gpath, "pool_lent", 2, reps, 5, arms, "S")
            run_paired(f"guard_{gname}_whole2w", gpath, "whole", 2, reps, 5, arms, "S")
    else:
        sys.exit(f"unknown command: {cmd}")


if __name__ == "__main__":
    main()
