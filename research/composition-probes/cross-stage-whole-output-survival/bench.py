#!/usr/bin/env python3
"""Paired external-child verification and multi-route survival benchmark harness for
`decoder-composition--cross-stage-whole-output-survival`.

All timed runs execute fresh child processes measured with `os.wait4` (process CPU,
peak RSS `ru_maxrss`, minor page faults `ru_minflt`), plus in-child API elapsed ns
and full consumed wall ns (charging resident input -> allocation -> decode -> CRC ->
full byte consumption -> drop).
"""
import argparse
import json
import math
import os
import statistics
import subprocess
import sys
import time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT_ROOT = ROOT / "target" / "cross-stage-probe"
CORPORA = ROOT / "target" / "corpora"
MALFORMED = ROOT / "research" / "composition-probes" / "fused-adaptive-open-stack" / "data" / "malformed"
RESULTS = HERE / "results"

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179, 13: 2.160, 14: 2.145,
    15: 2.131, 16: 2.120, 17: 2.110, 18: 2.101, 19: 2.093, 20: 2.086,
}


def bin_for(arm: str, jcc32: bool, with_direct: bool) -> Path:
    suffix = ""
    if jcc32:
        suffix += "-jcc32"
    if with_direct:
        suffix += "-direct"
    p = OUT_ROOT / "bins" / f"driver-{arm}{suffix}"
    if not p.exists():
        raise FileNotFoundError(f"missing binary: {p} (run stage.py first)")
    return p


def run_one(bin_path: Path, corpus: Path, route: str, threads: int, workers: int) -> dict:
    t0 = time.monotonic_ns()
    p = subprocess.Popen(
        [str(bin_path), "one", str(corpus), route, str(threads), str(workers)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
    )
    _, status, ru = os.wait4(p.pid, 0)
    proc_wall_ns = time.monotonic_ns() - t0
    out = p.stdout.read().decode()
    err = p.stderr.read().decode()
    p.stdout.close()
    p.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"child failed ({bin_path} {route}): status={status}\n{err}")
    lines = [ln for ln in out.splitlines() if ln.startswith("ONE\t")]
    if not lines:
        raise RuntimeError(f"missing ONE line from {bin_path}: {out!r} / {err!r}")
    parts = lines[-1].split("\t")
    return {
        "bytes": int(parts[1]),
        "hash": parts[2],
        "api_ns": int(parts[3]),
        "wall_ns": int(parts[4]),
        "actual_w": int(parts[5]),
        "proc_wall_ns": proc_wall_ns,
        "cpu_ns": int(round((ru.ru_utime + ru.ru_stime) * 1e9)),
        "maxrss_kib": int(ru.ru_maxrss),
        "minflt": int(ru.ru_minflt),
    }


def gmean_ci(ratios: list[float]) -> tuple[float, float, float]:
    n = len(ratios)
    logs = [math.log(r) for r in ratios]
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    sd = math.sqrt(sum((x - mu) ** 2 for x in logs) / (n - 1))
    se = sd / math.sqrt(n)
    t = T95.get(n - 1, 2.0)
    return math.exp(mu), math.exp(mu - t * se), math.exp(mu + t * se)


