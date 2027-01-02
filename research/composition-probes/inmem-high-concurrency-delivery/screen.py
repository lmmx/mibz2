#!/usr/bin/env python3
"""Paired D/J multi-consumer screening harness for high-concurrency in-memory delivery.

Runs alternating paired rounds (stock vs cand) across D and JCC32 layouts,
verifies exact decoded byte counts and full-byte output hashes on every cell,
and computes geometric-mean ratios with 95% t-intervals on log-ratios.
"""

import argparse
import json
import math
import os
import statistics
import subprocess
import sys

CORPORA = {
    "wikidata": "corpora/wikidata.bz2",
    "wikidata-x4": "corpora/wikidata-x4.bz2",
    "wd-dist-431b": "corpora/wd-dist-431b.bz2",
    "json-x16": "corpora/json-x16.bz2",
    "pattern": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2",
    "pattern-gen": "research/composition-probes/inmem-low-threads/i9/pattern-gen.bz2",
    "records": "research/pooled-division/corpora/records.bz2",
    "random": "research/pooled-division/corpora/random.bz2",
    "text": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",
    "runs": "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2",
    "onebyte": "research/composition-probes/middle-workers-open/onebyte.bz2",
}

# Student-t critical values for 95% two-sided CI (df = 1..20)
T_CRIT_95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    11: 2.201,
    12: 2.179,
    13: 2.160,
    14: 2.145,
    15: 2.131,
    16: 2.120,
    17: 2.110,
    18: 2.101,
    19: 2.093,
    20: 2.086,
}


def run_one(binp, mode, path, req, disp, validate=False, pin=None, delay_us=0):
    """Run one single-rep probe invocation and parse its JSON record."""
    env = os.environ.copy()
    env["VALIDATE"] = "1" if validate else "0"
    if delay_us > 0:
        env["CALLER_DELAY_US"] = str(delay_us)
    else:
        env.pop("CALLER_DELAY_US", None)
    cmd = []
    if pin:
        cmd += ["taskset", "-c", pin]
    cmd += [binp, "decode", mode, path, str(req), str(disp), "1"]
    out = subprocess.check_output(cmd, env=env, text=True).strip().splitlines()[-1]
    return json.loads(out)


def ratio_ci(a_vals, b_vals):
    """Return (geo_mean, lo, hi) for paired ratios b_i / a_i."""
    logs = [math.log(max(b, 1e-6) / max(a, 1e-6)) for a, b in zip(a_vals, b_vals)]
    n = len(logs)
    mean = sum(logs) / n
    if n < 2:
        g = math.exp(mean)
        return g, g, g
    sd = statistics.stdev(logs)
    t = T_CRIT_95.get(n - 1, 1.96)
    half = t * sd / math.sqrt(n)
    return math.exp(mean), math.exp(mean - half), math.exp(mean + half)


