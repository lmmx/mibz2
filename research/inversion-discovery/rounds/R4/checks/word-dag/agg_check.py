#!/usr/bin/env python3
"""Pool the checker's fresh-block recounts (fresh8a/b.jsonl) and compare x1 projections with the inventor's 16 blocks.

x1 anchors (exact, 233 blocks): Open steps 2,668,970, bands 827,858, strips 755,021 (prices.md s1; R2 all233).
Writes agg_check.json and prints a table (-> agg_check.txt)."""
import json
import statistics as Sx
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

X1 = dict(open_steps=2668970, bands=827858, n_strips=755021, lit=458991)
mine = [json.loads(l) for f in ("fresh8a.jsonl", "fresh8b.jsonl") for l in open(f)]
inv = [json.loads(l) for f in ("../../word-dag/fresh8.jsonl", "../../word-dag/fresh8b.jsonl") for l in open(f)]
fit, held = B.split()
print("checker blocks:", [d["id"] for d in mine])
print("  held-out:", [d["id"] for d in mine if d["id"] in set(held)], " fit:", [d["id"] for d in mine if d["id"] in set(fit)])
inv_ids = set(d["id"] for d in inv) | {47, 54, 303}
print("  overlap with inventor's blocks:", sorted(set(d["id"] for d in mine) & inv_ids))
flags = ["bands_eq_open", "ok_words_first_last", "ok_decode", "ok_crc", "floor_width_eq_thick", "lane_balance_ok",
         "nonliteral_bands_eq"]
print("all exactness flags true on all checker blocks:", all(all(d[f] for f in flags) for d in mine))
print("fn-chain cycles on valid blocks:", sum(d["fn_cycle_strips"] for d in mine), " max span:",
      max(d["span_max_search"] for d in mine), " span>256 searches:", sum(d["span_gt256"] for d in mine),
      " max level:", max(d["max_level"] for d in mine))

# map inventor field names to mine
inv_map = dict(walk_searches="fwd_walk_searches", jumps="fwd_jumps", lane_exits="lane_band_exits",
               walk_splits="fwd_walk_multi", split_overlaps="fwd_walk_overlaps_multi", lane_starts="lane_starts",
               bands_literal="bands_literal", span_gt16="fwd_span_gt16", fn_strips="strips_nested_fwd",
               chain_sum="fwd_chain_len_sum", cutlist_entries="fwd_cutlist_entries", pieces="fwd_pieces",
               floors="fwd_floors", open_steps="open_steps", bands="bands", n_strips="n_strips",
               rblock_overlaps="fwd_rblock_overlaps", split_root_bands="scalar_root_overlaps")


def tot(rows, k, mp=None):
    return sum(d[mp[k] if mp else k] for d in rows)


out = {}
print("\nquantity            checker16 total   x1 via steps   x1 via bands   x1 via strips | inventor16 x1 (steps anchor)")
for k, anc in [("walk_searches", "open_steps"), ("jumps", "open_steps"), ("lane_exits", "bands"),
               ("walk_splits", "bands"), ("split_overlaps", "bands"), ("lane_starts", "bands"),
               ("span_gt16", "open_steps"), ("fn_strips", "n_strips"), ("chain_sum", "n_strips"),
               ("cutlist_entries", "n_strips"), ("pieces", "open_steps"), ("rblock_overlaps", "bands"),
               ("split_root_bands", "bands"), ("bands_literal", "bands")]:
    t = tot(mine, k)
    v = {a: t / tot(mine, a) * X1[a] for a in ("open_steps", "bands", "n_strips")}
    vi = tot(inv, k, inv_map) / tot(inv, anc, inv_map) * X1[anc]
    out[k] = dict(total=t, x1_steps=v["open_steps"], x1_bands=v["bands"], x1_strips=v["n_strips"], inv_x1=vi,
                  pooled32=(t + tot(inv, k, inv_map)) / (tot(mine, anc) + tot(inv, anc, inv_map)) * X1[anc])
    print(f"{k:18s} {t:>12,}  {v['open_steps']:>13,.0f}  {v['bands']:>13,.0f}  {v['n_strips']:>13,.0f} | "
          f"{vi:>12,.0f}   pooled-32 ({anc}) {out[k]['pooled32']:>12,.0f}")
ex = out["lane_exits"]["pooled32"] + out["walk_splits"]["pooled32"]
print(f"\nscalar exits x1 (pooled 32, bands anchor): {ex:,.0f} = {ex / X1['bands']:.3f} per band")
print(f"walk searches / Open steps: checker16 {tot(mine, 'walk_searches') / tot(mine, 'open_steps'):.4f}, "
      f"inventor16 {tot(inv, 'walk_searches', inv_map) / tot(inv, 'open_steps', inv_map):.4f}")
print(f"literal bands / bands: checker16 {tot(mine, 'bands_literal') / tot(mine, 'bands'):.4f} (x1 exact {X1['lit'] / X1['bands']:.4f})")


def rng(name, f, rows):
    v = [f(d) for d in rows]
    print(f"  {name:36s} min {min(v):.3f}  median {Sx.median(v):.3f}  max {max(v):.3f}")


print("\nper-block spread, checker16:")
rng("walk searches / Open steps", lambda d: d["walk_searches"] / d["open_steps"], mine)
rng("scalar exits / band", lambda d: (d["lane_exits"] + d["walk_splits"]) / d["bands"], mine)
rng("largest subtree share of searches", lambda d: d["subtree_max_share"], mine)
rng("16-lane greedy efficiency", lambda d: d["drain_eff_K16"], mine)
rng("8-lane greedy efficiency", lambda d: d["drain_eff_K8"], mine)
rng("working set KiB (model)", lambda d: d["ws_bytes"] / 1024, mine)
tail16 = sum(d["drain_tail_K16"] for d in mine)
tail8 = sum(d["drain_tail_K8"] for d in mine)
ws_ = tot(mine, "walk_searches")
print(f"\ndrain tail (events the longest lane runs beyond the mean), checker16: K16 {tail16:,} = {tail16 / ws_:.3f} of "
      f"searches; K8 {tail8:,} = {tail8 / ws_:.3f}")
out["drain_tail_frac_K16"] = tail16 / ws_
out["drain_tail_frac_K8"] = tail8 / ws_
out["ws_over_256KiB_blocks"] = [d["id"] for d in mine if d["ws_bytes"] > 256 * 1024]
print("blocks with modelled working set > 256 KiB:", out["ws_over_256KiB_blocks"])
json.dump(out, open("agg_check.json", "w"), indent=1)
