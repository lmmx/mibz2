"""Aggregate out/anatomy-*.tsv into the invariant table (sums over blocks; shares of thin/retained rows)."""
import csv, sys
for f in ["out/anatomy-x1-train.tsv", "out/anatomy-distinct-dev.tsv"]:
    rows = list(csv.DictReader(open(f), delimiter="\t"))
    S = lambda k: sum(int(r[k]) for r in rows)
    m, thinrows = S("m"), S("m") - len(rows)   # thin rows = m minus the primary row per block
    print(f"== {f}: blocks {len(rows)} n {S('n')} r {S('r')} thin_runs {S('thin_runs')} strips {S('strips')} m {m}")
    print(f"   n/m {S('n')/m:.3f}  r/n {S('r')/S('n'):.4f}  rows/thin run {thinrows/S('thin_runs'):.3f}")
    print("   retained rows by run width: " + ", ".join(f"{k} {S(k)/m:.3f}" for k in ["w1", "w2", "w3_4", "w5_8", "w9_16"]))
    print("   thin rows with head lcp <=2 / <=4 / <=8: " + " / ".join(f"{S(k)/thinrows:.3f}" for k in ["lcp_head_le2", "lcp_head_le4", "lcp_head_le8"]),
          " median of block medians", sorted(int(r['lcp_head_p50']) for r in rows)[len(rows)//2])
    print("   thin rows by MTF rank of the run byte: " + ", ".join(f"{k} {S(k)/thinrows:.3f}" for k in ["rk1_rows", "rk2_rows", "rk3_rows", "rk4p_rows"]))
    print("   thin rows in >=17-row windows with <=2 / <=3 bytes: " + f"{S('win2_rows')/thinrows:.3f} / {S('win3_rows')/thinrows:.3f}")
    print(f"   thin rows in exactly periodic run patterns (q<=4, >=3 periods): {S('periodic_rows')/thinrows:.4f}; spanning >=17 rows {S('periodic17_rows')/thinrows:.4f}")
    print(f"   perforated-strip convertible rows (H=1): {S('perf1_rows')/thinrows:.4f} ({S('perf1_rows')} rows, {S('perf1_runs')} runs, {S('perf1_rows')/max(S('perf1_runs'),1):.2f} rows/run)")
    print(f"   thin rows in recurring L windows k=8 / k=16: {S('rec8_rows')/thinrows:.3f} / {S('rec16_rows')/thinrows:.3f}")