def verify_arms(arms: list[str], jcc32: bool, with_direct: bool) -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    ref_out = None
    ref_arm = arms[0]
    for arm in arms:
        bp = bin_for(arm, jcc32, with_direct)
        res = subprocess.run(
            [str(bp), "verify", str(CORPORA), str(MALFORMED)],
            capture_output=True,
            text=True,
            check=True,
        )
        print(f"[verify] arm={arm} jcc32={jcc32} direct={with_direct}: OK ({len(res.stdout.splitlines())} checks)")
        if ref_out is None:
            ref_out = res.stdout
            (RESULTS / f"verify_{'jcc32' if jcc32 else 'base'}.txt").write_text(ref_out)
        else:
            if res.stdout != ref_out:
                raise AssertionError(
                    f"VERIFY MISMATCH {arm} vs {ref_arm}!\n--- {ref_arm} ---\n{ref_out}\n--- {arm} ---\n{res.stdout}"
                )

    # Audit objdump for vzeroupper in modified Huffman / Open hot symbols
    if "sce" in arms:
        bp = bin_for("sce", jcc32, with_direct)
        dis = subprocess.check_output(["objdump", "-dC", str(bp)], text=True)
        cur_fn = ""
        hits = []
        watched = ("huff_d11g", "ws_b3movups", "ordered_reduce_regword", "try_walk_movups")
        for ln in dis.splitlines():
            if ln.endswith(">:"):
                cur_fn = ln
            elif "vzeroupper" in ln and any(w in cur_fn for w in watched):
                hits.append((cur_fn, ln.strip()))
        print(f"[objdump] vzeroupper in modified SCE hot functions (jcc32={jcc32}): {len(hits)}")
        if hits:
            for fn, ins in hits[:10]:
                print("  HIT:", fn, ins)
            raise AssertionError("unexpected vzeroupper in modified hot loop")


def run_cell(
    label: str,
    arms: list[str],
    corpus: Path,
    route: str,
    threads: int,
    workers: int,
    rounds: int,
    jcc32: bool,
    with_direct: bool,
    raw_rows: list[dict],
) -> dict:
    bins = {a: bin_for(a, jcc32, with_direct) for a in arms}
    per_arm = defaultdict(list)

    # Warm filesystem page cache once
    _ = run_one(bins[arms[0]], corpus, route, threads, workers)

    ref_bytes = None
    ref_hash = None
    for r in range(rounds):
        order = arms if (r % 2 == 0) else list(reversed(arms))
        for arm in order:
            m = run_one(bins[arm], corpus, route, threads, workers)
            if ref_bytes is None:
                ref_bytes = m["bytes"]
                ref_hash = m["hash"]
            else:
                assert m["bytes"] == ref_bytes, f"bytes mismatch {arm} r={r}"
                # Note: pool/bz chunk boundaries can vary across threads, so compare hash on seq/whole/direct
                if route in ("seq", "whole", "direct"):
                    assert m["hash"] == ref_hash, f"hash mismatch {arm} r={r}"
            per_arm[arm].append(m)
            raw_rows.append(
                {
                    "label": label,
                    "build": "jcc32" if jcc32 else "base",
                    "corpus": corpus.name,
                    "route": route,
                    "threads": threads,
                    "workers": workers,
                    "round": r,
                    "arm": arm,
                    **m,
                }
            )

    base_arm = arms[0]
    summary = {"label": label, "corpus": corpus.name, "route": route, "threads": threads, "workers": workers, "rounds": rounds, "arms": {}}
    print(f"\n=== {label} ({corpus.name} | {route} T={threads} W={workers} | {'JCC-32B' if jcc32 else 'BASE'} | N={rounds}) ===")
    for arm in arms:
        rows = per_arm[arm]
        med_cpu = statistics.median(x["cpu_ns"] for x in rows) / 1e6
        med_api = statistics.median(x["api_ns"] for x in rows) / 1e6
        med_wall = statistics.median(x["wall_ns"] for x in rows) / 1e6
        med_rss = statistics.median(x["maxrss_kib"] for x in rows) / 1024.0
        med_flt = statistics.median(x["minflt"] for x in rows)
        if arm == base_arm:
            summary["arms"][arm] = {
                "med_cpu_ms": med_cpu,
                "med_api_ms": med_api,
                "med_wall_ms": med_wall,
                "med_rss_mib": med_rss,
                "med_minflt": med_flt,
            }
            print(
                f"  {arm:6s} | CPU {med_cpu:7.1f} ms | API {med_api:7.1f} ms | Wall {med_wall:7.1f} ms | RSS {med_rss:6.1f} MiB | flt {med_flt:7.0f}"
            )
        else:
            brows = per_arm[base_arm]
            r_cpu = [c["cpu_ns"] / b["cpu_ns"] for c, b in zip(rows, brows)]
            r_api = [c["api_ns"] / b["api_ns"] for c, b in zip(rows, brows)]
            r_wall = [c["wall_ns"] / b["wall_ns"] for c, b in zip(rows, brows)]
            r_rss = [c["maxrss_kib"] / b["maxrss_kib"] for c, b in zip(rows, brows)]
            gc, clo, chi = gmean_ci(r_cpu)
            ga, alo, ahi = gmean_ci(r_api)
            gw, wlo, whi = gmean_ci(r_wall)
            gr, _, _ = gmean_ci(r_rss)
            wins_cpu = sum(1 for x in r_cpu if x < 1.0)
            wins_api = sum(1 for x in r_api if x < 1.0)
            summary["arms"][arm] = {
                "med_cpu_ms": med_cpu,
                "med_api_ms": med_api,
                "med_wall_ms": med_wall,
                "med_rss_mib": med_rss,
                "med_minflt": med_flt,
                "cpu_ratio": [gc, clo, chi],
                "api_ratio": [ga, alo, ahi],
                "wall_ratio": [gw, wlo, whi],
                "rss_ratio": gr,
                "wins_cpu": wins_cpu,
                "wins_api": wins_api,
            }
            print(
                f"  {arm:6s} | CPU {med_cpu:7.1f} ms ({gc:.4f} [{clo:.4f},{chi:.4f}] {wins_cpu}/{rounds})"
                f" | API {med_api:7.1f} ms ({ga:.4f} [{alo:.4f},{ahi:.4f}] {wins_api}/{rounds})"
                f" | Wall {gw:.4f} | RSS {med_rss:6.1f} MiB ({gr:.4f}x) | flt {med_flt:7.0f}"
            )
    return summary


