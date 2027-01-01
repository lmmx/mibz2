#!/usr/bin/env python3
"""Reproducible matched-layout (D + JCC32) paired A/B harness for stream-critpath."""

import argparse
import json
import math
import os
import statistics
import subprocess
import sys
from collections import defaultdict

T_CRIT_95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447,
    7: 2.365, 8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 15: 2.131,
}


def run_one(binary: str, arm: str, corpus_path: str, threads: int) -> dict:
    cmd = [binary, "child", arm, str(threads), corpus_path]
    out = subprocess.check_output(cmd, text=True)
    for line in reversed(out.strip().splitlines()):
        line = line.strip()
        if line.startswith("{"):
            rec = json.loads(line)
            if rec.get("err"):
                raise RuntimeError(f"ab child error {cmd}: {rec['err']}")
            return rec
    raise RuntimeError(f"No JSON line from {cmd}: {out}")


def geo_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mean = sum(logs) / n
    if n < 2:
        g = math.exp(mean)
        return g, g, g
    sd = statistics.stdev(logs)
    t = T_CRIT_95.get(n - 1, 1.96)
    half = t * sd / math.sqrt(n)
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half)


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--stock-d", required=True)
    p.add_argument("--cand-d", required=True)
    p.add_argument("--stock-j", required=True)
    p.add_argument("--cand-j", required=True)
    p.add_argument("--corpora-dir", required=True)
    p.add_argument("--out-jsonl", required=True)
    p.add_argument("--threads", type=int, default=4)
    p.add_argument("--rounds", type=int, default=6)
    p.add_argument("--arm", default="mibz2")
    p.add_argument(
        "--corpora",
        nargs="+",
        default=[
            "wikidata",
            "wikidata-x4",
            "distinct-400",
            "distinct-1200",
            "text",
            "records",
            "random",
            "pattern",
            "runs",
            "onebyte",
        ],
    )
    args = p.parse_args()

    bins = {
        "stock-D": args.stock_d,
        "cand-D": args.cand_d,
        "stock-J": args.stock_j,
        "cand-J": args.cand_j,
    }
    order_even = ["stock-D", "cand-D", "stock-J", "cand-J"]
    order_odd = ["cand-J", "stock-J", "cand-D", "stock-D"]

    records = []
    with open(args.out_jsonl, "w") as fout:
        for corpus in args.corpora:
            cpath = os.path.join(args.corpora_dir, f"{corpus}.bz2")
            if not os.path.exists(cpath):
                print(f"SKIP missing {cpath}", file=sys.stderr)
                continue
            # 1 warmup round across all 4 arms
            for label in order_even:
                run_one(bins[label], args.arm, cpath, args.threads)

            hashes = set()
            for r in range(args.rounds):
                order = order_even if (r % 2 == 0) else order_odd
                for label in order:
                    rec = run_one(bins[label], args.arm, cpath, args.threads)
                    rec["label"] = label
                    rec["corpus"] = corpus
                    rec["round"] = r
                    rec["threads"] = args.threads
                    rec["arm_name"] = args.arm
                    hashes.add(rec.get("hash"))
                    records.append(rec)
                    fout.write(json.dumps(rec) + "\n")
            fout.flush()
            if len(hashes) != 1:
                raise AssertionError(f"HASH MISMATCH on {corpus}: {hashes}")
            print(f"DONE {corpus} (T={args.threads}, arm={args.arm}, {args.rounds} rounds, hash={next(iter(hashes))})", flush=True)

    # Summarize
    by_corpus = defaultdict(lambda: defaultdict(list))
    for rec in records:
        by_corpus[rec["corpus"]][rec["label"]].append(rec)

    hdr = (
        f"{'corpus':<14} {'stock-D ms':>10} {'cand-D ms':>10} {'D ratio':>8} "
        f"{'stock-J ms':>10} {'cand-J ms':>10} {'J ratio':>8} "
        f"{'pooled [95% CI]':>22} {'lastB':>7} {'CPU':>7} {'occ':>5} {'RSS MiB (x)':>16}"
    )
    print("\n" + hdr)
    print("-" * len(hdr))
    for corpus in args.corpora:
        if corpus not in by_corpus:
            continue
        m = by_corpus[corpus]
        sd_w = [x["wall"] * 1000 for x in m["stock-D"]]
        cd_w = [x["wall"] * 1000 for x in m["cand-D"]]
        sj_w = [x["wall"] * 1000 for x in m["stock-J"]]
        cj_w = [x["wall"] * 1000 for x in m["cand-J"]]
        d_ratios = [c / s for c, s in zip(cd_w, sd_w)]
        j_ratios = [c / s for c, s in zip(cj_w, sj_w)]
        pooled_ratios = [math.sqrt(dr * jr) for dr, jr in zip(d_ratios, j_ratios)]
        gd, _, _ = geo_ci(d_ratios)
        gj, _, _ = geo_ci(j_ratios)
        gp, lo, hi = geo_ci(pooled_ratios)

        lb_d = [c["last_byte_s"] / s["last_byte_s"] for c, s in zip(m["cand-D"], m["stock-D"]) if s.get("last_byte_s") and c.get("last_byte_s")]
        lb_j = [c["last_byte_s"] / s["last_byte_s"] for c, s in zip(m["cand-J"], m["stock-J"]) if s.get("last_byte_s") and c.get("last_byte_s")]
        lb_g = geo_ci([math.sqrt(a * b) for a, b in zip(lb_d, lb_j)])[0] if lb_d and lb_j else float("nan")

        cpu_d = [c["cpu"] / s["cpu"] for c, s in zip(m["cand-D"], m["stock-D"]) if s.get("cpu", 0) > 0]
        cpu_j = [c["cpu"] / s["cpu"] for c, s in zip(m["cand-J"], m["stock-J"]) if s.get("cpu", 0) > 0]
        cpu_g = geo_ci([math.sqrt(a * b) for a, b in zip(cpu_d, cpu_j)])[0] if cpu_d and cpu_j else float("nan")
        occ_c = statistics.median([x["cpu"] / x["wall"] for x in m["cand-D"] + m["cand-J"] if x["wall"] > 0])

        s_rss = statistics.median([x["rss_kb"] / 1024.0 for x in m["stock-D"] + m["stock-J"]])
        c_rss = statistics.median([x["rss_kb"] / 1024.0 for x in m["cand-D"] + m["cand-J"]])
        rss_x = c_rss / s_rss if s_rss > 0 else float("nan")

        lb_str = f"{lb_g:6.3f}x" if not math.isnan(lb_g) else "    n/a"
        print(
            f"{corpus:<14} {statistics.median(sd_w):10.2f} {statistics.median(cd_w):10.2f} {gd:7.3f}x "
            f"{statistics.median(sj_w):10.2f} {statistics.median(cj_w):10.2f} {gj:7.3f}x "
            f"{gp:6.3f}x [{lo:.3f},{hi:.3f}] {lb_str} {cpu_g:6.3f}x {occ_c:5.2f} "
            f"{s_rss:4.1f}->{c_rss:4.1f} ({rss_x:.2f}x)"
        )


if __name__ == "__main__":
    main()
