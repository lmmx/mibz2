#!/usr/bin/env python3
"""Aggregate gtf8.jsonl, presplit8.jsonl, words8.jsonl into the round's tables (plain text)."""
import json
import sys

G = [json.loads(l) for l in open(sys.argv[1] if len(sys.argv) > 1 else "gtf8.jsonl")]
P = [json.loads(l) for l in open(sys.argv[2] if len(sys.argv) > 2 else "presplit8.jsonl")]
W = [json.loads(l) for l in open(sys.argv[3] if len(sys.argv) > 3 else "words8.jsonl")]
HO = 117  # B.split(): first 117 ids fit
import sys as _s
_s.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
fit, ho = B.split()
tag = {i: "fit" for i in fit}; tag.update({i: "held-out" for i in ho})

print("== A. Open's elimination steps by junction class (exact replay; = block-costs) ==")
hdr = ["id", "split", "steps", "SS", "SS_new=dSS", "ST(pop/split)", "EN(pop/split)", "LIT", "d2", "d_IS", "d_SR",
       "d_IR", "costs_diff", "IH_iters", "IH_exact", "bands"]
print("\t".join(hdr))
tot = {}
for g in G:
    row = [g["id"], tag[g["id"]], g["open_steps"], g["open_SS"], g["open_SS_new"],
           f'{g["open_ST"]}({g["open_ST_pop"]}/{g["open_ST_split"]})', f'{g["open_EN"]}({g["open_EN_pop"]}/{g["open_EN_split"]})',
           g["open_LIT"], g["d2"], g["d_IS"], g["d_SR"], g["d_IR"], g["costs_diff"] or "{}", g["ih_iters"],
           g["ih_cells_equal_oracle"], g["oracle_bands"]]
    assert g["open_SS"] == g["puts_costs"], "SS != puts"
    assert g["open_SS_new"] == g["dSS"] and g["open_junctions_distinct"] == g["d2"]
    assert g["open_LIT"] == g["open_LIT_new"] == g["d_IR"]
    assert g["open_ST_new"] == g["d_IS"] and g["open_EN_new"] == g["d_SR"]
    assert g["ih_iters"] == g["open_steps"] - g["open_LIT"] and g["ih_SS"] == g["open_SS"]
    assert g["oracle_bands"] == g["bands_costs"] and g["oracle_cells"] == g["open_final_nodes"]
    print("\t".join(map(str, row)))
    for k in ("open_steps", "open_SS", "open_SS_new", "open_ST", "open_ST_pop", "open_ST_split", "open_EN",
              "open_EN_pop", "open_EN_split", "open_LIT", "d2", "d_IS", "d_SR", "d_IR", "ih_iters",
              "oracle_bands", "open_final_nodes", "strips", "m", "igaps", "rblocks", "source_strips", "sink_strips",
              "ih_SS_distinct_words", "open_init_nodes"):
        tot[k] = tot.get(k, 0) + g[k]
S = tot["open_steps"]
print("totals:", json.dumps(tot))
print("shares of Open's steps: SS %.4f (dSS %.4f, SS-dup %.4f) ST %.4f (pop %.4f split %.4f) EN %.4f (pop %.4f split %.4f) LIT %.4f"
      % (tot["open_SS"] / S, tot["open_SS_new"] / S, (tot["open_SS"] - tot["open_SS_new"]) / S, tot["open_ST"] / S,
         tot["open_ST_pop"] / S, tot["open_ST_split"] / S, tot["open_EN"] / S, tot["open_EN_pop"] / S,
         tot["open_EN_split"] / S, tot["open_LIT"] / S))
print("steps/d2 %.4f  steps/dSS %.4f  SS/dSS %.4f  dSS/d2 %.4f  LIT/(d2-dSS) %.4f"
      % (S / tot["d2"], S / tot["open_SS_new"], tot["open_SS"] / tot["open_SS_new"], tot["open_SS_new"] / tot["d2"],
         tot["open_LIT"] / (tot["d2"] - tot["open_SS_new"])))
print("IH iterations / Open steps %.4f ; distinct composed words / SS %.4f"
      % (tot["ih_iters"] / S, tot["ih_SS_distinct_words"] / tot["open_SS"]))

print()
print("== B. Static-tag variants (pre-split arena + implicit holes): loop events, exact? ==")
modes = ["N", "W", "J", "Jw", "R", "Rw", "JR"]
print("id\t" + "\t".join(f"{m}:iters(SS)" for m in modes) + "\tJR cuts\tJR pieces\tliteral cells")
mt = {m: dict(iters=0, SS=0, cuts=0, pieces=0, ST=0, EN=0, merges=0) for m in modes}
lit = 0
for p in P:
    cells = []
    for m in modes:
        d = p[m]
        assert d["exact"], (p["id"], m)
        cells.append(f'{d["iters"]}({d["SS"]})')
        mt[m]["iters"] += d["iters"]; mt[m]["SS"] += d["SS"]; mt[m]["cuts"] += d["cuts"]; mt[m]["pieces"] += d["pieces"]
        mt[m]["ST"] += d["ST_pop"] + d["ST_split"]; mt[m]["EN"] += d["EN_pop"] + d["EN_split"]
        mt[m]["merges"] += d["lift_merges"]
    lit += p["literal_cells"]
    print(f'{p["id"]}\t' + "\t".join(cells) + f'\t{p["JR"]["cuts"]}\t{p["JR"]["pieces"]}\t{p["literal_cells"]}')
print("mode\titers\titers/Open_steps\tSS\tSS/Open_SS\tSS/dSS\tST\tEN\tstatic cuts\tinit pieces\tlift merges")
for m in modes:
    d = mt[m]
    print(f'{m}\t{d["iters"]}\t{d["iters"] / S:.4f}\t{d["SS"]}\t{d["SS"] / tot["open_SS"]:.4f}\t{d["SS"] / tot["open_SS_new"]:.4f}'
          f'\t{d["ST"]}\t{d["EN"]}\t{d["cuts"]}\t{d["pieces"]}\t{d["merges"]}')
print("literal cells total", lit, "(= Open LIT %d)" % tot["open_LIT"])

print()
print("== C. Word structure of a tag-free (cylinder) construction over the band strip-words W ==")
keys = ["W2", "W1", "dSS_words", "LB_match", "UB_repair", "repair_rules", "repair_residual_cats", "prefixes_ge2",
        "suffixes_ge2", "unitig_internal_edges", "compacted_bigrams", "UB_unitig_suffix", "cells_nonlit"]
print("id\t" + "\t".join(keys) + "\tW2_len_mean")
wt = {k: 0 for k in keys}
for w in W:
    print(f'{w["id"]}\t' + "\t".join(str(w[k]) for k in keys) + f'\t{w["W2_len_mean"]}')
    for k in keys:
        wt[k] += w[k]
print("totals", json.dumps(wt))
d = wt["dSS_words"]
print("ratios to dSS: LB_match %.4f  UB_repair %.4f  Open SS %.4f  suffix trie %.4f  prefix trie %.4f  unitig+suffix %.4f"
      % (wt["LB_match"] / d, wt["UB_repair"] / d, tot["open_SS"] / d, wt["suffixes_ge2"] / d, wt["prefixes_ge2"] / d,
         wt["UB_unitig_suffix"] / d))
print("distinct nonliteral strip words per nonliteral band: %.4f" % ((wt["W2"] + wt["W1"]) / wt["cells_nonlit"]))
