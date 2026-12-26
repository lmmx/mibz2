"""Summarize E0 structural-reduction census and price against frozen MODEL.md bars.

Prices checked against research/uc-intermediate/waves/W2/spi--check.md & model/MODEL.md:
  - Open removed stages (rule-4 basis): 110.42 [106.22, 131.32] ms x1
  - Checked SPI consumer:               23.57 [18.29, 35.55] ms x1
  - Net bar (frozen):                   9.80 ms x1
  - Max all-in constructor (1.0x):      77.05 ms x1  (= 110.42 - 23.57 - 9.80)
  - Max all-in constructor (1.3x chk):  53.83 ms x1  (= (110.42 - 9.80)/1.3 - 23.57)
"""
from __future__ import annotations

import json
import pathlib
import sys

import numpy as np


def load_jsonl(p: str) -> list[dict]:
    return [json.loads(line) for line in pathlib.Path(p).read_text().splitlines() if line.strip()]


def summarize(rows: list[dict], label: str, x1_scale: float | None = None):
    nb = len(rows)
    tot_n = sum(r["n"] for r in rows)
    tot_r = sum(r["r"] for r in rows)
    tot_m = sum(r["m_open"] for r in rows)
    scale = (26_567_581 / tot_m) if x1_scale is None else x1_scale

    print(f"\n=== {label} ({nb} blocks; n={tot_n:,} r={tot_r:,} m={tot_m:,} n/r={tot_n/tot_r:.2f} scale={scale:.4f}) ===")

    # Run-graph summary
    rg = [r["run_graph"] for r in rows]
    tot_lf_s = sum(x["lf_single"] for x in rg)
    tot_psi_s = sum(x["psi_single"] for x in rg)
    tot_cov = sum(x["mixed_cover"] for x in rg)
    tot_covL = sum(x["mixed_cover_L"] for x in rg)
    tot_covF = sum(x["mixed_cover_F"] for x in rg)
    tot_shared = sum(x["shared_LF"] for x in rg)
    tot_ref = sum(x["ref_LF"] for x in rg)
    tot_cn = sum(x["contracted_nodes"] for x in rg)
    tot_pass = sum(x["pass_nodes"] for x in rg)
    tot_ch = sum(x["num_chains"] for x in rg)
    tot_gt16 = sum(x["chain_gt16"] for x in rg)
    max_ch = max(x["chain_max"] for x in rg)
    med_p50 = float(np.median([x["chain_p50"] for x in rg]))
    med_p90 = float(np.median([x["chain_p90"] for x in rg]))
    # Verify exact Lean identity |P_L ⊓ P_F| + shared + 1 = |P_L| + |P_F|
    assert tot_ref + tot_shared + nb == 2 * tot_r, (tot_ref, tot_shared, nb, tot_r)

    print(f"  run-graph (r = {tot_r/nb:,.0f}/blk, {tot_r*scale/1e6:.3f} M x1):")
    print(f"    lf_single/r       = {tot_lf_s/tot_r:.4f}   psi_single/r = {tot_psi_s/tot_r:.4f}")
    print(f"    shared_LF/r       = {tot_shared/tot_r:.4f}   |P_L∩P_F|/r  = {tot_ref/tot_r:.4f}  (Lean identity EXACT {nb}/{nb})")
    print(f"    min_mixed_cover/r = {tot_cov/tot_r:.4f}   (from L: {tot_covL/tot_cov:.3f}, from F: {tot_covF/tot_cov:.3f})")
    print(f"    min_mixed_cover   = {tot_cov*scale/1e6:.3f} M x1  (per-blk {tot_cov/nb:,.0f}, min {min(x['mixed_cover']/x['r'] for x in rg):.4f} r)")
    print(f"    contracted_nodes  = {tot_cn/tot_r:.4f} r   pass_nodes = {tot_pass/tot_r:.4f} r   chains = {tot_ch/tot_r:.4f} r")
    print(f"    chain length: p50={med_p50:.1f} p90={med_p90:.1f} max={max_ch} gt16={tot_gt16:,} ({tot_gt16/max(1,tot_ch):.3f})")

    # Per-class structural table
    cnames = list(rows[0]["classes"].keys())
    print("\n  class     V/m    pc/m   D/blk  Lam(K)  pref/r  suf/r  daf_S/r  daf_E/r  daf_E/Lam  pat/r  u_int/r  lz/Lam  domGap  imgBrk/pc  p_ex")
    for c in cnames:
        cs = [r["classes"][c] for r in rows]
        V = sum(x["V"] for x in cs)
        pc = sum(x["pieces"] for x in cs)
        D = sum(x["D"] for x in cs)
        lam = sum(x["Lambda"] for x in cs)
        pref = sum(x["pref_nodes"] for x in cs)
        suf = sum(x["suf_nodes"] for x in cs)
        ds = sum(x["dafsa_states"] for x in cs)
        de = sum(x["dafsa_edges"] for x in cs)
        pat = sum(x["pat_nodes"] for x in cs)
        ui = sum(x["unique_interior"] for x in cs)
        lz = sum(x["lz_tokens_ub"] for x in cs)
        dg = sum(x["dom_gap_words"] for x in cs)
        ib = sum(x["img_breaks"] for x in cs)
        pex = sum(x["p_extra"] for x in cs)
        print(
            f"  {c:6s} {V/tot_m:6.4f} {pc/tot_m:6.4f} {D/nb:7.0f} {lam/nb/1024:7.1f}"
            f" {pref/tot_r:7.3f} {suf/tot_r:6.3f} {ds/tot_r:8.3f} {de/tot_r:8.3f} {de/lam:10.3f}"
            f" {pat/tot_r:6.3f} {ui/tot_r:8.3f} {lz/lam:7.3f} {dg:7d} {ib/pc:10.3f} {pex:5d}"
        )

    # Spread on primary class 'comma'
    if "comma" in cnames:
        cs = [r["classes"]["comma"] for r in rows]
        ms = [r["m_open"] for r in rows]
        rs = [r["r"] for r in rows]
        vm = [x["V"]/m for x, m in zip(cs, ms)]
        dlam = [x["dafsa_edges"]/r for x, r in zip(cs, rs)]
        uib = [x["unique_interior"]/r for x, r in zip(cs, rs)]
        mwl = [x["max_word_len"] for x in cs]
        covr = [x["mixed_cover"]/x["r"] for x in rg]
        print(f"\n  comma distribution across {nb} blocks:")
        print(f"    V/m           : min={min(vm):.4f} p10={np.percentile(vm,10):.4f} med={np.median(vm):.4f} p90={np.percentile(vm,90):.4f} max={max(vm):.4f}")
        print(f"    dafsa_edges/r : min={min(dlam):.4f} med={np.median(dlam):.4f} max={max(dlam):.4f}")
        print(f"    unique_int/r  : min={min(uib):.4f} med={np.median(uib):.4f} max={max(uib):.4f}")
        print(f"    mixed_cov/r   : min={min(covr):.4f} med={np.median(covr):.4f} max={max(covr):.4f}")
        print(f"    max_word_len  : min={min(mwl)} med={np.median(mwl):.0f} max={max(mwl)}")
        # Check budget pricing for comma
        r_x1 = tot_r * scale / 1e6
        cov_x1 = tot_cov * scale / 1e6
        daf_x1 = sum(x["dafsa_edges"] for x in cs) * scale / 1e6
        ui_x1 = sum(x["unique_interior"] for x in cs) * scale / 1e6
        pat_x1 = sum(x["pat_nodes"] for x in cs) * scale / 1e6
        pc_x1 = sum(x["pieces"] for x in cs) * scale / 1e6
        D_x1 = sum(x["D"] for x in cs) * scale / 1e6
        print(f"\n  comma break-even budgets vs checked constructor budget 53.83 ms x1 (1.0x: 77.05 ms x1):")
        for name, cnt in [
            ("r (runs)", r_x1),
            ("min_mixed_cover(P_L U P_F)", cov_x1),
            ("unique_interior_bytes", ui_x1),
            ("DAFSA edges (prefix+suffix)", daf_x1),
            ("Patricia prefix-trie nodes", pat_x1),
            ("pieces", pc_x1),
            ("D (distinct words)", D_x1),
        ]:
            print(f"    {name:30s}: {cnt:7.3f} M x1  -> max {53.83/cnt:6.2f} ns/u (chk) | {77.05/cnt:6.2f} ns/u (1.0x)")


def main():
    for path in sys.argv[1:]:
        rows = load_jsonl(path)
        lbl = pathlib.Path(path).stem
        summarize(rows, lbl)


if __name__ == "__main__":
    main()
