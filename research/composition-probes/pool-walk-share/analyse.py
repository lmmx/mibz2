#!/usr/bin/env python3
"""Split the pool's post-Huffman excess by stage, from existing i9 bundles only.

Usage: analyse.py POOLTRACE_DIR POOL8_DIR TIMELINE_DIR
Each DIR is an extracted evidence bundle holding raw_runs.jsonl:
  oracle-crossing-pooltrace/run-20261207T094420Z.tar.gz (sha256 f1e50115...)
  oracle-crossing-pool8/run-20261207T103622Z.tar.gz     (sha256 3b123857...)
  oracle-crossing-timeline/run-20261207T090829Z.tar.gz  (sha256 cb5c1741...)
Prints findings rows (tab-separated). Read-only; no timing of its own.
"""

import glob
import json
import math
import statistics as st
import sys


def load(d):
    """Rows of the bundle under d."""
    (p,) = glob.glob(d.rstrip("/") + "/**/raw_runs.jsonl", recursive=True)
    return [json.loads(line) for line in open(p)]


def stage_split(r):
    """(post-Huffman decode wall, its thread CPU, Huffman reading) summed over workers, ms."""
    dec = cpu = huf = 0
    for th in r["child"]["timeline"]:
        if th["name"] in ("main", "mibz2-scan"):
            continue
        jg = ds = None
        for ts, kind, _blk, c, _ in th["marks"]:
            if kind == "JobGot":
                jg = ts
            elif kind == "DecodeStart":
                ds = (ts, c)
                if jg is not None and th["name"].startswith("pool"):
                    huf += ts - jg
            elif kind == "DecodeEnd":
                dec += ts - ds[0]
                cpu += c - ds[1]
    return dec / 1e6, cpu / 1e6, huf / 1e6


def per_block_cpu(r):
    """Post-Huffman thread CPU per block index, ms."""
    out = {}
    for th in r["child"]["timeline"]:
        ds = None
        for ts, kind, blk, c, _ in th["marks"]:
            if kind == "DecodeStart":
                ds = c
            elif kind == "DecodeEnd":
                out[blk] = (c - ds) / 1e6
    return out


def held_mean(r):
    """time-mean finished-undelivered blocks, Ready to Taken, over the decode."""
    ready, taken = {}, {}
    for th in r["child"]["timeline"]:
        for ts, kind, blk, _c, _ in th["marks"]:
            if kind == "Ready":
                ready[blk] = ts
            elif kind == "Taken":
                taken[blk] = ts
    span = max(taken.values()) - min(ready.values())
    return sum(taken[b] - ready[b] for b in ready) / span


def walk(r):
    """Summed Open walk, ms."""
    return r["child"]["c_timed"]["replay_walk_ns"] / 1e6


def edge(r):
    """Summed edge copy, ms."""
    return r["child"]["c_timed"]["replay_edge_copy_ns"] / 1e6


def rd(r):
    """DRAM reads, GB."""
    return r["imc"]["uncore_imc/data_reads/"]["bytes"] / 1e9


def wr(r):
    """DRAM writes, GB."""
    return r["imc"]["uncore_imc/data_writes/"]["bytes"] / 1e9


