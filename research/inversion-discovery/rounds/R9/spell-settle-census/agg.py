"""Aggregate census8.jsonl: totals, ratios per visit / per long visit, fit vs held-out halves.
usage: python3 agg.py census8.jsonl
"""
import json
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

rows = [json.loads(x) for x in open(sys.argv[1])]
fit, held = B.split()
fit = set(fit)


def tot(rs):
    t = {}
    for r in rs:
        for k, v in r.items():
            if k in ("id", "secs", "crc_ok", "ref_ok"):
                continue
            if isinstance(v, dict):
                d = t.setdefault(k, {})
                for kk, vv in v.items():
                    d[kk] = d.get(kk, 0) + vv
            elif isinstance(v, float):
                pass
            elif k == "long_max_len":
                t[k] = max(t.get(k, 0), v)
            else:
                t[k] = t.get(k, 0) + v
    return t


def show(name, rs):
    t = tot(rs)
    m, lv = t["m"], t["visits_long"]
    P = print
    P(f"== {name}: {len(rs)} blocks {[r['id'] for r in rs]}")
    P(f"checks: crc_ok {sum(r['crc_ok'] for r in rs)}/{len(rs)}; block-costs columns equal "
      f"{sum(all(r['ref_ok'].values()) for r in rs)}/{len(rs)}")
    P(f"n {t['n']:,}  N {t['N']:,}  m {m:,}  n/m {t['n'] / m:.3f}  N/m {t['N'] / m:.3f}  RLE1 frames {t['rle1_frames']}")
    for c in ("literal", "inline", "long"):
        P(f"  {c:7s} visits {t['visits_' + c]:>9,} ({t['visits_' + c] / m:.4f} m)  bytes {t['bytes_' + c]:>10,} "
          f"({t['bytes_' + c] / t['n']:.4f} n)  bands {t['bands_' + c]:,}")
    P(f"long: bands {t['long_bands']:,}; Open dictionary entries {t['dict_entries']:,}; distinct words "
      f"{t['distinct_long_words']:,}; dict bytes {t['dict_bytes']:,} ({t['dict_bytes'] / len(rs) / 1024:.1f} KiB/block)")
    P(f"  long visits per long band {lv / t['long_bands']:.2f}; per dictionary entry {lv / t['dict_entries']:.2f}; "
      f"long bytes per dict byte {t['bytes_long'] / t['dict_bytes']:.1f}")
    P(f"  long-band width hist {t['long_band_width_hist']}; visits in width-1 long bands {t['long_visits_in_width1_bands']:,}")
    P(f"  entries visited once {t['long_entries_visited_once']:,}; entries for 50%/90% of long visits "
      f"{t['entries_for_50pct_long_visits']:,}/{t['entries_for_90pct_long_visits']:,}")
    P(f"  tour-order repeats: same code as previous LONG visit {t['long_adjacent_same_code']:,} "
      f"({t['long_adjacent_same_code'] / lv:.4f}); back-to-back same code {t['long_back_to_back_same_code']:,}; "
      f"within last K LONG visits {{K: share}} " + str({k: round(v / lv, 4) for k, v in t['long_repeat_within_last_K_long'].items()}))
    P(f"  LRU source reuse within bytes {{cap: share of long visits}} " + str({k: round(v / lv, 4) for k, v in t['long_lru_hits_within_bytes'].items()})
      + f"; first use (cold) {t['long_cold_first_use'] / lv:.4f}")
    P(f"  LONG runs {t['long_runs']:,} (mean {lv / t['long_runs']:.3f}); hist {t['long_run_len_hist']}")
    P(f"  LONG/short transitions {t['long_transitions']:,} = {t['long_transitions'] / lv:.3f} per long visit, "
      f"{t['long_transitions'] / m:.4f} per visit")
    P(f"  len<=64 {t['long_le64'] / lv:.4f} of long; flips {t['long_le64_flips'] / lv:.3f}/long; >64 trip changes "
      f"{t['long_gt64_trip_changes'] / lv:.3f}/long; loop trips {t['long_gt64_trips_total']:,}")
    P(f"  length hist {t['long_len_hist']}")
    P(f"  length hist bytes {t['long_len_hist_bytes']}")
    for k in ("pred_bimodal", "pred_gshare12", "pred_deferred_bimodal", "pred_deferred_gshare12", "pred_sorted_gshare12"):
        d = t[k]
        s = sum(d.values())
        P(f"  {k:24s} {d}  total {s:,} = {s / lv:.3f} per long visit")
    P(f"  sorted key groups {t['sorted_key_groups']:,} ({lv / t['sorted_key_groups']:.2f} long visits/group); pages with LONG {t['long_pages_with_long']:,}")
    P(f"literal streaks {t['lit_streaks']:,} (mean {t['visits_literal'] / t['lit_streaks']:.2f})")
    for G in (4, 8, 16, 32):
        P(f"  G={G:2d}: greedy pack {t[f'pack{G}_greedy']:>9,} ({t[f'pack{G}_greedy'] / m:.4f} m) in {t[f'streaks_ge{G}']:,} streaks; "
          f"grid all-literal blocks {t[f'grid{G}_all_literal']:,} = {G * t[f'grid{G}_all_literal'] / m:.4f} m of visits; "
          f"grid transitions {t[f'grid{G}_transitions']:,}; gshare12 mispredicts {t[f'grid{G}_branch_mis_gshare12']:,}")
    P(f"same code adjacent (any class) {t['same_code_adjacent']:,} ({t['same_code_adjacent'] / m:.4f})")
    P(f"stores: shipped kernel {t['stores_shipped']:,} ({t['stores_shipped'] / m:.3f}/visit); floor ceil(n/32) "
      f"{t['stores_floor_32B']:,} ({t['stores_floor_32B'] / m:.3f}/visit)")
    return t


T8 = show("all 8", rows)
show("fit half", [r for r in rows if r["id"] in fit])
show("held-out half", [r for r in rows if r["id"] not in fit])
json.dump(T8, open(sys.argv[1].replace(".jsonl", "_totals.json"), "w"), indent=1)
