"""spi--check (d): working set and DRAM-traffic consequence of B1 (merge3 + dfs2) beside the 0.88 MiB output, MODEL s4.
Inputs: E1 split24 at LL = 2 MiB (out/e1/split24.2097152.json via out/price-train.json counts), E0 sizes, fk2 arena
high-water (out/exact/fk2-*.jsonl). Single-process Cachegrind with no output stream: LL misses are a LOWER bound.
DRAM bytes per LL miss: 64 B fetched (read miss, or write-allocate fetch); each LL write-miss line is dirty and is
written back once (64 B). B/B = DRAM bytes / output bytes.
usage: python3 tools/traffic.py
"""
import csv
import json

C = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check"
X1_R, X1_EV = 15.549e6, 28.583e6
merge = dict(L3mr=0.0185, L3mw=0.1906)      # per run, split24 LL = 2 MiB (out/price-train.txt)
dfs = dict(L3mr=0.0151, L3mw=0.0229)        # per event
n_tr = 0
for r in csv.DictReader(open("/home/user/mibz2/research/uc-intermediate/census/out/base-x1-all.tsv"), delimiter="\t"):
    if int(r["id"]) < 117:
        n_tr += int(r["n"])
n_x1 = n_tr * 26_567_581 / 13_042_101
rd = X1_R * merge["L3mr"] + X1_EV * dfs["L3mr"]
wr = X1_R * merge["L3mw"] + X1_EV * dfs["L3mw"]
dram = (rd + wr) * 64 + wr * 64
removed_credit_max = (192 + 140) / 4 * 1e6 * 2      # OutQ16 + wiring edges cliff write misses (x4 -> x1) + similar refetch reads
mt = [json.loads(l).get("max_top", 0) for l in open(f"{C}/out/exact/fk2-x1-all-unc.jsonl")]
mtd = [json.loads(l).get("max_top", 0) for l in open(f"{C}/out/exact/fk2-distinct-heldplusdev-unc.jsonl")]
L = []
L.append(f"x1 output bytes {n_x1/1e6:.1f} MB (TRAIN n {n_tr} x 2.0371)")
L.append(f"B1 working set per block (E0 TRAIN mean): front lists 765 + run records 510 + edges 317 + dfs2 arena (touched, "
         f"16 B x high-water: median {sorted(mt)[len(mt)//2]*16/1024:.0f}, max {max(mt)*16/1024:.0f} KiB) + dictionary 167 + pieces 103 "
         f"= 1,591 KiB peak (walk phase 1,129); DEV distinct 2,974 KiB (arena max {max(mtd)*16/1024:.0f} KiB); consumer phase 532 + 270 handed over")
L.append(f"s4: 1,591 KiB + 0.88 MiB = {1591 + 901:.0f} KiB > 2,048 KiB (distinct {2974 + 901} KiB); Open's per-block set ~1.43 MiB = 1,464 KiB, "
         f"so the new set is LARGER than the one it replaces: the removed share of the excess is 0 and no cliff miss is credited")
L.append(f"constructor LL(2 MiB) misses x1: reads {rd/1e6:.2f} M lines, writes {wr/1e6:.2f} M lines -> DRAM >= {dram/1e6:.0f} MB x1 = "
         f"{dram/n_x1:.2f} B/B added (lower bound: no output stream, one process)")
L.append(f"even crediting the removed OutQ16 + wiring-edge cliff traffic in full ({removed_credit_max/1e6:.0f} MB x1 = {removed_credit_max/n_x1:.2f} B/B, "
         f"which s4 forbids here), the net delta is >= +{(dram-removed_credit_max)/n_x1:.2f} B/B against the 4.121 B/B measured and the 3.39 B/B needed")
print("\n".join(L))
open(f"{C}/out/traffic.txt", "w").write("\n".join(L) + "\n")