def main(pt, p8, tl):
    """Print the findings rows."""
    rows = {"pt": load(pt), "p8": load(p8), "tl": load(tl)}
    arms = {
        "pool9": [r for k in ("pt", "p8") for r in rows[k] if r["arm"] == "PCa0nLt"],
        "pool8": [r for r in rows["p8"] if r["arm"] == "P8Ca0nLt"],
        "stream": [r for r in rows["tl"] if r["arm"] == "Ca0nLt"],
        "floor": [r for r in rows["tl"] if r["arm"] == "SCa0nLt"],
    }
    untraced = {
        "pool9": [r for k in ("pt", "p8") for r in rows[k] if r["arm"] == "PCa0nL"],
        "pool8": [r for r in rows["p8"] if r["arm"] == "P8Ca0nL"],
        "stream": [r for r in rows["tl"] if r["arm"] == "Ca0nL"],
        "floor": [r for r in rows["tl"] if r["arm"] == "SCa0nL"],
    }
    print("quantity\tpool9\tpool8\tstream\tfloor")
    m = {}
    for a, rr in arms.items():
        s = [stage_split(r) for r in rr]
        dec = st.median(x[0] for x in s)
        w = st.median(walk(r) for r in rr)
        e = st.median(edge(r) for r in rr)
        rest = st.median(x[0] - walk(r) - edge(r) for x, r in zip(s, rr))
        m[a] = dict(
            n=len(rr),
            wall=st.median(1e3 * r["child"]["wall"] for r in rr),
            dec=dec,
            huf=st.median(x[2] for x in s),
            walk=w,
            edge=e,
            rest=rest,
            rd=st.median(rd(r) for r in rr),
            wr=st.median(wr(r) for r in rr),
            workers=sum(
                1 for th in rr[0]["child"]["timeline"] if th["name"] not in ("main", "mibz2-scan")
            ),
            uwalk=st.median(walk(r) for r in untraced[a]),
            held=st.median(held_mean(r) for r in rr),
        )
    order = ["pool9", "pool8", "stream", "floor"]

    def line(label, key, fmt="{:.1f}"):
        print(label + "\t" + "\t".join(fmt.format(m[a][key]) for a in order))

    line("traced rounds", "n", "{}")
    line("decoding workers", "workers", "{}")
    line("traced wall ms (median)", "wall", "{:.2f}")
    line("Huffman reading on the workers, summed ms", "huf")
    line("post-Huffman decode, summed wall ms", "dec")
    line("  Open walk (replay_walk_ns), summed ms", "walk")
    line("  edge copy (replay_edge_copy_ns), summed ms", "edge")
    line("  the rest (MTF/runs front, RLE1, CRC, glue), summed ms", "rest")
    line("Open walk, untraced arm, summed ms", "uwalk")
    line("DRAM reads GB per decode", "rd", "{:.3f}")
    line("DRAM writes GB per decode", "wr", "{:.3f}")
    line("finished blocks held for delivery, time-mean", "held")
    for a in ("pool9", "pool8", "floor"):
        dx = m[a]["dec"] - m["stream"]["dec"]
        dw = m[a]["walk"] - m["stream"]["walk"]
        de = m[a]["edge"] - m["stream"]["edge"]
        dr = m[a]["rest"] - m["stream"]["rest"]
        k = m[a]["workers"]
        print(
            f"{a} minus stream: post-Huffman, walk, edge, rest (summed ms)\t"
            f"{dx:+.1f}\t{dw:+.1f} ({100 * dw / dx:.0f}%)\t{de:+.1f}\t{dr:+.1f} ({100 * dr / dx:.0f}%)"
        )
        print(
            f"{a} ceiling if that stage ran at the stream's rate, ms of wall (summed / {k} saturated workers)\t"
            f"all {dx / k:.1f}\twalk {dw / k:.1f}\trest {dr / k:.1f}"
        )
        print(
            f"{a} minus stream: DRAM reads, writes GB\t{m[a]['rd'] - m['stream']['rd']:+.3f}\t{m[a]['wr'] - m['stream']['wr']:+.3f}"
        )
    for a in ("pool9", "pool8"):
        for lab, rr in (("traced", arms[a]), ("untraced", untraced[a])):
            w = [walk(r) for r in rr]
            print(
                f"{a} {lab} across rounds (n={len(rr)}): corr(walk, DRAM reads), corr(walk, DRAM writes), corr(walk, wall)\t"
                f"{st.correlation(w, [rd(r) for r in rr]):.2f}\t{st.correlation(w, [wr(r) for r in rr]):.2f}\t"
                f"{st.correlation(w, [r['child']['wall'] for r in rr]):.2f}"
            )

    # per block, same block index in both layouts
    def med_blocks(rr):
        ds = [per_block_cpu(r) for r in rr]
        return ds, {b: st.median(d[b] for d in ds) for b in ds[0]}

    _, strm = med_blocks(arms["stream"])
    bs = sorted(strm)
    big = [b for b in bs if strm[b] > 0.1]
    small = [b for b in bs if strm[b] <= 0.1]
    for a in ("pool9", "pool8", "floor"):
        ds, med = med_blocks(arms[a])
        print(
            f"{a}: per-block CPU corr with the stream's, same index\t{st.correlation([med[b] for b in bs], [strm[b] for b in bs]):.3f}"
        )
        print(
            f"{a}: summed post-Huffman CPU, {len(big)} blocks over 0.1 ms in the stream / {len(small)} others (stream)\t"
            f"{sum(med[b] for b in big):.1f} / {sum(med[b] for b in small):.1f}\t({sum(strm[b] for b in big):.1f} / {sum(strm[b] for b in small):.1f})"
        )
        rat = sorted(med[b] / strm[b] for b in big)
        q = [rat[int(p * (len(rat) - 1))] for p in (0.1, 0.25, 0.5, 0.75, 0.9)]
        print(
            f"{a}/stream per-block CPU ratio, large blocks, p10 p25 p50 p75 p90\t"
            + " ".join(f"{x:.3f}" for x in q)
        )
        logs = {b: [math.log(d[b] / strm[b]) for d in ds] for b in big}
        tot = st.pvariance([x for v in logs.values() for x in v])
        within = st.mean(st.pvariance(v) for v in logs.values())
        mr = {b: st.median(v) for b, v in logs.items()}
        print(
            f"{a}: share of log-ratio variance explained by block identity; corr(block's median ratio, its stream CPU)\t"
            f"{100 * (1 - within / tot):.0f}%\t{st.correlation([mr[b] for b in big], [strm[b] for b in big]):.2f}"
        )


if __name__ == "__main__":
    main(*sys.argv[1:4])