def run_cell(stock_bin, cand_bin, layout, corpus, mode, req, disp, rounds, pin=None, delay_us=0):
    """Run alternating paired rounds for one cell and verify exact output parity."""
    path = CORPORA[corpus]
    s_runs, c_runs = [], []
    sigs = set()
    for r in range(rounds):
        val = r == 0
        if r % 2 == 0:
            ds = run_one(stock_bin, mode, path, req, disp, validate=val, pin=pin, delay_us=delay_us)
            dc = run_one(cand_bin, mode, path, req, disp, validate=val, pin=pin, delay_us=delay_us)
        else:
            dc = run_one(cand_bin, mode, path, req, disp, validate=val, pin=pin, delay_us=delay_us)
            ds = run_one(stock_bin, mode, path, req, disp, validate=val, pin=pin, delay_us=delay_us)
        s_runs.append(ds)
        c_runs.append(dc)
        sigs.add((ds["bytes"], ds["sig"]))
        sigs.add((dc["bytes"], dc["sig"]))
    if len(sigs) != 1:
        raise RuntimeError(
            f"EXACTNESS MISMATCH in {layout}/{corpus}/{mode}/req={req}/disp={disp}: {sigs}"
        )

    wr, wlo, whi = ratio_ci([x["wall_ms"] for x in s_runs], [x["wall_ms"] for x in c_runs])
    cr, clo, chi = ratio_ci([x["cpu_ms"] for x in s_runs], [x["cpu_ms"] for x in c_runs])
    sw = statistics.median([x["wall_ms"] for x in s_runs])
    cw = statistics.median([x["wall_ms"] for x in c_runs])
    sc = statistics.median([x["cpu_ms"] for x in s_runs])
    cc = statistics.median([x["cpu_ms"] for x in c_runs])
    scons = statistics.median([x["cons_cpu_ms"] for x in s_runs])
    ccons = statistics.median([x["cons_cpu_ms"] for x in c_runs])
    srss = statistics.median([x["rss_kib"] for x in s_runs]) / 1024.0
    crss = statistics.median([x["rss_kib"] for x in c_runs]) / 1024.0
    sbusy = statistics.median([x["busy"] for x in s_runs])
    cbusy = statistics.median([x["busy"] for x in c_runs])
    return {
        "layout": layout,
        "corpus": corpus,
        "mode": mode,
        "req": req,
        "disp": disp,
        "pin": pin or "unpinned",
        "delay_us": delay_us,
        "rounds": rounds,
        "bytes": s_runs[0]["bytes"],
        "sig": s_runs[0]["sig"],
        "stock_wall_ms": round(sw, 3),
        "cand_wall_ms": round(cw, 3),
        "wall_ratio": round(wr, 4),
        "wall_ci": [round(wlo, 4), round(whi, 4)],
        "stock_cpu_ms": round(sc, 3),
        "cand_cpu_ms": round(cc, 3),
        "cpu_ratio": round(cr, 4),
        "cpu_ci": [round(clo, 4), round(chi, 4)],
        "stock_cons_cpu_ms": round(scons, 3),
        "cand_cons_cpu_ms": round(ccons, 3),
        "stock_rss_mib": round(srss, 2),
        "cand_rss_mib": round(crss, 2),
        "rss_delta_mib": round(crss - srss, 2),
        "stock_busy": round(sbusy, 2),
        "cand_busy": round(cbusy, 2),
    }