def save_results(tag: str, summaries: list[dict], raw_rows: list[dict]) -> None:
    RESULTS.mkdir(parents=True, exist_ok=True)
    (RESULTS / f"{tag}_summary.json").write_text(json.dumps(summaries, indent=2) + "\n")
    with (RESULTS / f"{tag}_raw.tsv").open("w") as f:
        if raw_rows:
            cols = list(raw_rows[0].keys())
            f.write("\t".join(cols) + "\n")
            for row in raw_rows:
                f.write("\t".join(str(row[c]) for c in cols) + "\n")
    print(f"[saved] {RESULTS / (tag + '_summary.json')} and _raw.tsv ({len(raw_rows)} rows)")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("mode", choices=["verify", "cell", "inter2x2", "stage3"])
    ap.add_argument("--jcc32", action="store_true")
    ap.add_argument("--with-direct", action="store_true")
    ap.add_argument("--rounds", type=int, default=6)
    ap.add_argument("--arms", nargs="+", default=None)
    ap.add_argument("--corpus", default="wikidata_x4.bz2")
    ap.add_argument("--route", default="pool")
    ap.add_argument("--threads", type=int, default=3)
    ap.add_argument("--workers", type=int, default=2)
    ap.add_argument("--tag", default=None)
    args = ap.parse_args()

    if args.mode == "verify":
        arms = args.arms or ["stock", "s", "c", "e", "ce", "sce"]
        verify_arms(arms, jcc32=args.jcc32, with_direct=args.with_direct)
        return

    raw_rows: list[dict] = []
    summaries: list[dict] = []
    btag = "jcc32" if args.jcc32 else "base"

    if args.mode == "cell":
        arms = args.arms or ["stock", "s", "c", "e", "ce", "sce"]
        cp = CORPORA / args.corpus
        tag = args.tag or f"{cp.stem}_{args.route}_t{args.threads}_w{args.workers}_{btag}"
        summaries.append(
            run_cell(tag, arms, cp, args.route, args.threads, args.workers, args.rounds, args.jcc32, args.with_direct, raw_rows)
        )
        save_results(tag, summaries, raw_rows)

    elif args.mode == "inter2x2":
        cands = args.arms or ["ce", "sce"]
        cp = CORPORA / args.corpus
        t = args.threads
        rounds = args.rounds
        tag = args.tag or f"inter2x2_{cp.stem}_t{t}_{btag}"
        for cand in cands:
            bins = {"stock": bin_for("stock", args.jcc32, True), cand: bin_for(cand, args.jcc32, True)}
            # Warm cache once
            _ = run_one(bins["stock"], cp, "whole", t, t)
            inter_api, inter_wall, inter_cpu = [], [], []
            d_over_w_stock, d_over_w_cand = [], []
            c_over_s_whole, c_over_s_direct = [], []
            c_over_s_whole_cpu, c_over_s_direct_cpu = [], []
            joint_api, joint_wall, joint_cpu = [], [], []
            rss_sw, rss_cw, rss_sd, rss_cd = [], [], [], []
            flt_sw, flt_cw, flt_sd, flt_cd = [], [], [], []
            for r in range(rounds):
                quad = [("stock", "whole"), (cand, "whole"), ("stock", "direct"), (cand, "direct")]
                if r % 2 == 1:
                    quad = list(reversed(quad))
                res_r = {}
                for a, rt in quad:
                    m = run_one(bins[a], cp, rt, t, t)
                    res_r[(a, rt)] = m
                    raw_rows.append({
                        "label": f"{tag}_{cand}",
                        "build": btag,
                        "corpus": cp.name,
                        "route": rt,
                        "threads": t,
                        "workers": t,
                        "round": r,
                        "arm": a,
                        **m,
                    })
                sw, cw = res_r[("stock", "whole")], res_r[(cand, "whole")]
                sd, cd = res_r[("stock", "direct")], res_r[(cand, "direct")]
                inter_api.append((cd["api_ns"] / sd["api_ns"]) / (cw["api_ns"] / sw["api_ns"]))
                inter_wall.append((cd["wall_ns"] / sd["wall_ns"]) / (cw["wall_ns"] / sw["wall_ns"]))
                inter_cpu.append((cd["cpu_ns"] / sd["cpu_ns"]) / (cw["cpu_ns"] / sw["cpu_ns"]))
                d_over_w_stock.append(sd["api_ns"] / sw["api_ns"])
                d_over_w_cand.append(cd["api_ns"] / cw["api_ns"])
                c_over_s_whole.append(cw["api_ns"] / sw["api_ns"])
                c_over_s_direct.append(cd["api_ns"] / sd["api_ns"])
                c_over_s_whole_cpu.append(cw["cpu_ns"] / sw["cpu_ns"])
                c_over_s_direct_cpu.append(cd["cpu_ns"] / sd["cpu_ns"])
                joint_api.append(cd["api_ns"] / sw["api_ns"])
                joint_wall.append(cd["wall_ns"] / sw["wall_ns"])
                joint_cpu.append(cd["cpu_ns"] / sw["cpu_ns"])
                rss_sw.append(sw["maxrss_kib"] / 1024.0)
                rss_cw.append(cw["maxrss_kib"] / 1024.0)
                rss_sd.append(sd["maxrss_kib"] / 1024.0)
                rss_cd.append(cd["maxrss_kib"] / 1024.0)
                flt_sw.append(sw["minflt"])
                flt_cw.append(cw["minflt"])
                flt_sd.append(sd["minflt"])
                flt_cd.append(cd["minflt"])
                print(
                    f"  r={r}: {cand}/stock whole_cpu={cw['cpu_ns']/sw['cpu_ns']:.4f} direct_cpu={cd['cpu_ns']/sd['cpu_ns']:.4f} "
                    f"joint_api={cd['api_ns']/sw['api_ns']:.4f} inter_cpu={(cd['cpu_ns']/sd['cpu_ns'])/(cw['cpu_ns']/sw['cpu_ns']):.4f}",
                    flush=True,
                )
            rec = {
                "label": f"{tag}_{cand}",
                "cand": cand,
                "threads": t,
                "rounds": rounds,
                "worker_on_whole_api": list(gmean_ci(c_over_s_whole)),
                "worker_on_direct_api": list(gmean_ci(c_over_s_direct)),
                "worker_on_whole_cpu": list(gmean_ci(c_over_s_whole_cpu)),
                "worker_on_direct_cpu": list(gmean_ci(c_over_s_direct_cpu)),
                "direct_on_stock_api": list(gmean_ci(d_over_w_stock)),
                "direct_on_cand_api": list(gmean_ci(d_over_w_cand)),
                "joint_api": list(gmean_ci(joint_api)),
                "joint_wall": list(gmean_ci(joint_wall)),
                "joint_cpu": list(gmean_ci(joint_cpu)),
                "interaction_api": list(gmean_ci(inter_api)),
                "interaction_wall": list(gmean_ci(inter_wall)),
                "interaction_cpu": list(gmean_ci(inter_cpu)),
                "med_rss_mib": {
                    "stock_whole": statistics.median(rss_sw),
                    "cand_whole": statistics.median(rss_cw),
                    "stock_direct": statistics.median(rss_sd),
                    "cand_direct": statistics.median(rss_cd),
                },
                "med_minflt": {
                    "stock_whole": statistics.median(flt_sw),
                    "cand_whole": statistics.median(flt_cw),
                    "stock_direct": statistics.median(flt_sd),
                    "cand_direct": statistics.median(flt_cd),
                },
            }
            summaries.append(rec)
            print(f"\n=== 2x2 INTERACTION ({cand} x #3486 direct, T={t}, {btag}, N={rounds}) ===", flush=True)
            print(f"  worker on whole  CPU: {rec['worker_on_whole_cpu'][0]:.4f} [{rec['worker_on_whole_cpu'][1]:.4f}, {rec['worker_on_whole_cpu'][2]:.4f}] | API: {rec['worker_on_whole_api'][0]:.4f}", flush=True)
            print(f"  worker on direct CPU: {rec['worker_on_direct_cpu'][0]:.4f} [{rec['worker_on_direct_cpu'][1]:.4f}, {rec['worker_on_direct_cpu'][2]:.4f}] | API: {rec['worker_on_direct_api'][0]:.4f}", flush=True)
            print(f"  direct on stock  API: {rec['direct_on_stock_api'][0]:.4f} [{rec['direct_on_stock_api'][1]:.4f}, {rec['direct_on_stock_api'][2]:.4f}]", flush=True)
            print(f"  JOINT (cand+D/S+W)  : API {rec['joint_api'][0]:.4f} [{rec['joint_api'][1]:.4f}, {rec['joint_api'][2]:.4f}] | Wall {rec['joint_wall'][0]:.4f} | CPU {rec['joint_cpu'][0]:.4f}", flush=True)
            print(f"  INTERACTION ratio   : API {rec['interaction_api'][0]:.4f} [{rec['interaction_api'][1]:.4f}, {rec['interaction_api'][2]:.4f}] | CPU {rec['interaction_cpu'][0]:.4f} [{rec['interaction_cpu'][1]:.4f}, {rec['interaction_cpu'][2]:.4f}]", flush=True)
        save_results(tag, summaries, raw_rows)

    elif args.mode == "stage3":
        arms = args.arms or ["stock", "ce", "sce"]
        rounds = args.rounds or 6
        guards = [
            ("text.bz2", ["pool", "whole", "direct"]),
            ("text_x8.bz2", ["pool", "whole", "direct"]),
            ("runs.bz2", ["pool", "whole"]),
            ("pattern.bz2", ["pool", "whole"]),
            ("random.bz2", ["pool", "whole", "direct"]),
            ("records.bz2", ["pool", "whole"]),
        ]
        for cname, routes in guards:
            cp = CORPORA / cname
            for rt in routes:
                if rt == "direct" and not args.with_direct:
                    continue
                t, w = (3, 2) if rt == "pool" else (4, 4)
                summaries.append(
                    run_cell(f"s3_{cp.stem}_{rt}", arms, cp, rt, t, w, rounds, args.jcc32, args.with_direct, raw_rows)
                )
        save_results(f"stage3_{btag}", summaries, raw_rows)


if __name__ == "__main__":
    main()
