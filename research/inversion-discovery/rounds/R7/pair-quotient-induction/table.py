"""Markdown tables for the R7 report from pq.py JSON lines."""
import json
import sys

rows = []
for f in sys.argv[1:]:
    tag = "edge" if "edge" in f else None
    for l in open(f):
        d = json.loads(l)
        rows.append((d, tag))
FIT = set([1, 2, 3, 5, 7, 9, 11, 12, 13, 15, 17, 19, 20, 22, 24, 26, 27, 29, 30, 32, 34, 35, 38, 40, 41, 43, 45, 47, 49, 51, 52, 53, 54, 56, 57, 59, 61, 63, 65, 67, 69, 71, 73, 75, 77, 79, 81, 83, 85, 87, 89, 91, 93, 95, 97, 99, 101, 103, 106, 108, 110, 112, 114, 116, 118, 120, 122, 124, 126, 128, 130, 132, 134, 136, 137, 139, 141, 143, 145, 147, 148, 150, 153, 155, 157, 158, 159, 160, 162, 164, 165, 166, 168, 170, 171, 173, 176, 178, 180, 182, 184, 186, 188, 190, 192, 194, 196, 198, 200, 202, 204, 206, 208, 210, 212, 214, 216])
print("| block | split | m | init nodes | Open steps | d_SS | gap new | SS dup | gap dup | steps/d_SS | x2 trace | T0 interrupted | Allsup-phase interrupted | singletons | violated cells | refined nodes | refined steps | ratio | sgl-only steps | ratio | refined bands / Open | exact | positions superset |")
print("|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|---|---|")
for d, tag in rows:
    o, h, r, s = d["open"], d["heur"], d["heur"]["refined"], d["heur"]["refined_singletons_only"]
    split = ("fit" if d["id"] in FIT else "held-out") + (" (edge)" if tag else "")
    print(f'| {d["id"]} | {split} | {d["m"]:,} | {d["init_nodes"]:,} | {o["steps"]:,} | {o["dSS"]:,} | {o["gap_new"]:,} | '
          f'{o["ss_dup"]:,} | {o["gap_dup"]:,} | {o["steps"]/o["dSS"]:.3f} | '
          f'{"same" if d["scale2"]["trace_identical"] and d["scale2"]["final_widths_doubled"] else "DIFF"} | '
          f'{d["T0"]["interrupted"]/d["T0"]["pairs"]:.3f} | {h["interrupted"]/h["pairs"]:.4f} | {h["singletons"]:,} | '
          f'{h["violated"]:,}/{h["constraints"]:,} | {r["nodes"]:,} | {r["steps"]:,} | {r["steps"]/o["steps"]:.3f} | '
          f'{s["steps"]:,} | {s["steps"]/o["steps"]:.3f} | {r["bands"]:,} / {o["bands"]:,} | '
          f'{"yes" if h["refined_map_equal_open"] and s["map_equal_open"] else "NO"} | '
          f'{"yes" if h["refined_positions_superset"] and s["positions_superset"] else "NO"} |')
