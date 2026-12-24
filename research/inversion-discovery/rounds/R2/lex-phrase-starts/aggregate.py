"""aggregate census JSON lines (all233.*.jsonl or census12.jsonl) -> totals and fit/held split"""
import glob
import json
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

files = sys.argv[1:] or sorted(glob.glob("all233.*.jsonl"))
rows = [json.loads(l) for f in files for l in open(f)]
fit, held = map(set, B.split())
BOOL = ["L4_lcp0_all_starts", "L5_tail_agrees", "L3_ok", "L3_whole_runs", "L6_ok", "head_start_source_is_tail"]
INT = ["n", "r", "v", "lcp0_rows", "transient_bytes", "transient_phrases", "L5_symdiff_rows", "starts_head",
       "starts_offset_gt0", "starts_offset_sum", "distinct_start_stretches", "start_stretch_d1",
       "sum_lcp_stretch_heads", "copies", "copy_head_starts", "distinct_tail_samples", "source_rows_distinct",
       "source_is_start", "source_stretch_has_start", "source_is_head", "source_offset_sum",
       "source_dist_prev_start_sum", "L3_heads", "L3_with_lam", "lam_eq_head_min", "L3_rmq_range_rows",
       "L3_runs_inside_ranges"]
B2 = ["B2_S", "B2_Ssrc", "B2_SuSsrc", "B2_H", "B2_HuSsrc", "B2_HuTails", "B2_HuTailsuS"]
print(f"blocks {len(rows)} (fit {sum(r['id'] in fit for r in rows)}, held {sum(r['id'] in held for r in rows)})")
print("laws hold on every block:", {k: all(r[k] for r in rows) for k in BOOL})
for name, sel in (("all", lambda r: True), ("fit", lambda r: r["id"] in fit), ("held", lambda r: r["id"] in held)):
    rs = [r for r in rows if sel(r)]
    if not rs:
        continue
    t = {k: sum(r[k] for r in rs) for k in INT}
    print(f"\n## {name}: {len(rs)} blocks")
    for k in INT:
        print(f"  {k:30s} {t[k]:>16,}")
    n, v, r = t["n"], t["v"], t["r"]
    print(f"  ratios: v/r {v / r:.4f}  n/v {n / v:.2f}  head starts {t['starts_head'] / v:.4f}"
          f"  start in d=1 stretch {t['start_stretch_d1'] / v:.4f}  distinct start stretches/v {t['distinct_start_stretches'] / v:.5f}")
    print(f"  sum lcp at start-stretch heads / n {t['sum_lcp_stretch_heads'] / n:.4f};"
          f"  sum start offsets / n {t['starts_offset_sum'] / n:.4f};  transient phrases/v {t['transient_phrases'] / v:.4f};"
          f"  L5 symdiff rows {t['L5_symdiff_rows']}")
    c = t["copies"]
    print(f"  copies {c:,}: head starts {t['copy_head_starts'] / c:.4f}; tail samples/r {t['distinct_tail_samples'] / r:.4f};"
          f" source is a start {t['source_is_start'] / c:.4f}; source stretch holds a start {t['source_stretch_has_start'] / c:.4f};"
          f" source row is a head {t['source_is_head'] / c:.4f}")
    print(f"  source offset in its stretch: mean {t['source_offset_sum'] / c:.1f} (sum/n {t['source_offset_sum'] / n:.3f});"
          f" source distance to previous phrase start: mean {t['source_dist_prev_start_sum'] / c:.1f}")
    print(f"  lam attained at a head row: {t['lam_eq_head_min'] / t['L3_with_lam']:.4f}"
          f" ({t['L3_with_lam'] - t['lam_eq_head_min']:,} counterexamples); RMQ range rows / n {t['L3_rmq_range_rows'] / n:.1f};"
          f" whole runs inside a range: mean {t['L3_runs_inside_ranges'] / t['L3_with_lam']:.1f}")
    for b2 in B2:
        s = {k: sum(r[b2][k] for r in rs) for k in ("S", "kS", "gap_rows", "floor_seal", "floor_seal_arena", "price_direct")}
        print(f"  {b2:13s} |R>=|{s['S']:>11,}  k {s['kS']:>11,}  floor_seal {s['floor_seal']:7.2f} ms"
              f"  +strip floor {s['floor_seal_arena']:7.2f}  direct prices {s['price_direct']:7.2f}")
