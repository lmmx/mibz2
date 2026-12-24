#!/usr/bin/env python3
"""scr_attr.py (paid-inversion-climb, feed item scratch-residency): exact attribution of the per-worker scratch
of the direct route's Plan job, per block, and the line overlaps that liveness placements can reach.

Build-free. Inputs: research/cost-map/results/block-costs.tsv (233 Open x1 blocks, production counts), the
held-out census map/census-data/results/distinct-s20-blocks.tsv (142 blocks of corpora/wikidata-distinct.bz2,
stride 20: n, m, strips, bands), and the 16 shared captures (captures/load.py; MANIFEST pins) for the exact
ThinQ chunk layout, which the counts do not give. Source pin 10ffe9de12b6 (/home/user/scratch/pic/base/src),
#3940 head 3e28f5db (git show).

Buffers (bytes a block; code citations in synth/C/feed-feed-scratch-residency.md s1):
  syms     SymBuf.bytes, 1 B a symbol (block.rs:32)                                   live H..M (master), H..W (#3940)
  bitmaps  Runs.lit + Runs.one, 1 bit a symbol each (runs.rs:157-158, 620-623)        live M
  tables   ScanScratch.tables, 6 Huff of 4 KiB lut + 2 KiB sub_lut + 1.2 KB (huff.rs:134-148)   live H
  runs     Runs.runs, 2 B a record (master only; #3940's front writes none)            live M..X (refusal insurance)
  queue    ThinQ chunks in the work area Scratch.rle, 2,048 B stride, 1,008 ranks a chunk (outq.rs:299-340)
  wtape    the word tape FlatSlice at work[free_offset..], 256 atoms + put_bytes (out_scratch_flat.rs:487)   live E..S
  hdr      edges[..4ns] (u32: strips 3 + image order 1; 5ns words on #3940's ranks path)  live P..S
  arena    edges[hdr..], 16 B a Narrow node, init_nodes + 1                            live A..S
  bands    Kernel.bands, 8 B a band                                                    live S..W
  dict     inline16 16 B + lens 1 B a code, codes = 256 + short bands + long bands; spelling = long words   S..Finish
  links    edges[..m], 4 B a retained row                                              live W..X
  ptape    Buffer.pre page tape, 512 B a page, num_pages (out_tail_tour.rs:44, program.rs:99-127)   X..Finish

Outputs: scripts/out/scr_attr.json and a printed table. Run:
    python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/scr_attr.py
"""
import csv
import json
import os
import random
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
ROOT = INV.parents[2]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402
from bands_census import shipped  # noqa: E402

C, STRIDE_B = 1008, 2048          # ThinQ chunk ranks, chunk bytes (outq.rs CHUNK, STRIDE)
LINE = 64
TABLES_B = 6 * (4096 + 2048 + 23 * 8 + 258 * 2 + 256 + 16)
PAGE = 512
N_ANCHORS = 96
OUT_B = 838_800_784              # x4 output bytes
BLOCKS_X4 = 932


