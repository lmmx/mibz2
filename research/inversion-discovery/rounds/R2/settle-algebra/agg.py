"""aggregate count.py JSONL: corpus totals per LAM threshold and granularity."""
import json
import sys

rows = [json.loads(l) for l in open(sys.argv[1])]
ids = [r["id"] for r in rows]
tot = lambda k: sum(r[k] for r in rows)
print(f"blocks {len(rows)}  crc_ok {sum(r['crc_ok'] for r in rows)}  verify_crc {sum(bool(r.get('verify_crc')) for r in rows)}")
n, N, m = tot("n"), tot("N"), tot("m")
print(f"n {n:,}  out_bytes N {N:,}  m {m:,}  frames {tot('frames'):,}  frame_extra {tot('frame_extra'):,}  tiles {tot('tiles'):,}  tiles_with_frame {tot('tiles_with_frame'):,}")
print(f"literal {tot('literal'):,}  inline {tot('inline'):,} ({tot('inline_bytes'):,} B)  long {tot('long'):,} ({tot('long_bytes'):,} B = {tot('long_bytes')/n:.4f} n)")
lh = {k: sum(r['long_hist'][k] for r in rows) for k in rows[0]['long_hist']}
lhb = {k: sum(r['long_hist_bytes'][k] for r in rows) for k in rows[0]['long_hist']}
print("long visits by length:", {k: f"{lh[k]:,} / {lhb[k]:,} B" for k in lh})
lams = sorted(int(k[3:]) for k in rows[0] if k.startswith("lam"))
for lam in lams:
    key = f"lam{lam}"
    g = lambda k: sum(r[key][k] for r in rows)
    print(f"\n== LAM {lam} (word > {lam} B is a term)")
    print(f"  long {g('long'):,} ({g('long_bytes'):,} B)  demoted non-inert {g('demoted_noninert'):,}  demoted frame-touch {g('demoted_frame'):,}")
    print(f"  kept {g('kept'):,} visits, {g('kept_bytes'):,} B = {g('kept_bytes')/N:.4f} N ; mean kept len {g('kept_bytes')/max(1,g('kept')):.1f}")
    print(f"  distinct kept words (per block, summed) {g('distinct'):,}, {g('distinct_bytes'):,} B = {g('distinct_bytes')/max(1,g('kept_bytes')):.4f} of kept bytes; visits per distinct {g('kept')/max(1,g('distinct')):.1f}")
    print(f"  kept->kept adjacent seams {g('kk_adjacent'):,}  gaps {g('gaps'):,}  gap bytes {g('gap_bytes'):,} (mean {g('gap_bytes')/max(1,g('gaps')):.1f})")
    gh = {k: sum(r[key]['gap_hist'][k] for r in rows) for k in rows[0][key]['gap_hist']}
    print("  gap length hist:", {k: f"{v:,}" for k, v in gh.items()})
    for gr in (8, 16, 32, 64):
        c, s, gc = g(f"chunks{gr}"), g(f"skip{gr}"), g(f"gapchunks{gr}")
        pc = g(f"partial{gr}") if f"partial{gr}" in rows[0][key] else -1
        sr = g(f"skipreg{gr}") if f"skipreg{gr}" in rows[0][key] else -1
        print(f"  g={gr:2d}: chunks {c:,}  aligned-skippable {s:,} ({s/c:.4f}; {s*gr/N:.4f} N bytes)  aligned-folded {c-s:,} (partial {pc:,})  per-region skippable {sr:,}  unaligned per-gap chunks {gc:,} ({gc*gr/N:.4f} N)")
