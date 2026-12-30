#!/usr/bin/env python3
"""Paired rotate-and-reverse fresh-process VM screen (D and J layouts) with byte-hash parity.

NOTE: Cloud VM timings are strictly screening evidence (never physical i9 evidence).
Every run spawns a fresh process, checks exact FNV-1a hash and fell_back == false,
and computes paired ratios (arm / base) per round with 95% percentile bootstrap CI.
"""
from __future__ import annotations

import argparse
import json
import math
import random
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def run_once(binary: Path, corpus: Path, workers: int) -> dict:
    p = subprocess.run(
        [str(binary), str(corpus), str(workers)],
        capture_output=True,
        text=True,
        check=True,
    )
    return json.loads(p.stdout.strip())


def boot_ci_ratio(ratios: list[float], n_boot: int = 2000, seed: int = 42) -> tuple[float, float, float]:
    rng = random.Random(seed)
    n = len(ratios)
    geomean = math.exp(sum(math.log(r) for r in ratios) / n)
    if n < 2:
        return geomean, geomean, geomean
    boots = []
    for _ in range(n_boot):
        s = [ratios[rng.randrange(n)] for _ in range(n)]
        boots.append(math.exp(sum(math.log(r) for r in s) / n))
    boots.sort()
    return geomean, boots[int(0.025 * n_boot)], boots[int(0.975 * n_boot)]


def screen_corpus(
    bin_root: Path,
    arms: list[str],
    layouts: list[str],
    corpus: Path,
    workers: int,
    rounds: int,
    warmups: int = 1,
) -> dict:
    assert arms[0] == "base", "first arm must be 'base'"
    results: dict[str, dict] = {}
    ref_hash: str | None = None
    ref_bytes: int | None = None

    for layout in layouts:
        bins = {arm: bin_root / arm / layout for arm in arms}
        for arm, b in bins.items():
            if not b.exists():
                raise FileNotFoundError(f"Missing binary: {b}")

        # Warmups (discarded)
        for _ in range(warmups):
            for arm in arms:
                r = run_once(bins[arm], corpus, workers)
                if ref_hash is None:
                    ref_hash = r["hash"]
                    ref_bytes = r["out_bytes"]
                else:
                    assert r["hash"] == ref_hash, f"HASH MISMATCH {arm}/{layout}: {r}"
                    assert r["out_bytes"] == ref_bytes

        per_arm: dict[str, list[dict]] = {arm: [] for arm in arms}
        for rnd in range(rounds):
            # Rotate start offset and alternate forward/reverse order to cancel drift
            shift = rnd % len(arms)
            order = arms[shift:] + arms[:shift]
            if rnd % 2 == 1:
                order = list(reversed(order))
            round_data = {}
            for arm in order:
                r = run_once(bins[arm], corpus, workers)
                assert r["hash"] == ref_hash, f"HASH MISMATCH {arm}/{layout} round {rnd}: {r}"
                assert r["out_bytes"] == ref_bytes
                assert not r["fell_back"], f"UNEXPECTED FALLBACK {arm}/{layout} on {corpus.name}"
                round_data[arm] = r
            for arm in arms:
                per_arm[arm].append(round_data[arm])

        base_rows = per_arm["base"]
        layout_summary = {}
        for arm in arms:
            rows = per_arm[arm]
            api_med = statistics.median(r["api_ms"] for r in rows)
            usr_med = statistics.median(r["user_ms"] for r in rows)
            sys_med = statistics.median(r["sys_ms"] for r in rows)
            flt_med = int(statistics.median(r["minflt"] for r in rows))
            rss_med = int(statistics.median(r["rss_kb"] for r in rows))
            if arm == "base":
                ratio_gm = ratio_lo = ratio_hi = 1.0
                usr_ratio = 1.0
            else:
                ratios = [r["api_ms"] / b["api_ms"] for r, b in zip(rows, base_rows)]
                ratio_gm, ratio_lo, ratio_hi = boot_ci_ratio(ratios)
                u_ratios = [
                    r["user_ms"] / b["user_ms"]
                    for r, b in zip(rows, base_rows)
                    if r["user_ms"] > 0.0 and b["user_ms"] > 0.0
                ]
                usr_ratio = (
                    math.exp(sum(math.log(x) for x in u_ratios) / len(u_ratios))
                    if u_ratios
                    else 1.0
                )
            layout_summary[arm] = {
                "api_med_ms": round(api_med, 2),
                "user_med_ms": round(usr_med, 2),
                "sys_med_ms": round(sys_med, 2),
                "minflt_med": flt_med,
                "rss_kb_med": rss_med,
                "api_ratio_gm": round(ratio_gm, 4),
                "api_ratio_ci95": [round(ratio_lo, 4), round(ratio_hi, 4)],
                "user_ratio_gm": round(usr_ratio, 4),
            }
        results[layout] = layout_summary

    return {
        "corpus": str(corpus),
        "workers": workers,
        "rounds": rounds,
        "out_bytes": ref_bytes,
        "hash": ref_hash,
        "layouts": results,
    }


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--bin-root", default="/tmp/v0541-bins")
    ap.add_argument("--arms", default="base,c1,c2,c3a,c3b")
    ap.add_argument("--layouts", default="D,J")
    ap.add_argument("--corpora", default="corpora/wikidata-h06.bz2,corpora/wikidata-x4.bz2")
    ap.add_argument("--workers", type=int, default=4)
    ap.add_argument("--rounds", type=int, default=10)
    ap.add_argument("--out", default="")
    args = ap.parse_args()

    bin_root = Path(args.bin_root)
    arms = [a.strip() for a in args.arms.split(",") if a.strip()]
    layouts = [l.strip() for l in args.layouts.split(",") if l.strip()]
    corpora = [ROOT / c.strip() for c in args.corpora.split(",") if c.strip()]

    all_res = {}
    for corpus in corpora:
        res = screen_corpus(bin_root, arms, layouts, corpus, args.workers, args.rounds)
        all_res[corpus.name] = res
        print(f"\n=== {corpus.name} ({args.workers}W, {args.rounds} paired rounds, hash={res['hash']}) ===")
        for layout in layouts:
            print(f"  Layout {layout}:")
            for arm, s in res["layouts"][layout].items():
                lo, hi = s["api_ratio_ci95"]
                print(
                    f"    {arm:6s}  api={s['api_med_ms']:7.2f} ms  ratio={s['api_ratio_gm']:.4f} "
                    f"[{lo:.4f}, {hi:.4f}]  user={s['user_med_ms']:7.2f} ms ({s['user_ratio_gm']:.4f})  "
                    f"sys={s['sys_med_ms']:6.2f}  flt={s['minflt_med']:7d}  rss={s['rss_kb_med']:7d}K"
                )
        sys.stdout.flush()

    if args.out:
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(json.dumps(all_res, indent=2) + "\n")
        print(f"\nSaved -> {out_path}")


if __name__ == "__main__":
    main()
