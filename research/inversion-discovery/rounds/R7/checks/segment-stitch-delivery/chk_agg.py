"""aggregate chk_counts.jsonl into the check's recount table.  usage: python3 chk_agg.py > chk_agg.out"""
import json
R = [json.loads(l) for l in open('chk_counts.jsonl')]
print("| block | split | n | r | z (= census-text) | Lemma S | succ row <= 4096 | asc/z | D-stitch exact (K96/K256 x 8/12 lanes) | eff K96 8/12 | eff K256 8/12 | copies src-in-seg: ct SRC / any source (bytes) | z_seg96/z |")
print("|---|---|---:|---:|---:|---|---:|---:|---|---|---|---|---:|")
for r in sorted(R, key=lambda r: r['block']):
    ds = [r[k] for k in ('dstitch_K96_L8', 'dstitch_K96_L12', 'dstitch_K256_L8', 'dstitch_K256_L12')]
    ex = all(d['accept'] and d['rebuilt_equals_T'] for d in ds)
    print(f"| {r['block']} | {r['split']} | {r['n']:,} | {r['r']:,} | {r['z']:,} ({'yes' if r['census_text_z'][0] == r['z'] else 'NO'}) | {r['lemma_s']} | {r['succ_row_le4096']:.4f} | {r['asc_runs_over_z']:.3f} | {'4/4 T byte-exact' if ex else 'FAIL'} | {ds[0]['lane_eff']:.3f} / {ds[1]['lane_eff']:.3f} | {ds[2]['lane_eff']:.3f} / {ds[3]['lane_eff']:.3f} | {r['K96_copies_ctsrc_same_seg']:.3f} / {r['K96_copies_anysrc_same_seg']:.3f} ({r['K96_copied_bytes_anysrc_same_seg']:.3f}) | {r['K96_zseg_over_z']:.3f} |")
z = sum(r['z'] for r in R)
cp = lambda k: sum(r[k] * r['z'] for r in R) / z
print(f"\npooled (z = {z:,}): z_seg96/z {sum(r['K96_zseg'] for r in R) / z:.3f}; succ<=4096 {cp('succ_row_le4096'):.4f}; asc/z {cp('asc_runs_over_z'):.4f}; "
      f"ct-SRC same seg {cp('K96_copies_ctsrc_same_seg'):.3f}; any-source same seg {cp('K96_copies_anysrc_same_seg'):.3f}")
for k in ('dstitch_K96_L8', 'dstitch_K96_L12', 'dstitch_K256_L8', 'dstitch_K256_L12'):
    print(k, 'block-mean lane eff %.3f' % (sum(r[k]['lane_eff'] for r in R) / len(R)))