def lines(nbytes):
    return -(-int(nbytes) // LINE)


# ----------------------------------------------------------------------------- the 233 production blocks
def production():
    rows = [r for r in csv.DictReader(open(ROOT / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
            if r["is_open"] == "1"]
    assert len(rows) == 233
    out = []
    for r in rows:
        g = {k: int(r[k]) for k in ("n", "huff_syms", "mtf_runs", "m", "strips", "init_nodes", "put_bytes",
                                     "bands", "bands_short", "bands_long", "num_pages", "long_spells")}
        out.append(g)
    tot = {k: sum(g[k] for g in out) for k in out[0]}
    assert tot["m"] == 26_567_581 and tot["strips"] == 755_021 and tot["huff_syms"] == 24_970_771
    assert tot["mtf_runs"] == 16_320_934 and tot["bands"] == 827_858
    return out


# ----------------------------------------------------------------------------- exact ThinQ layout on a capture
def thinq_layout(B):
    """Pass 1's chunk assignment, replayed: thin runs in L order, per byte a chunk chain of 1,008 ranks;
    the fast path stores 32 B at 2f (f + 16 <= C), the slow path exactly. Returns per chunk the touched byte
    extent [0, e) inside its 2,048 B stride, in chunk-id order."""
    L = np.asarray(B.L)
    thin = np.asarray(B.thin)
    n = len(L)
    # maximal runs of (byte, thin) in L order
    key = L.astype(np.int32) * 2 + thin.astype(np.int32)
    cut = np.flatnonzero(np.diff(key)) + 1
    starts = np.concatenate(([0], cut))
    ends = np.concatenate((cut, [n]))
    fill = {}
    chunk_of = {}
    extent = []
    for s, e in zip(starts, ends):
        if not thin[s]:
            continue
        a = int(L[s])
        w = int(e - s)
        # thin runs are at most 16 rows; a longer stretch of thin rows of one byte is several runs only at p
        while w > 0:
            take = min(w, 16)
            f = fill.get(a)
            if f is None or f == C:
                chunk_of[a] = len(extent)
                extent.append(0)
                f = 0
            cid = chunk_of[a]
            if f + 16 <= C:                       # fast path: one 32 B iota store at 2f
                extent[cid] = max(extent[cid], 2 * f + 32)
                t = min(take, C - f)
            else:                                 # slow path: exact, up to the chunk end
                t = min(take, C - f)
                extent[cid] = max(extent[cid], 2 * (f + t))
            fill[a] = f + t
            w -= t
            take -= t
            if take:                              # rest of this run spills into a new chunk
                w += 0
    return extent


def touched_lines_below(extent, limit_b):
    """queue lines touched by the block that lie in [0, limit_b) of the work area"""
    cnt = 0
    for cid, e in enumerate(extent):
        base = cid * STRIDE_B
        if base >= limit_b:
            break
        top = min(base + e, limit_b)
        if top > base:
            cnt += (top - 1) // LINE - base // LINE + 1
    return cnt


def capture_rows():
    out = []
    for b in blocks():
        B = load(b)
        ext = thinq_layout(B)
        sh = shipped(B)
        m = int(np.asarray(B.thin).sum())
        nsym = int(B.meta["nsym"])
        L = np.asarray(B.L)
        runs = 1 + int((L[1:] != L[:-1]).sum())          # maximal runs; records split at 127 (a few more)
        lng = [w for (_k, _d, w) in sh["bands"] if len(w) > 16]
        long_bytes = len(set(lng)) and sum(len(w) for w in set(lng))
        q_lines = sum((e - 1) // LINE + 1 for e in ext if e)
        out.append(dict(tag=f"{b[0]}-b{b[1]}", n=B.n, m=m, nsym=nsym, runs=runs, ns=sh["ns"],
                        init_nodes=sh["init_nodes"], put_bytes=sh["put_bytes"], bands=len(sh["bands"]),
                        long_unique=len(set(lng)), long_bytes=long_bytes, chunks=len(ext),
                        q_lines=q_lines, q_extent_b=len(ext) * STRIDE_B, q_touched_b=q_lines * LINE, ext=ext))
    return out


# ----------------------------------------------------------------------------- per-block buffer sizes
def sizes(g, q_lines_per_m, q_extent_per_m, long_b_per_band, ranks=False):
    m, ns = g["m"], g["strips"]
    pages = g.get("num_pages") or int(m / 256 + 49.8)
    codes = 256 + g["bands_short"] + g["bands_long"]
    hdr_w = 5 * ns if ranks else 4 * ns
    b = dict(
        syms=g["huff_syms"],
        bitmaps=g["huff_syms"] // 4,
        tables=TABLES_B,
        runs=0 if ranks else 2 * g["mtf_runs"],
        rstrips=12 * ns if ranks else 0,                 # #3940: Ranks.strips, a separate Vec<u32>
        queue=int(q_lines_per_m * m) * LINE,
        wtape=256 + g["put_bytes"],
        hdr=4 * hdr_w,
        arena=16 * (g["init_nodes"] + 1),
        bands=8 * g["bands"],
        dict=17 * codes + int(long_b_per_band * g["bands_long"]),
        links=4 * m,
        ptape=PAGE * pages,
    )
    b["q_extent"] = int(q_extent_per_m * m)
    b["edges_hot"] = b["hdr"] + b["arena"]
    b["tail"] = max(0, b["links"] - b["edges_hot"])
    # distinct lines touched a Plan, shipped: hdr+arena lie inside links' range when 4m exceeds them
    b["edges"] = max(b["links"], b["edges_hot"])
    b["worker_scratch"] = (b["syms"] + b["bitmaps"] + b["tables"] + b["runs"] + b["rstrips"] + b["queue"]
                           + b["wtape"] + b["edges"] + b["bands"])
    b["buffer"] = b["ptape"] + b["dict"]
    b["footprint"] = b["worker_scratch"] + b["buffer"]
    return b


def live_peak(b, insurance_runs=True, insurance_syms=False):
    """peak of the live bytes at each stage boundary (H M P F/A E S W C X), with Runs (master) or Syms
    (#3940) kept as refusal insurance until the chase ends"""
    R = b["runs"] if insurance_runs else 0
    S = b["syms"] if insurance_syms else 0
    st = {
        "H": b["tables"] + b["syms"],
        "M": b["syms"] + b["bitmaps"] + b["runs"],
        "P": S + b["runs"] + b["rstrips"] + b["queue"] + b["hdr"],
        "A": S + R + b["queue"] + b["hdr"] + b["arena"],
        "E": S + R + b["queue"] + b["hdr"] + b["arena"] + b["wtape"],
        "S": S + R + b["queue"] + b["arena"] + b["wtape"] + b["bands"] + b["dict"],
        "W": S + R + b["queue"] + b["bands"] + b["dict"] + b["links"],
        "C": S + R + b["dict"] + b["links"],
        "X": R + b["dict"] + b["links"] + b["ptape"],
    }
    return max(st.values()), st


def main():
    prod = production()
    caps = capture_rows()
    x1c = [c for c in caps if c["tag"].startswith("x1")]
    dvc = [c for c in caps if c["tag"].startswith("dev")]

    def ratio(cs, a, bkey):
        return sum(c[a] for c in cs) / sum(c[bkey] for c in cs)

    qlpm_x1 = ratio(x1c, "q_lines", "m")
    qepm_x1 = ratio(x1c, "q_extent_b", "m")
    qlpm_dv = ratio(dvc, "q_lines", "m")
    qepm_dv = ratio(dvc, "q_extent_b", "m")
    lbpb_x1 = ratio(x1c, "long_bytes", "long_unique")
    lbpb_dv = ratio(dvc, "long_bytes", "long_unique")
    print("captures: ThinQ touched lines per retained row x1 %.5f (%.3f B/row), dev %.5f (%.3f B/row)"
          % (qlpm_x1, qlpm_x1 * 64, qlpm_dv, qlpm_dv * 64))
    print("          ThinQ extent per row x1 %.3f B, dev %.3f B; unique LONG word bytes x1 %.1f, dev %.1f"
          % (qepm_x1, qepm_dv, lbpb_x1, lbpb_dv))
    for c in caps:
        print(f"  {c['tag']:9s} m {c['m']:7d} chunks {c['chunks']:4d} q_touched {c['q_touched_b']/1e3:6.1f} KB"
              f" extent {c['q_extent_b']/1e3:6.1f} KB  (2m {2*c['m']/1e3:6.1f})  wtape {(256+c['put_bytes'])/1e3:6.1f}"
              f"  init_nodes {c['init_nodes']}")

    # ------------------------------------------------------------ 233-block attribution, master and #3940
    res = {}
    for arm, ranks in (("master", False), ("pr3940", True)):
        tot = {}
        peaks = []
        for g in prod:
            b = sizes(g, qlpm_x1, qepm_x1, lbpb_x1, ranks)
            for k, v in b.items():
                tot[k] = tot.get(k, 0) + v
            pk, _ = live_peak(b, insurance_runs=not ranks, insurance_syms=ranks)
            peaks.append(pk)
        mean = {k: v / 233 for k, v in tot.items()}
        res[arm] = dict(mean_kb={k: round(v / 1e3, 1) for k, v in mean.items()},
                        peak_live_kb=round(sum(peaks) / 233 / 1e3, 1))
        print(f"\n[{arm}] mean KB a block:", {k: round(v / 1e3, 1) for k, v in mean.items()
                                             if k not in ("q_extent",)})
        print(f"[{arm}] peak live set (insurance kept) {sum(peaks)/233/1e3:.1f} KB; footprint "
              f"{mean['footprint']/1e3:.1f} KB; worker scratch {mean['worker_scratch']/1e3:.1f}; buffer "
              f"{mean['buffer']/1e3:.1f}")

    # ------------------------------------------------------------ C1: queue lines that land on the previous tape
    # The Plan pops a Buffer whose work area holds the previous block's page tape at [0, T_prev) (pages placed
    # forward from 0). This block's ThinQ chunks start at 0 too. Hot = queue-touched lines below T_prev.
    rng = random.Random(1)
    t_prev_x1 = [PAGE * g["num_pages"] for g in prod]
    held = [r for r in csv.DictReader(open(INV / "map/census-data/results/distinct-s20-blocks.tsv"), delimiter="\t")]
    t_prev_ho = [PAGE * int(int(r["m"]) / 256 + 49.8) for r in held]
    c1 = {}
    for name, cs, tp in (("x1", x1c, t_prev_x1), ("dev", dvc, t_prev_ho)):
        hot = tl = 0
        for c in cs:
            for _ in range(200):
                T = rng.choice(tp)
                hot += touched_lines_below(c["ext"], T)
                tl += c["q_lines"]
        c1[name] = dict(hot_share_of_queue=round(hot / tl, 4))
        print(f"\nC1 [{name}] share of ThinQ touched lines inside the previous tape's range: {hot/tl:.4f}")

    # ------------------------------------------------------------ C2: word tape under the Links tail
    # tape at the arena bound: byte 4 * (hdr_words + 4 * (3 ns + 3)) (out_scratch_flat.rs:509-516, STRIDE 4);
    # covered = its overlap with links' range [0, 4m)
    c2 = {}
    for arm, ranks in (("master", False), ("pr3940", True)):
        cov = tw = cov_tight = 0
        for g in prod:
            ns, m = g["strips"], g["m"]
            hdr_w = 5 * ns if ranks else 4 * ns
            t0 = 4 * (hdr_w + 4 * (3 * ns + 3))
            t0t = 4 * (hdr_w + 4 * (g["init_nodes"] + 1))
            T = 256 + g["put_bytes"]
            cov += max(0, min(4 * m, t0 + T) - t0)
            cov_tight += max(0, min(4 * m, t0t + T) - t0t)
            tw += T
        c2[arm] = dict(covered_share_bound=round(cov / tw, 4), covered_share_tight=round(cov_tight / tw, 4),
                       covered_kb_block_bound=round(cov / 233 / 1e3, 1),
                       covered_kb_block_tight=round(cov_tight / 233 / 1e3, 1), wtape_kb_block=round(tw / 233 / 1e3, 1))
        print(f"C2 [{arm}] word tape covered by links' range: bound {cov/tw:.4f} ({cov/233/1e3:.1f} KB a block), "
              f"tight {cov_tight/tw:.4f} ({cov_tight/233/1e3:.1f} KB a block) of {tw/233/1e3:.1f} KB")

    # ------------------------------------------------------------ held-out regime (census m, strips, bands; capture ratios)
    ho = {}
    dv_ratio = dict(syms_per_m=ratio(dvc, "nsym", "m"), runs_per_m=ratio(dvc, "runs", "m"),
                    nodes_per_strip=ratio(dvc, "init_nodes", "ns"), putb_per_strip=ratio(dvc, "put_bytes", "ns"))
    tot = {}
    for r in held:
        m, ns, bands = int(r["m"]), int(r["strips"]), int(r["bands"])
        g = dict(n=int(r["n"]), huff_syms=int(dv_ratio["syms_per_m"] * m), mtf_runs=int(dv_ratio["runs_per_m"] * m),
                 m=m, strips=ns, init_nodes=int(dv_ratio["nodes_per_strip"] * ns),
                 put_bytes=int(dv_ratio["putb_per_strip"] * ns), bands=bands,
                 bands_short=int(0.32 * bands), bands_long=int(0.13 * bands), num_pages=int(m / 256 + 49.8))
        b = sizes(g, qlpm_dv, qepm_dv, lbpb_dv)
        for k, v in b.items():
            tot[k] = tot.get(k, 0) + v
        tot["n"] = tot.get("n", 0) + g["n"]
    nb = len(held)
    ho = dict(blocks=nb, mean_kb={k: round(v / nb / 1e3, 1) for k, v in tot.items()},
              per_output_byte={k: round(v / tot["n"], 4) for k, v in tot.items() if k != "n"}, ratios=dv_ratio)
    print(f"\nheld-out ({nb} census blocks, capture ratios {dv_ratio}): mean KB", ho["mean_kb"])

    os.makedirs(HERE / "out", exist_ok=True)
    for c in caps:
        c.pop("ext")
    json.dump(dict(captures=caps, ratios=dict(q_lines_per_m_x1=qlpm_x1, q_extent_per_m_x1=qepm_x1,
                                              q_lines_per_m_dev=qlpm_dv, q_extent_per_m_dev=qepm_dv,
                                              long_bytes_per_unique_x1=lbpb_x1, long_bytes_per_unique_dev=lbpb_dv),
                   production=res, c1=c1, c2=c2, heldout=ho),
              open(HERE / "out/scr_attr.json", "w"), indent=1)


if __name__ == "__main__":
    main()