def main():
    """CLI entry point for paired D/J screening suites."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--stock-d", default="/tmp/inmem-bins/probe-stock-D")
    ap.add_argument("--cand-d", default="/tmp/inmem-bins/probe-cand-D")
    ap.add_argument("--stock-j", default="/tmp/inmem-bins/probe-stock-J")
    ap.add_argument("--cand-j", default="/tmp/inmem-bins/probe-cand-J")
    ap.add_argument("--suite", choices=["core", "sweep", "guards", "all"], default="all")
    ap.add_argument("--rounds", type=int, default=5)
    ap.add_argument("--tsv", default="")
    args = ap.parse_args()

    cells = []
    if args.suite in ("core", "all"):
        # Multi-consumer + distinct corpus + delay across D and J at high concurrency (w=9, pub=10)
        for corpus in ["wikidata", "wikidata-x4", "wd-dist-431b", "json-x16"]:
            for mode in ["lent-hash", "lent-ends", "lent-swar-nl", "read4m-hash", "read64k-hash"]:
                if corpus == "wd-dist-431b" and mode in ("read64k-hash", "lent-swar-nl"):
                    continue
                if corpus == "json-x16" and mode in ("read64k-hash",):
                    continue
                cells.append((corpus, mode, 10, "9", None, 0))
        # Realistic JSON scan consumer spot checks on wikidata and json-x16
        cells.append(("wikidata", "lent-json", 10, "9", None, 0))
        cells.append(("json-x16", "lent-json", 10, "9", None, 0))
        # Caller-delay stress (pinned 0-3 w=3 and unpinned w=9)
        cells.append(("wikidata-x4", "lent-hash", 4, "3", "0-3", 200))
        cells.append(("wikidata-x4", "lent-hash", 10, "9", None, 200))

    if args.suite in ("sweep", "all"):
        # Requested worker sweep 1..20, pinned and unrestricted, public + explicit dispatch
        for req, disp, pin in [
            (1, "pub", "0"),
            (2, "pub", "0-1"),
            (3, "pub", "0-2"),
            (4, "pub", "0-3"),
            (4, "3", "0-3"),
            (4, "pub", None),
            (5, "4", None),
            (8, "7", None),
            (10, "pub", None),
            (10, "9", None),
            (12, "11", None),
            (16, "15", None),
            (20, "19", None),
            (20, "pub", None),
        ]:
            cells.append(("wikidata", "lent-hash", req, disp, pin, 0))
        for req, disp, pin in [
            (2, "pub", "0-1"),
            (3, "pub", "0-2"),
            (4, "3", "0-3"),
            (10, "9", None),
            (20, "19", None),
        ]:
            cells.append(("wikidata-x4", "lent-hash", req, disp, pin, 0))

    if args.suite in ("guards", "all"):
        # Small-pattern, JSON, RSS, runs, random, records, text, onebyte guards at low & high w
        for corpus in [
            "pattern",
            "pattern-gen",
            "records",
            "random",
            "text",
            "runs",
            "onebyte",
            "json-x16",
        ]:
            for req, disp, pin in [
                (2, "pub", "0-1"),
                (4, "3", "0-3"),
                (10, "9", None),
                (20, "19", None),
            ]:
                if corpus == "json-x16" and req in (10,):
                    continue
                cells.append((corpus, "lent-hash", req, disp, pin, 0))
                if corpus in ("pattern", "pattern-gen", "records", "json-x16") and req == 10:
                    cells.append((corpus, "read4m-hash", req, disp, pin, 0))

    layouts = [("D", args.stock_d, args.cand_d), ("J", args.stock_j, args.cand_j)]
    tsv_rows = []
    hdr = (
        "layout\tcorpus\tmode\treq\tdisp\tpin\tdelay_us\trounds\t"
        "stock_wall_ms\tcand_wall_ms\twall_ratio\twall_lo\twall_hi\t"
        "stock_cpu_ms\tcand_cpu_ms\tcpu_ratio\tcpu_lo\tcpu_hi\t"
        "stock_cons_ms\tcand_cons_ms\tstock_rss_mib\tcand_rss_mib\trss_delta_mib\t"
        "stock_busy\tcand_busy\tbytes\tsig"
    )
    tsv_f = open(args.tsv, "w") if args.tsv else None
    if tsv_f:
        tsv_f.write(hdr + "\n")
        tsv_f.flush()
    print(hdr, flush=True)
    try:
        for layout, sbin, cbin in layouts:
            for corpus, mode, req, disp, pin, delay in cells:
                r = run_cell(
                    sbin,
                    cbin,
                    layout,
                    corpus,
                    mode,
                    req,
                    disp,
                    args.rounds,
                    pin=pin,
                    delay_us=delay,
                )
                row = (
                    f"{r['layout']}\t{r['corpus']}\t{r['mode']}\t{r['req']}\t{r['disp']}\t{r['pin']}\t{r['delay_us']}\t{r['rounds']}\t"
                    f"{r['stock_wall_ms']:.3f}\t{r['cand_wall_ms']:.3f}\t{r['wall_ratio']:.4f}\t{r['wall_ci'][0]:.4f}\t{r['wall_ci'][1]:.4f}\t"
                    f"{r['stock_cpu_ms']:.3f}\t{r['cand_cpu_ms']:.3f}\t{r['cpu_ratio']:.4f}\t{r['cpu_ci'][0]:.4f}\t{r['cpu_ci'][1]:.4f}\t"
                    f"{r['stock_cons_cpu_ms']:.3f}\t{r['cand_cons_cpu_ms']:.3f}\t{r['stock_rss_mib']:.2f}\t{r['cand_rss_mib']:.2f}\t{r['rss_delta_mib']:+.2f}\t"
                    f"{r['stock_busy']:.2f}\t{r['cand_busy']:.2f}\t{r['bytes']}\t{r['sig']}"
                )
                print(row, flush=True)
                if tsv_f:
                    tsv_f.write(row + "\n")
                    tsv_f.flush()
    finally:
        if tsv_f:
            tsv_f.close()


if __name__ == "__main__":
    main()
