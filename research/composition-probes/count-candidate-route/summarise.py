"""Corpus sums and the frozen ratios from a blocks CSV (run1 lacks table_ns)."""
import csv, statistics as st, sys

rows = list(csv.DictReader(open(sys.argv[1])))
S = lambda k, rs: sum(int(r[k]) for r in rs)
for name, rs in [("all", rows), ("n>500000", [r for r in rows if int(r["n"]) > 500000])]:
    print(f"{name}: {len(rs)} blocks")
    print("  " + ", ".join(f"{k} {S(k, rs):,}" for k in
          ["n", "r", "cyclic_quarts", "candidates", "links", "psi_steps", "rank_queries",
           "counts", "nonunit", "count_sum", "extra_gaps", "out_len"]))
    u, w, ru, ix, se = (S(k, rs) for k in ["unrle_ns", "walk_ns", "runs_ns", "index_ns", "search_ns"])
    line = f"  ms: unrle {u/1e6:.3f}, walk {w/1e6:.1f}, runs {ru/1e6:.3f}, index {ix/1e6:.3f}, search {se/1e6:.3f}"
    line += f"; R1 {(ix+se)/u:.3f}, R2 {(ru+ix+se)/u:.3f}"
    if "table_ns" in rs[0]:
        t = S("table_ns", rs)
        per = [int(r["table_ns"]) / int(r["unrle_ns"]) for r in rs]
        line += f"; table {t/1e6:.3f}, R_T {t/u:.3f} (per block median {st.median(per):.3f}, max {max(per):.3f})"
    print(line)
