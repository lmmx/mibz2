#!/usr/bin/env python3
"""Aggregate the corpus passes into the markdown tables embedded in census-text.md:
results/corpus_tables.md (from corpus_cheap.tsv), results/lz_corpus_totals.md (lz_corpus.[0-3].tsv),
results/lz_long_totals.md (lz_long.[0-3].tsv). usage: python3 aggregate.py"""
import contextlib
import csv
import glob
import io
import pathlib
import sys

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
RES = HERE / "results"
sys.path.insert(0, str(HERE.parents[1] / "tools"))
import blocks as B  # noqa: E402


def load(pat):
    rows = []
    for f in sorted(glob.glob(str(RES / pat))):
        rows += list(csv.DictReader(open(f), delimiter="\t"))
    return rows


def corpus_tables():
    rows = load("corpus_cheap.tsv")
    T = lambda k: sum(int(r[k]) for r in rows)  # noqa: E731
    n = T("n"); r = T("r")
    WN = ["w1", "w2", "w3_4", "w5_8", "w9_16", "w17_64", "w65_255", "w256p"]
    print("| L-run width | runs | % runs | rows (= text positions) | % n |")
    print("|---|---:|---:|---:|---:|")
    for nm in WN:
        print(f"| {nm[1:].replace('_', '-').replace('p', '+')} | {T('runs_' + nm):,} | {100 * T('runs_' + nm) / r:.2f} | {T('rows_' + nm):,} | {100 * T('rows_' + nm) / n:.2f} |")
    thin_runs = sum(T("runs_" + x) for x in WN[:5]); thin_rows = sum(T("rows_" + x) for x in WN[:5])
    print(f"| **1** | {T('runs_w1'):,} | {100 * T('runs_w1') / r:.2f} | {T('rows_w1'):,} | {100 * T('rows_w1') / n:.2f} |")
    print(f"| **2-16** | {thin_runs - T('runs_w1'):,} | {100 * (thin_runs - T('runs_w1')) / r:.2f} | {thin_rows - T('rows_w1'):,} | {100 * (thin_rows - T('rows_w1')) / n:.2f} |")
    print(f"| **>16** | {r - thin_runs:,} | {100 * (r - thin_runs) / r:.2f} | {n - thin_rows:,} | {100 * (n - thin_rows) / n:.2f} |")
    LN = ["l0", "l1_3", "l4_7", "l8_15", "l16_31", "l32_63", "l64_127", "l128_255", "l256_1023", "l1024p"]
    lab = ["0", "1-3", "4-7", "8-15", "16-31", "32-63", "64-127", "128-255", "256-1023", ">=1024"]
    ic = T("irr_count"); isum = T("irr_sum")
    print("\n| lcp value | all rows: count | % rows | irreducible (run-head rows k>=1): count | % of irr | irr sum | % of irr sum |")
    print("|---|---:|---:|---:|---:|---:|---:|")
    for nm, lb in zip(LN, lab):
        print(f"| {lb} | {T(nm):,} | {100 * T(nm) / n:.2f} | {T('irr_' + nm):,} | {100 * T('irr_' + nm) / ic:.2f} | {T('irrsum_' + nm):,} | {100 * T('irrsum_' + nm) / isum:.2f} |")
    print(f"| total | {n:,} | 100 | {ic:,} | 100 | {isum:,} | 100 |")
    print(f"\nlcp sum {T('lcp_sum'):,} (mean {T('lcp_sum') / n:.1f}/row); irreducible sum {isum:,} = {isum / n:.3f} n, mean {isum / ic:.2f}; "
          f"thin-run heads {T('irr_thin_count'):,} ({100 * T('irr_thin_count') / ic:.1f}% of heads) carry {T('irr_thin_sum'):,} ({100 * T('irr_thin_sum') / isum:.1f}%); "
          f"thick-run heads {ic - T('irr_thin_count'):,} carry {isum - T('irr_thin_sum'):,} (mean {(isum - T('irr_thin_sum')) / (ic - T('irr_thin_count')):.1f})")
    print("\n| Phi-phrase length | phrases | % of r | bytes | % n |")
    print("|---|---:|---:|---:|---:|")
    e1 = T("phi_count_eq1"); c27 = T("phi_count_2_7"); b27 = T("phi_bytes_2_7")
    print(f"| 1 | {e1:,} | {100 * e1 / r:.2f} | {e1:,} | {100 * e1 / n:.2f} |")
    print(f"| 2-7 | {c27:,} | {100 * c27 / r:.2f} | {b27:,} | {100 * b27 / n:.2f} |")
    for x in (8, 16, 64, 256):
        c, b = T(f"phi_count_ge{x}"), T(f"phi_bytes_ge{x}")
        print(f"| >= {x} | {c:,} | {100 * c / r:.2f} | {b:,} | {100 * b / n:.2f} |")
    same = all(x["phi_sumsq"] == x["phit_sumsq"] and x["phi_max"] == x["phit_max"] for x in rows)
    print(f"\nPhi: r = {r:,} phrases, mean {n / r:.2f} B, length-weighted mean {T('phi_sumsq') / n:.1f} B; head-cut and tail-cut multisets identical on all 233 blocks: {same}")


