"""Aggregate ssd_counts.py output (+ census-text per-block z for the 233-block L2 table check).

usage: python3 ssd_agg.py counts8.jsonl > agg.out
"""
import glob
import json
import math
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
L2 = 256 * 1024

print("## Per block (oracle counts; walk law and Lemma S checked on every record)")
hdr = ("block split n r m z walk lemmaS tab12KiB asc/z succ_row<=4096 succ_idx<=64 succ_head "
       "zseg16 zseg96 zseg256 zf-z(ret96) zf-z(bucket) eff_idx96_8 eff_idx96_12 eff_open96_8 eff_open96_12 "
       "srcsame96_phr srcsame96_B sigma rle1split(bucket) rle1split(ret96)")
print(hdr)
for d in rows:
    s = d["segments"]
    zs = d["zseg"]
    print(d["block"], d["split"], d["n"], d["r"], d["m"], d["z"], d["walk_law"], d["lemma_s"],
          round(d["table_kib"]["12"]), f"{d['asc_runs_over_z']:.3f}", f"{d['succ_row_dist_le']['4096']:.3f}",
          f"{d['succ_idx_dist_le']['64']:.4f}", f"{d['succ_is_run_head']:.3f}",
          f"{zs['16']['over_z']:.2f}", f"{zs['96']['over_z']:.2f}", f"{zs['256']['over_z']:.2f}",
          s["ret96"]["z_forced_minus_z"], s["bucket"]["z_forced_minus_z"],
          f"{s['idx96']['lane_eff_8']:.2f}", f"{s['idx96']['lane_eff_12']:.2f}",
          f"{d['open_visits_lane_eff_ret96']['8']:.2f}", f"{d['open_visits_lane_eff_ret96']['12']:.2f}",
          f"{s['idx96']['copies_src_same_seg']:.3f}", f"{s['idx96']['copied_bytes_src_same_seg']:.3f}",
          d["sigma"], s["bucket"]["rle1_split"], s["ret96"]["rle1_split"])

def pooled(sel, label):
    if not sel:
        return
    n = sum(d["n"] for d in sel)
    r = sum(d["r"] for d in sel)
    m = sum(d["m"] for d in sel)
    z = sum(d["z"] for d in sel)
    asc = sum(d["asc_runs_row_order"] for d in sel)
    zs = {k: sum(d["zseg"][k]["z_seg"] for d in sel) for k in ("1", "16", "96", "256")}
    zf = {k: sum(d["segments"][k]["z_forced_minus_z"] for d in sel) for k in ("ret16", "ret96", "bucket")}
    an = {k: sum(d["segments"][k]["S"] for d in sel) for k in ("ret16", "ret96", "bucket")}
    head = sum(d["succ_is_run_head"] * (d["z"] - 1) for d in sel) / sum(d["z"] - 1 for d in sel)
    ret = sum(d["succ_is_retained"] * (d["z"] - 1) for d in sel) / sum(d["z"] - 1 for d in sel)
    le4096 = sum(d["succ_row_dist_le"]["4096"] * (d["z"] - 1) for d in sel) / sum(d["z"] - 1 for d in sel)
    le64i = sum(d["succ_idx_dist_le"]["64"] * (d["z"] - 1) for d in sel) / sum(d["z"] - 1 for d in sel)
    print(f"\n## Pooled {label} ({len(sel)} blocks: {' '.join(str(d['block']) for d in sel)})")
    print(f"n {n:,}  r {r:,}  m {m:,}  z {z:,}  n/z {n/z:.2f}  z/r {z/r:.4f}  m/z {m/z:.2f}")
    print(f"ascending runs of times in row order: {asc:,} = {asc/z:.4f} z (random permutation: 0.5 z)")
    print(f"successor row within 4096 rows: {le4096:.4f}; successor record index within 64: {le64i:.4f}")
    print(f"successor row is a run head: {head:.4f}; retained: {ret:.4f}")
    print("segment-local LZ77 (sources inside own segment): " + ", ".join(
        f"K={k}: {zs[k]:,} = {zs[k]/z:.3f} z" for k in ("1", "16", "96", "256")))
    print("forced cuts at anchors, global sources (z_forced - z <= #anchors): " + ", ".join(
        f"{k}: +{zf[k]} for {an[k]} anchors" for k in zf))
    for k in ("idx16", "idx96", "idx256", "idx1024", "ret96", "bucket", "p"):
        eff8 = sum(d["segments"][k]["lane_eff_8"] for d in sel) / len(sel)
        eff12 = sum(d["segments"][k]["lane_eff_12"] for d in sel) / len(sel)
        mx = max(d["segments"][k]["rec_max_over_mean"] for d in sel)
        same = sum(d["segments"][k]["copies_src_same_seg"] for d in sel) / len(sel)
        sameb = sum(d["segments"][k]["copied_bytes_src_same_seg"] for d in sel) / len(sel)
        print(f"  anchors {k:8s}: lane eff 8/12 = {eff8:.3f}/{eff12:.3f} (block mean); max seg/mean <= {mx:.1f}; "
              f"copies with source in own segment {same:.3f} ({sameb:.3f} of copied bytes)")
    o8 = sum(d["open_visits_lane_eff_ret96"]["8"] for d in sel) / len(sel)
    o12 = sum(d["open_visits_lane_eff_ret96"]["12"] for d in sel) / len(sel)
    print(f"  Open's own tour (visits) at 96 D-rank anchors: lane eff 8/12 = {o8:.3f}/{o12:.3f}")

pooled(rows, "all")
pooled([d for d in rows if d["split"] == "fit"], "fit")
pooled([d for d in rows if d["split"] == "held"], "held-out")

# 233-block record-table residency, from census-text per-block z (read-only)
zb = {}
for f in sorted(glob.glob("/home/user/mibz2/research/inversion-discovery/map/census-text/results/lz_corpus.[0-3].tsv")):
    lines = open(f).read().splitlines()
    head = lines[0].split("\t")
    iz = head.index("z")
    for ln in lines[1:]:
        c = ln.split("\t")
        zb[int(c[0])] = int(c[iz])
print(f"\n## 233-block record tables (census-text z per block; {len(zb)} blocks, z = {sum(zb.values()):,})")
for d in rows:
    assert zb[d["block"]] == d["z"], (d["block"], zb[d["block"]], d["z"])
print("cross-check: census-text z equals ssd_counts z on all 8 sample blocks")
zs = sorted(zb.values())
for w in (8, 12, 16):
    fit = [z for z in zs if z * w <= L2]
    print(f"{w:2d} B/record: {len(fit)}/{len(zs)} blocks fit 256 KiB; {sum(fit)/sum(zs):.3f} of records; "
          f"max table {max(zs)*w/1024:.0f} KiB")
print(f"z per block: min {zs[0]:,} median {zs[len(zs)//2]:,} max {zs[-1]:,}")
med = zs[len(zs) // 2]
print(f"bits per record at the median block: successor index log2 z_b = {math.log2(med):.2f}, "
      f"successor row log2 n_b = {math.log2(900000):.2f}, segment-local ordinal at K=96 log2(z_b/96) = "
      f"{math.log2(med/96):.2f}, global ordinal = {math.log2(med):.2f}")
