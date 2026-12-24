#!/usr/bin/env python3
"""rope_price.py (C / b-seed-dyn-rope-elim-fused-sealwire): itemised charged ceilings for rope-deferred word
joins, from (1) the replay counts in out/rope_elim.json (run rope_elim.py first), (2) the per-line
callgrind attribution of the shipped BM8 elimination on the three calibration blocks
(/home/user/scratch/pic/calib/cg-b{1,51,379}.out, annotated with callgrind_annotate if present, else the
numbers recorded below), and (3) atlas prices (vocab/prices.md, tools.atlas()). Writes out/rope_price.json.

Every cost of a ceiling is charged at its floor; the estimate uses realistic prices or the measured
record. Callgrind is a screening ratio, never a time. x1 = the 233 Open Wikidata blocks.

    python3 rope_price.py
"""
import json
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "synth"))
import tools as T  # noqa: E402

SRC = "/home/user/scratch/pic/arms/base/src/open/endpoint/out_scratch_flat.rs"
CG = "/home/user/scratch/pic/calib/cg-b{}.out"
# lines of eliminate_narrow_bm8_avx2 (pin 10ffe9de12b6) that belong to the join ("put path"):
#   2093 `let word = if wx == 0`, 2095 `else if wy == 0` (the forwarding tests),
#   2101 inline test, 2102 source offsets, 2108 handle, 2110 cold call site (+ put_cold_bm8 inclusive);
#   the four AVX2 loads/stores of the inline join are inlined from core_arch (not annotatable): 4 Ir each.
PUT_LINES = (2093, 2095, 2101, 2102, 2108, 2110)
FWD_LINES = (2093, 2095)
# recorded output of callgrind_annotate on the three blocks: line -> (Ir, Bcm), plus put_cold_bm8 inclusive
RECORDED = {
    1: {2093: (58906, 3009), 2095: (16768, 1110), 2101: (41508, 453), 2102: (26116, 0), 2108: (39174, 0),
        2110: (8050, 0), "cold_incl": (93389, 630), "inline_puts": 6529, "steps": 11215},
    51: {2093: (64034, 3225), 2095: (16880, 1690), 2101: (38884, 268), 2102: (24916, 0), 2108: (37374, 0),
         2110: (4840, 0), "cold_incl": (55803, 353), "inline_puts": 6229, "steps": 12079},
    379: {2093: (97762, 4739), 2095: (26260, 2514), 2101: (61912, 434), 2102: (40068, 0), 2108: (60102, 0),
          2110: (5830, 0), "cold_incl": (65981, 492), "inline_puts": 10017, "steps": 18482},
}


def annotate(b):
    """Re-extract RECORDED[b] from the raw callgrind file when callgrind_annotate is available."""
    if not shutil.which("callgrind_annotate") or not Path(CG.format(b)).exists() or not Path(SRC).exists():
        return None
    txt = subprocess.run(["callgrind_annotate", "--show=Ir,Bc,Bcm", "--auto=yes", "--context=0",
                          CG.format(b), SRC], capture_output=True, text=True).stdout.splitlines()
    out, cur, inside = {}, None, False
    num = lambda s: int(s.replace(",", "")) if s not in (".", "") else 0  # noqa: E731
    for ln in txt:
        if "unsafe fn eliminate_narrow_bm8_avx2" in ln:
            inside = True
        if not inside:
            continue
        m = re.match(r"-- line (\d+) -+", ln)
        if m:
            cur = int(m.group(1))
            continue
        parts = re.findall(r"([\d,]+|\.)\s*(?:\([^)]*\))?", ln[:60])
        if "=> " in ln and "put_cold_bm8" in ln and cur == 2110:
            v = [num(p) for p in parts[:3]]
            out["cold_incl"] = (v[0], v[2])
        elif cur in PUT_LINES and cur not in out and parts:
            v = [num(p) for p in parts[:3]]
            out[cur] = (v[0], v[2])
        if cur and cur > 2240:
            break
    return out


