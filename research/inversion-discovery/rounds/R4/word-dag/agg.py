#!/usr/bin/env python3
"""Aggregate wdag.py rows: per-set totals, ratios, and x1 projections anchored on R2's exact x1 counts."""
import json
import sys

R2X1 = dict(pieces=9767342, floors=9249406, bwd_events=6040140, band_floors=11244755, band_word_bytes=12072613,
            open_steps=2668970, bands=827858, n_strips=755021, roots=517936, n_rblocks=544612)
files = sys.argv[1:] or ["fresh8.jsonl", "fresh8b.jsonl"]
rows = []
for f in files:
    rows += [json.loads(l) for l in open(f)]
keys = ["open_steps", "band_floors", "band_word_bytes", "bands", "n_strips", "n_rblocks", "roots",
        "pieces", "floors", "unary_pieces", "multi_pieces", "tower_compacted", "bwd_events", "bwd_searches",
        "bwd_jumps", "bwd_log16", "bwd_log2",
        "content_nodes", "content_compacted", "content_intervals", "content_intervals_I", "piece_intervals_I",
        "fwd_pieces", "fwd_floors", "fwd_unary", "fwd_multi", "fwd_events", "fwd_searches", "fwd_jumps",
        "fwd_log16", "fwd_log2", "fwd_rblock_overlaps", "fwd_sync_intervals", "fwd_content_nodes",
        "unshared_pieces", "unshared_steps", "unshared_events", "unshared_searches",
        "strips_nested_fwd", "strips_nested_fwd_root", "strips_nested_bwd", "fwd_cutlist_entries",
        "bwd_cutlist_entries", "distinct_words", "distinct_word_bytes", "suffix_maximal_bytes",
        "distinct_long_bytes", "open_put_bytes", "open_puts", "sa_rows_total", "z_rows_total", "sa_exact_nodes",
        "sa_nodes", "max_depth", "fwd_overlaps_multi", "fwd_chain_len_sum", "fwd_chain_len_max", "fwd_chain_len_le16",
        "fwd_chain_len_le32", "unary_pieces", "fwd_walk_searches", "fwd_span_gt16", "fwd_walk_multi",
        "fwd_walk_overlaps_multi", "lane_starts", "lane_band_exits", "scalar_root_overlaps", "bands_literal"]
print("blocks:", [d["id"] for d in rows])
flags = all(d["fwd_eq_bwd_bands"] and d["bands_eq_open"] and d["content_eq_word_partition"] and d.get("fwd_ok_map", False)
            and d.get("fwd_ok_len", False) and d.get("fwd_ok_tile", False) for d in rows)
print("exact flags (fwd bands == bwd bands, bands == Open count, content partition == word partition):", flags)
tot = {}
for k in keys:
    v = [d[k] for d in rows if k in d]
    tot[k] = sum(v) if k not in ("max_depth", "fwd_chain_len_max") else max(v)
    n_ = len(v)
    print(f"{k:28s} {tot[k]:>12,}  (blocks {n_})")
den = tot["band_floors"]
print("\nratios")
for a, b_ in [("pieces", "band_floors"), ("fwd_pieces", "band_floors"), ("fwd_floors", "band_floors"),
              ("fwd_pieces", "pieces"), ("fwd_events", "bwd_events"), ("fwd_events", "unshared_events"),
              ("unshared_events", "band_floors"), ("fwd_events", "band_floors"), ("fwd_events", "open_steps"),
              ("fwd_pieces", "open_steps"), ("bwd_events", "open_steps"), ("content_nodes", "band_floors"),
              ("fwd_content_nodes", "band_floors"), ("content_intervals", "pieces"), ("content_intervals_I", "pieces"),
              ("fwd_sync_intervals", "fwd_floors"), ("content_compacted", "content_nodes"),
              ("tower_compacted", "pieces"), ("fwd_searches", "fwd_events"), ("fwd_multi", "fwd_pieces"),
              ("sa_rows_total", "z_rows_total"), ("sa_exact_nodes", "sa_nodes"), ("suffix_maximal_bytes", "distinct_word_bytes")]:
    if tot.get(b_):
        print(f"{a:22s}/{b_:18s} {tot[a] / tot[b_]:.4f}")
# x1 projections: scale each quantity by the anchor that defines it best
print("\nx1 projections (anchor: R2 exact x1 of the named quantity on the same blocks)")
proj = {}
for k, anchor in [("fwd_pieces", "pieces"), ("fwd_floors", "floors"), ("fwd_events", "bwd_events"),
                  ("fwd_searches", "bwd_events"), ("fwd_jumps", "bwd_events"), ("fwd_multi", "pieces"),
                  ("fwd_log16", "bwd_events"), ("unshared_events", "band_floors"), ("content_nodes", "band_floors"),
                  ("fwd_content_nodes", "band_floors"), ("content_compacted", "bands"), ("fwd_rblock_overlaps", "n_rblocks"),
                  ("fwd_sync_intervals", "floors"), ("fwd_cutlist_entries", "n_strips"), ("strips_nested_fwd", "n_strips"),
                  ("distinct_word_bytes", "band_word_bytes"), ("suffix_maximal_bytes", "band_word_bytes"),
                  ("content_intervals", "pieces"), ("fwd_overlaps_multi", "pieces"), ("fwd_chain_len_sum", "n_strips"),
                  ("fwd_walk_searches", "open_steps"), ("fwd_span_gt16", "open_steps"), ("fwd_walk_multi", "bands"),
                  ("fwd_walk_overlaps_multi", "bands"), ("lane_starts", "bands"), ("lane_band_exits", "bands"),
                  ("scalar_root_overlaps", "bands")]:
    v = tot[k] / tot[anchor] * R2X1[anchor]
    proj[k] = v
    print(f"{k:24s} ~ {v:>14,.0f}   ({tot[k]:,} x {R2X1[anchor]:,}/{tot[anchor]:,})")
proj["fwd_split_children"] = proj["fwd_overlaps_multi"] - proj["fwd_multi"]
print(f"{'fwd_split_children':24s} ~ {proj['fwd_split_children']:>14,.0f}   (overlaps in multi-overlap pieces - multi pieces)")
proj["overlay_pieces"] = proj["fwd_rblock_overlaps"] + proj["strips_nested_fwd"] + proj["fwd_cutlist_entries"]
print(f"{'overlay_pieces':24s} ~ {proj['overlay_pieces']:>14,.0f}   (R-block x F-segment + fn strips + non-fn cut entries)")
out = sys.argv[0].replace("agg.py", "agg.json") if len(sys.argv) > 1 else "agg.json"
json.dump(dict(blocks=[d["id"] for d in rows], totals=tot, x1=proj), open("agg.json", "w"), indent=1)
