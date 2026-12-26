#!/usr/bin/env python3
"""Destination ledger, E0 unit ladder (TRAIN only: x1 ord < 117).

Joins, per TRAIN block, the exact counts that the destination ledger prices:
  census/out/base-x1-all.tsv      n, r, thin runs, strips, m (Open R), distinct words, visit classes, long bytes,
                                  maximal bands, literal maximal bands (W0 census, exact)
  research/cost-map/results/block-costs.tsv (repo master, by stream index)
                                  Open's elimination steps, sealed bands, huffman symbols, mtf runs, pages
  prior/lz_corpus_train.tsv       greedy LZ77 z (linear, self-referential), copies, rd=1 copies, >=64 B phrases
                                  (prior inversion-discovery census-text, ref ph b82bd6b6; TRAIN rows only;
                                  witness of exactness: lz_repro.py on 8 blocks)
  waves/W1/interval-maps/out/spi-x1-train-comma.jsonl, fwd-x1-train-comma.jsonl
                                  SPI(',') visits V, pieces, forward events, Lambda (W1, exact 117/117)
and prints TRAIN totals, the x1 scale (m ratio 26,567,581 / TRAIN m) and per-block distributions.
It also writes out/units-train.tsv. HELD rows are never read (every source is filtered to ord < 117).

usage: python3 units.py
"""
import csv
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
UC = HERE.parents[2]                      # research/uc-intermediate
REPO = UC.parents[1]
sys.path.insert(0, str(UC / "tools"))
import blocks as B  # noqa: E402

M_X1 = 26_567_581                         # Open retained rows over all 233 x1 blocks (census, MODEL s1)


def main():
    man = {m["ord"]: m for m in B.manifest("x1")}
    train = [o for o in sorted(man) if o < 117]
    idx2ord = {man[o]["idx"]: o for o in train}

    cen = {int(r["id"]): r for r in csv.DictReader(open(UC / "census/out/base-x1-all.tsv"), delimiter="\t")
           if int(r["id"]) < 117}
    bc = {}
    for r in csv.DictReader(open(REPO / "research/cost-map/results/block-costs.tsv"), delimiter="\t"):
        i = int(r["block"])
        if i in idx2ord:
            bc[idx2ord[i]] = r
    lz = {int(r["ord"]): r for r in csv.DictReader(open(HERE / "prior/lz_corpus_train.tsv"), delimiter="\t")}
    spi = {}
    for line in open(UC / "waves/W1/interval-maps/out/spi-x1-train-comma.jsonl"):
        d = json.loads(line)
        if d["id"] < 117:
            spi[d["id"]] = d
    fwd = {}
    for line in open(UC / "waves/W1/interval-maps/out/fwd-x1-train-comma.jsonl"):
        d = json.loads(line)
        if d["id"] < 117:
            fwd[d["id"]] = d

    cols = ["ord", "n", "r", "thin", "strips", "m", "steps", "bands_sealed", "bands_max", "D", "lit", "short",
            "long", "long_bytes", "huff_syms", "mtf_runs", "pages", "z", "copies", "rd1_phr", "ge64_phr",
            "V_comma", "pieces_comma", "fwd_events_comma", "Lam_comma"]
    rows = []
    for o in train:
        c, b, l, s, f = cen[o], bc[o], lz[o], spi[o], fwd[o]
        assert int(c["n"]) == int(b["n"]) == int(l["n"]) == man[o]["n"], o
        assert int(c["r"]) == int(l["r"]) == man[o]["runs"] == s["r"], o
        assert int(c["m"]) == int(b["m"]) == int(l["m"]), o
        rows.append(dict(
            ord=o, n=int(c["n"]), r=int(c["r"]), thin=int(c["thin_runs"]), strips=int(c["strips"]),
            m=int(c["m"]), steps=int(b["steps"]), bands_sealed=int(b["bands"]), bands_max=int(c["bands_max"]),
            D=int(c["words_distinct"]), lit=int(c["lit_visits"]), short=int(c["short_visits"]),
            long=int(c["long_visits"]), long_bytes=int(c["long_bytes"]), huff_syms=int(b["huff_syms"]),
            mtf_runs=int(b["mtf_runs"]), pages=int(b["num_pages"]), z=int(l["z"]), copies=int(l["copies"]),
            rd1_phr=int(l["rd1_phr"]), ge64_phr=int(l["lz_count_ge64"]), V_comma=s["V"],
            pieces_comma=s["max_pieces"], fwd_events_comma=f["fwd_events"], Lam_comma=s["Lam"]))
    out = HERE / "out" / "units-train.tsv"
    with open(out, "w") as fh:
        fh.write("\t".join(cols) + "\n")
        for r in rows:
            fh.write("\t".join(str(r[k]) for k in cols) + "\n")

    tot = {k: sum(r[k] for r in rows) for k in cols if k != "ord"}
    scale = M_X1 / tot["m"]
    print(f"TRAIN blocks {len(rows)}; x1 scale (m ratio) {scale:.5f}")
    print(f"{'count':>18} {'TRAIN':>14} {'x1 (scaled)':>14} {'per block':>11}  per-m / per-r")
    for k in cols[1:]:
        t = tot[k]
        print(f"{k:>18} {t:>14,} {t * scale:>14,.0f} {t / len(rows):>11,.1f}  "
              f"{t / tot['m']:.4f} / {t / tot['r']:.4f}")
    # per-block ratios that the ledger uses
    def q(vals):
        v = sorted(vals)
        return v[0], v[len(v) // 10], v[len(v) // 2], v[9 * len(v) // 10], v[-1]
    for name, fn in [("m/r", lambda r: r["m"] / r["r"]), ("z/r", lambda r: r["z"] / r["r"]),
                     ("m/z", lambda r: r["m"] / r["z"]), ("V_comma/m", lambda r: r["V_comma"] / r["m"]),
                     ("steps/r", lambda r: r["steps"] / r["r"]), ("n/z", lambda r: r["n"] / r["z"])]:
        print(f"{name:>10} min/p10/med/p90/max " + " / ".join(f"{x:.3f}" for x in q([fn(r) for r in rows])))
    json.dump(dict(scale=scale, totals=tot, blocks=len(rows)), open(HERE / "out" / "units-train.json", "w"),
              indent=1)


if __name__ == "__main__":
    main()