def lz_corpus_totals():
    rows = load("lz_corpus.[0-3].tsv")
    assert len(rows) == 233 and len({r["id"] for r in rows}) == 233
    fit, held = B.split()
    tot = lambda rs, k: sum(int(r[k]) for r in rs)  # noqa: E731
    print("| set | blocks | n | r | m | z | n/z | v | n/v | v/z | r/z | m/z | literals | copies rd=1 (% phr / % bytes) | rd<=4 | cut on retained | cut on run head | cut on width-1 | cut in thick interior | lex cut retained / run head | LZ bytes in phrases>=64 | LZ lw-mean | RLE1 | RLE1 split by LZ cut |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for name, ids in (("all", None), ("fit", set(fit)), ("held", set(held))):
        rs = [r for r in rows if ids is None or int(r["id"]) in ids]
        n, rr, m, z, v = (tot(rs, k) for k in ("n", "r", "m", "z", "v"))
        cp = tot(rs, "copies"); cb = n - tot(rs, "literals")
        cuts = z - len(rs); lcuts = v - len(rs)
        print(f"| {name} | {len(rs)} | {n:,} | {rr:,} | {m:,} | {z:,} | {n / z:.2f} | {v:,} | {n / v:.2f} | {v / z:.4f} | {rr / z:.3f} | {m / z:.2f} | {tot(rs, 'literals'):,} | "
              f"{100 * tot(rs, 'rd1_phr') / cp:.1f} / {100 * tot(rs, 'rd1_bytes') / cb:.1f} | {100 * tot(rs, 'rd_le4_phr') / cp:.1f} / {100 * tot(rs, 'rd_le4_bytes') / cb:.1f} | "
              f"{100 * tot(rs, 'cut_retained') / cuts:.2f} | {100 * tot(rs, 'cut_run_head') / cuts:.2f} | {100 * tot(rs, 'cut_width1') / cuts:.2f} | {100 * tot(rs, 'cut_thick_interior') / cuts:.2f} | "
              f"{100 * tot(rs, 'lex_cut_retained') / lcuts:.2f} / {100 * tot(rs, 'lex_cut_run_head') / lcuts:.2f} | {100 * tot(rs, 'lz_bytes_ge64') / n:.1f} | {tot(rs, 'lz_sumsq') / n:.0f} | {tot(rs, 'rle1'):,} | {tot(rs, 'rle1_split_lz'):,} |")
    zs = np.array([int(r["n"]) / int(r["z"]) for r in rows])
    print(f"\nper-block n/z: min {zs.min():.2f}, p10 {np.percentile(zs, 10):.2f}, median {np.median(zs):.2f}, p90 {np.percentile(zs, 90):.2f}, max {zs.max():.2f}")
    mz = np.array([int(r["m"]) / int(r["z"]) for r in rows]); print(f"per-block m/z: min {mz.min():.2f}, median {np.median(mz):.2f}, max {mz.max():.2f}")
    rz = np.array([int(r["r"]) / int(r["z"]) for r in rows]); print(f"per-block r/z: min {rz.min():.2f}, median {np.median(rz):.2f}, max {rz.max():.2f}")
    Z = np.array([int(r["z"]) for r in rows]); Rr = np.array([int(r["r"]) for r in rows]); Mm = np.array([int(r["m"]) for r in rows])
    print(f"corr(z, r) = {np.corrcoef(Z, Rr)[0, 1]:.4f}; corr(z, m) = {np.corrcoef(Z, Mm)[0, 1]:.4f}; least squares z ~ a*r: a = {(Z @ Rr) / (Rr @ Rr):.4f}; z ~ a*m: a = {(Z @ Mm) / (Mm @ Mm):.4f}")


def lz_long_totals():
    rows = load("lz_long.[0-3].tsv")
    assert len(rows) == 233
    T = lambda k: sum(int(r[k]) for r in rows)  # noqa: E731
    n, m, z, LS = T("n"), T("m"), T("z"), T("ls")
    print(f"Corpus (233 blocks): n {n:,}, m {m:,}, z {z:,}, Open long spells (return words > 16 B) {LS:,}. Greedy LZ77 phrases by length threshold;")
    print("visits = Open retained times in [t, t+l); ends = row isa[(t+l) mod n] (includes each block's final wrap to the primary row).\n")
    print("| length >= | phrases | % of z | bytes % n | mean length | n per phrase | Open visits inside, % of m | long spells inside, % | end on retained row % | end on run head % | end in thick interior % | source rank distance 1 % |")
    print("|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for x in (1, 8, 16, 32, 64, 128, 256, 1024):
        c = T(f"cnt{x}"); b = T(f"byt{x}"); v = T(f"vis{x}")
        print(f"| {x} | {c:,} | {100 * c / z:.2f} | {100 * b / n:.2f} | {b / c:.1f} | {n / c:.1f} | {100 * v / m:.2f} | {100 * T(f'lsv{x}') / LS:.2f} | {100 * T(f'ret{x}') / c:.1f} | {100 * T(f'hd{x}') / c:.1f} | {100 * T(f'thi{x}') / c:.1f} | {100 * T(f'rd1{x}') / c:.1f} |")
    v = T("vis64"); b = T("byt64")
    print(f"\nVisit density: inside phrases >= 64 B one Open visit per {b / v:.1f} B; in the remaining {100 * (n - b) / n:.2f}% of the text one per {(n - b) / (m - v):.2f} B (corpus mean {n / m:.2f}).")


for fn, name in ((corpus_tables, "corpus_tables.md"), (lz_corpus_totals, "lz_corpus_totals.md"), (lz_long_totals, "lz_long_totals.md")):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        fn()
    (RES / name).write_text(buf.getvalue())
    print("wrote", name)