def main():
    rows = json.loads((INV / "captures/calib/callgrind-rows.json").read_text())
    elim_tot = rows["  FlatSliceElim"]
    ind_tot = rows["  induced_out_scratch_flat(elim+seal)"]
    cgs = {}
    for b, rec in RECORDED.items():
        got = annotate(b)
        if got:
            for k in list(PUT_LINES) + ["cold_incl"]:
                assert got.get(k, rec[k]) == rec[k], (b, k, got.get(k), rec[k])
        ir_put = sum(rec[k][0] for k in PUT_LINES) + rec["cold_incl"][0] + 4 * rec["inline_puts"]
        bcm_put = sum(rec[k][1] for k in PUT_LINES) + rec["cold_incl"][1]
        bcm_fwd = sum(rec[k][1] for k in FWD_LINES)
        ir_e, _bc_e, bcm_e = elim_tot[str(b)]
        cgs[b] = dict(ir_put_share=ir_put / ir_e, bcm_put_share=bcm_put / bcm_e,
                      fwd_bcm_per_step=bcm_fwd / rec["steps"], elim_bcm_per_step=bcm_e / rec["steps"],
                      ind_bcm_per_step=ind_tot[str(b)][2] / rec["steps"],
                      elim_share_of_ind_bcm=bcm_e / ind_tot[str(b)][2],
                      cold_ir_share_of_put=(rec["cold_incl"][0] + rec[2110][0]) / ir_put,
                      annotated=bool(got))
    mean = lambda k: sum(c[k] for c in cgs.values()) / len(cgs)  # noqa: E731

    A = T.atlas()

    def ns(name):
        return float(A[name]["ns_10t"])

    P = dict(put_inline=ns("put_inline_le16"), put_cold=ns("put_cold_gt16"), put_byte=ns("put_byte"),
             hop_l1_mlp=ns("rand_hop_mlp_open_l1"), hop_l1=ns("rand_hop_l1_32k"),
             copy32=ns("word_copy_le32_avx2"), chunk_byte=ns("word_copy_chunk32_byte"),
             miss=ns("branch_miss"), seal_long=ns("elim_seal_long_band"))
    STORE = 0.205   # one store-port cycle at 4.881 GHz: floor for an 8-byte L1 store (derived, not atlas)
    UOP = 0.05      # floor for one extra ALU uop at ~4 uops/cycle (derived)
    N = T.N
    X1 = dict(puts=1_647_746, steps=2_668_970, bands=N["bands"], put_bytes=32_908_218)

    d = json.loads((HERE / "out/rope_elim.json").read_text())["pooled"]
    out = dict(prices=P, store_floor=STORE, uop_floor=UOP, callgrind=cgs, x1=X1, regimes={})
    stage_elim = T.STAGE_MS["eliminate"]
    # i9 elimination mispredict time: induction counter 1.2112 misses/step (prices.md (a)) x elimination's
    # callgrind share of the induction-function mispredicts; i9/callgrind transfer ratio from the totals
    i9_ind_miss_step = 1.2112
    transfer = i9_ind_miss_step / mean("ind_bcm_per_step")
    elim_miss_ms = X1["steps"] * i9_ind_miss_step * mean("elim_share_of_ind_bcm") * P["miss"] / 1e6
    put_path_ms_cg = (mean("ir_put_share") * (stage_elim - elim_miss_ms) + mean("bcm_put_share") * elim_miss_ms)
    fwd_miss_ms = X1["steps"] * mean("fwd_bcm_per_step") * transfer * P["miss"] / 1e6
    # general bound for ANY rope/flat design, BM8-calibrated: credit the whole put path (forwarding
    # mispredicts included, stale pre-BM8 stage price, Ir share taken as time share: all generous), charge
    # each rope node its floor: node store 0.205 + one consumer event (L1 MLP visit 0.67 + one copy op 0.205)
    ub_general_bm8 = put_path_ms_cg - X1["puts"] * (STORE + P["hop_l1_mlp"] + STORE) / 1e6
    out["elimination_put_path"] = dict(stage_elim=stage_elim, elim_miss_ms=elim_miss_ms, transfer=transfer,
                                       put_path_ms_callgrind_share=put_path_ms_cg, fwd_miss_ms=fwd_miss_ms,
                                       ub_general_bm8_ms=ub_general_bm8)

    for tag in ("x1", "dev"):
        a = d[tag]
        # scale capture counts to x1 by their own units (dev: x1-equivalent at the same per-unit ratios)
        sp, sb, sby = X1["puts"] / a["puts"], X1["bands"] / a["bands"], X1["put_bytes"] / a["put_bytes"]
        if tag == "dev":   # dev regime: per block x 233 (its own counts, not x1's)
            sp = sb = sby = 233 / 8
        put_all = (a["inline_puts"] * sp * P["put_inline"] + a["cold_puts"] * sp * P["put_cold"]
                   + a["put_bytes"] * sby * P["put_byte"]) / 1e6
        reg = dict(puts=a["puts"] * sp, put_work_atlas_ms=put_all, variants={},
                   ub_downclosed_atlas_ms=a["ub_any_rope_ns"] * sp / 1e6,
                   ub_general_atlas_ms=a["ub_general_atlas_ns"] * sp / 1e6)
        # V1 pure rope, per-band DFS at seal
        r = a["rules"]["pure"]
        vis, lv = r["visits_all_bands"] * sb, r["leaves_all_bands"] * sb
        internal = vis - lv
        credit_copy = (a["long_band_bytes"] * sb * P["chunk_byte"] + a["bands_short"] * sb * STORE) / 1e6
        lb_cost = (a["puts"] * sp * STORE + internal * P["hop_l1_mlp"] + lv * STORE) / 1e6 - credit_copy
        est_cost = (a["puts"] * sp * STORE + vis * (P["hop_l1"] + 0.25 * P["miss"]) + lv * STORE) / 1e6 - credit_copy
        reg["variants"]["V1_pure_rope_dfs"] = dict(
            visits=vis, leaves=lv, visits_per_put=vis / (a["puts"] * sp), removed_ms=put_all,
            added_floor_ms=lb_cost, ceiling_ms=put_all - lb_cost,
            added_est_ms=est_cost, est_ms=(put_path_ms_cg - fwd_miss_ms) - est_cost)
        # V2 hybrid ropes (flat when both operands <= K): N2 (K=16), N1 (K=32), K=64
        for K in (16, 32, 64):
            r = a["rules"][f"ops<={K}"]
            removed = (r["rope_from_inline"] * sp * P["put_inline"] + r["rope_from_cold"] * sp * P["put_cold"]
                       + (r["rope_bytes_from_inline"] + r["rope_bytes_from_cold"]) * sby * P["put_byte"]) / 1e6
            internal = (r["visits_rope_root_bands"] - r["leaves_rope_root_bands"]) * sb
            extra_leaves = (r["leaves_rope_root_bands"] - r["rope_root_bands"]) * sb
            added = (r["rope_nodes"] * sp * STORE + internal * P["hop_l1_mlp"] + extra_leaves * P["copy32"]) / 1e6
            reg["variants"][f"V2_hybrid_ops{K}"] = dict(
                rope_nodes=r["rope_nodes"] * sp, rope_share_of_puts=r["rope_nodes"] / a["puts"],
                rope_root_bands=r["rope_root_bands"] * sb, leaves_rope_roots=r["leaves_rope_root_bands"] * sb,
                internal_visits=internal, removed_ms=removed, added_floor_ms=added, ceiling_ms=removed - added)
        # V4 branch-free join log + linear replay (deferred flat tape; forwarding by cmov)
        steps = a["steps"] * (X1["steps"] / a["steps"] if tag == "x1" else 233 / 8)
        fwd = steps * mean("fwd_bcm_per_step") * transfer * P["miss"] / 1e6
        added = (steps * STORE + steps * 2 * UOP + a["puts"] * sp * 6 * UOP) / 1e6
        reg["variants"]["V4_join_log_replay"] = dict(
            steps=steps, empty_word_steps=(a["fwd_x_empty"] + a["fwd_y_empty"]) / a["steps"],
            removed_fwd_miss_ms=fwd, added_floor_ms=added, ceiling_ms=fwd - added)
        out["regimes"][tag] = reg

    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/rope_price.json").write_text(json.dumps(out, indent=1) + "\n")
    print("callgrind put path (BM8): Ir share %.3f, Bcm share %.3f, forwarding Bcm/step %.3f, transfer %.3f"
          % (mean("ir_put_share"), mean("bcm_put_share"), mean("fwd_bcm_per_step"), transfer))
    print("  per block:", {b: {k: round(v, 3) for k, v in c.items() if isinstance(v, float)} for b, c in cgs.items()})
    e = out["elimination_put_path"]
    print("elimination: stage %.3f ms x1 (stale), mispredict time %.2f, put path (callgrind share) %.2f, "
          "forwarding mispredicts %.2f, general any-rope bound (BM8-calibrated) %.2f"
          % (e["stage_elim"], e["elim_miss_ms"], e["put_path_ms_callgrind_share"], e["fwd_miss_ms"],
             e["ub_general_bm8_ms"]))
    for tag, reg in out["regimes"].items():
        print(f"[{tag}] put work at atlas prices {reg['put_work_atlas_ms']:.2f} ms x1-equivalent; any down-closed "
              f"rope design <= {reg['ub_downclosed_atlas_ms']:.2f}; any design at atlas put prices <= "
              f"{reg['ub_general_atlas_ms']:.2f}")
        for name, v in reg["variants"].items():
            extra = {k: (round(x, 3) if isinstance(x, float) else x) for k, x in v.items()}
            print(f"  {name}: {extra}")


if __name__ == "__main__":
    main()
