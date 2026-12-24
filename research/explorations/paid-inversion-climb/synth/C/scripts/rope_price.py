#!/usr/bin/env python3
"""rope_price.py (C / b-seed-dyn-rope-elim-fused-sealwire): itemised charged ceilings and estimates for
rope-deferred word joins (V1-V3) and the branch-free join log (V4), x1 and held-out (dev).

Inputs: out/rope_elim.json (run rope_elim.py first: replay counts, memoised-seal events, branch simulation);
the per-line callgrind attribution of the shipped BM8 elimination on calibration blocks x1-b1/b51/b379
(/home/user/scratch/pic/calib/cg-b{1,51,379}.out, pin 10ffe9de12b6, re-extracted with callgrind_annotate
when present and asserted equal to RECORDED); captures/calib/callgrind-rows.json; atlas prices via
synth/tools.py (vocab/prices.md). Output: out/rope_price.json and a printed table.

Separation: callgrind supplies per-unit work RATIOS only (share of elimination Ir and mispredicts on the
join lines); times come from the stage price and atlas prices. Every ceiling charges its costs at floor
prices; every estimate at realistic prices. x1 = the 233 Open Wikidata blocks.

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
# eliminate_narrow_bm8_avx2 (out_scratch_flat.rs:2060, pin 10ffe9de12b6), join lines:
#   2093 `let word = if wx == 0` and 2095 `else if wy == 0` (empty-word forwarding tests: FWD);
#   2101 inline test, 2102 source offsets, 2108 handle, 2110 cold call (+ put_cold_bm8 inclusive): COPY;
#   the two AVX2 loads and two stores of the inline join (2103-2106) are inlined core_arch code that
#   callgrind attributes to no source line: 4 Ir per inline join are added to COPY.
FWD_LINES = (2093, 2095)
COPY_LINES = (2101, 2102, 2108, 2110)
RECORDED = {  # line -> (Ir, Bcm); "cold_incl" = put_cold_bm8 inclusive at the 2110 call
    1: {2093: (58906, 3009), 2095: (16768, 1110), 2101: (41508, 453), 2102: (26116, 0), 2108: (39174, 0),
        2110: (8050, 0), "cold_incl": (93389, 630), "inline_puts": 6529, "steps": 11215},
    51: {2093: (64034, 3225), 2095: (16880, 1690), 2101: (38884, 268), 2102: (24916, 0), 2108: (37374, 0),
         2110: (4840, 0), "cold_incl": (55803, 353), "inline_puts": 6229, "steps": 12079},
    379: {2093: (97762, 4739), 2095: (26260, 2514), 2101: (61912, 434), 2102: (40068, 0), 2108: (60102, 0),
          2110: (5830, 0), "cold_incl": (65981, 492), "inline_puts": 10017, "steps": 18482},
}
X1 = dict(steps=2_668_970, puts=1_647_746, put_bytes=32_908_218, bands=827_858)   # block-costs.tsv, 233 Open
BAR = 10.58


def annotate(b):
    """Re-extract RECORDED[b] from the raw callgrind file when callgrind_annotate is available."""
    if not shutil.which("callgrind_annotate") or not Path(CG.format(b)).exists() or not Path(SRC).exists():
        return None
    txt = subprocess.run(["callgrind_annotate", "--show=Ir,Bc,Bcm", "--auto=yes", "--context=0",
                          CG.format(b), SRC], capture_output=True, text=True).stdout.splitlines()
    out, cur, inside = {}, None, False

    def num(s):
        return int(s.replace(",", "")) if s not in (".", "") else 0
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
        elif cur in FWD_LINES + COPY_LINES and cur not in out and parts:
            v = [num(p) for p in parts[:3]]
            out[cur] = (v[0], v[2])
        if cur and cur > 2240:
            break
    return out


def main():
    A = T.atlas()

    def ns(name):
        return float(A[name]["ns_10t"])
    P = dict(put_inline=ns("put_inline_le16"), put_cold=ns("put_cold_gt16"), put_byte=ns("put_byte"),
             hop_mlp=ns("rand_hop_mlp_open_l1"), hop_l1=ns("rand_hop_l1_32k"), copy32=ns("word_copy_le32_avx2"),
             copy64=ns("word_copy_le64_avx2"), chunk_byte=ns("word_copy_chunk32_byte"), miss=ns("branch_miss"),
             seal_long=ns("elim_seal_long_band"), step_prod=ns("elim_step_l2_prod"))
    CYC = 1 / 4.881          # ns per cycle at the 10-worker clock (map/prices.md:65)
    STORE = CYC              # floor: one store-port cycle (Skylake port 4) per store
    UOP = CYC / 4            # floor: one extra uop on a 4-wide core
    stage_elim = T.STAGE_MS["eliminate"]

    # ---- A. the shipped BM8 join work, x1 -------------------------------------------------------------
    rows = json.loads((INV / "captures/calib/callgrind-rows.json").read_text())
    cg = {}
    for b, rec in RECORDED.items():
        got = annotate(b)
        if got:
            for k in FWD_LINES + COPY_LINES + ("cold_incl",):
                assert got.get(k) == rec[k], (b, k, got.get(k), rec[k])
        ir_e, _bc, bcm_e = rows["  FlatSliceElim"][str(b)]
        bcm_ind = rows["  induced_out_scratch_flat(elim+seal)"][str(b)][2]
        ir_fwd = sum(rec[k][0] for k in FWD_LINES)
        bcm_fwd = sum(rec[k][1] for k in FWD_LINES)
        ir_copy = sum(rec[k][0] for k in COPY_LINES) + rec["cold_incl"][0] + 4 * rec["inline_puts"]
        bcm_copy = sum(rec[k][1] for k in COPY_LINES) + rec["cold_incl"][1]
        cg[b] = dict(ir_copy=ir_copy / ir_e, bcm_copy=bcm_copy / bcm_e, ir_fwd=ir_fwd / ir_e, bcm_fwd=bcm_fwd / bcm_e,
                     fwd_bcm_step=bcm_fwd / rec["steps"], elim_share_ind_bcm=bcm_e / bcm_ind,
                     ind_bcm_step=bcm_ind / rec["steps"], annotated=bool(got))
    mean = {k: sum(c[k] for c in cg.values()) / len(cg) for k in next(iter(cg.values())) if k != "annotated"}
    i9_ind_miss_step = 1.2112                     # stage counters, induction (arena+elim+seal), vocab/prices.md
    transfer = i9_ind_miss_step / mean["ind_bcm_step"]
    miss_ms = X1["steps"] * i9_ind_miss_step * mean["elim_share_ind_bcm"] * P["miss"] / 1e6
    copy_a = mean["ir_copy"] * (stage_elim - miss_ms) + mean["bcm_copy"] * miss_ms
    # (b) kernel bench (#3733): BM8 = 0.8632 / 0.8953 x V6 (7.026 ns/step, 1 thread); the step part
    # (excl. put) is V6's 4.15 ns (1t); scaled to 10t by elim_step_l2_prod 6.19/5.7 and to production by
    # stage 12.2392 ns/step / bench A 9.617 ns/step (both pre-BM8)
    v6, step1t = 7.026, 4.15
    t10 = P["step_prod"] / 5.7
    prod = (stage_elim * 1e6 / X1["steps"]) / (9.617 * t10)
    copy_b = [((r * v6) - step1t) * t10 * prod * X1["steps"] / 1e6 for r in (0.8632, 0.8953)]
    # (c) pre-BM8 put at atlas prices x (BM8 put / bench A put per step, 1t)
    put_atlas = (1_485_755 * P["put_inline"] + 161_991 * P["put_cold"] + X1["put_bytes"] * P["put_byte"]) / 1e6
    a_put = 0.407 * 9.617
    copy_c = [put_atlas * ((r * v6) - step1t) / a_put for r in (0.8632, 0.8953)]
    fwd_cg = X1["steps"] * mean["fwd_bcm_step"] * transfer * P["miss"] / 1e6
    G_copy = max(copy_a, *copy_b, *copy_c)
    A_out = dict(stage_elim_stale=stage_elim, elim_miss_ms=miss_ms, transfer=transfer,
                 callgrind=cg, callgrind_mean=mean, copy_a_callgrind_share=copy_a, copy_b_kernel=copy_b,
                 copy_c_atlas_scaled=copy_c, put_atlas_preBM8=put_atlas, G_copy=G_copy, fwd_miss_callgrind=fwd_cg)

    d = json.loads((HERE / "out/rope_elim.json").read_text())["pooled"]
    out = dict(prices=P, floors=dict(store=STORE, uop=UOP), A=A_out, regimes={})
    for tag in ("x1", "dev"):
        a = d[tag]
        if tag == "x1":   # scale the 8 captures to the 233 blocks by their own units
            sp, sb, ss = X1["puts"] / a["puts"], X1["bands"] / a["bands"], X1["steps"] / a["steps"]
        else:             # held-out regime: x1-equivalent by block count (its own per-block counts)
            sp = sb = ss = 233 / 8
        puts, steps = a["puts"] * sp, a["steps"] * ss
        # held-out join work: x1's G_copy scaled by the atlas put work ratio of the two regimes
        put_atlas_r = (a["inline_puts"] * P["put_inline"] + a["cold_puts"] * P["put_cold"]
                       + a["put_bytes"] * P["put_byte"]) * sp / 1e6
        Gc = G_copy * put_atlas_r / ((a["inline_puts"] * P["put_inline"] + a["cold_puts"] * P["put_cold"]
                                      + a["put_bytes"] * P["put_byte"]) * sp / 1e6 if tag == "x1" else put_atlas)
        bs = a["branch_sim"]
        fwd_rate = {lab: (bs[lab]["fwd_x"] + bs[lab]["fwd_y"]) / a["steps"] for lab in bs if lab != "executed"}
        fwd_hi = steps * mean["fwd_bcm_step"] * transfer * P["miss"] / 1e6
        fwd_mid = steps * fwd_rate["gshare14"] * P["miss"] / 1e6
        fwd_lo = steps * fwd_rate["oracle_h20"] * P["miss"] / 1e6
        seal_credit = (a["long_band_bytes"] * sb * P["chunk_byte"] + a["bands_long"] * sb * P["copy32"]) / 1e6
        reg = dict(puts=puts, steps=steps, G_copy=Gc, put_atlas_preBM8=put_atlas_r,
                   fwd_miss=dict(callgrind=fwd_hi, gshare14=fwd_mid, oracle_h20=fwd_lo), fwd_rate=fwd_rate,
                   seal_credit=seal_credit, bodies={})
        # V1 pure rope, per-band DFS (no memo): every root path re-visited
        r = a["rules"]["pure"]
        vis, lv = r["visits_all_bands"] * sb, r["leaves_all_bands"] * sb
        add_lb = (puts * STORE + (vis - lv) * P["hop_mlp"] + lv * STORE) / 1e6
        add_est = (puts * 2 * STORE + vis * P["hop_l1"] + lv * STORE + vis * 0.25 * P["miss"]) / 1e6
        reg["bodies"]["V1_pure_rope_dfs"] = dict(visits=vis, leaves=lv, visits_per_put=vis / puts,
                                                 added_floor=add_lb, ceiling=Gc - add_lb + seal_credit,
                                                 added_est=add_est, est=Gc - add_est + seal_credit)
        # V2 hybrid: joins with both operands <= K stay flat (K=32 is the flat-pair-price N1 structure)
        for K in (16, 32, 64):
            r = a["rules"][f"ops<={K}"]
            share = (r["rope_from_inline"] * P["put_inline"] + r["rope_from_cold"] * P["put_cold"]
                     + (r["rope_bytes_from_inline"] + r["rope_bytes_from_cold"]) * P["put_byte"]) * sp / 1e6
            removed = Gc * share / put_atlas_r            # the rope joins' share of the BM8 join work
            internal = (r["visits_rope_root_bands"] - r["leaves_rope_root_bands"]) * sb
            leaves = r["leaves_rope_root_bands"] * sb
            add_lb = (r["rope_nodes"] * sp * STORE + internal * P["hop_mlp"] + leaves * STORE) / 1e6
            reg["bodies"][f"V2_hybrid_ops{K}"] = dict(rope_nodes=r["rope_nodes"] * sp,
                                                      rope_root_bands=r["rope_root_bands"] * sb, leaves=leaves,
                                                      internal_visits=internal, removed=removed,
                                                      added_floor=add_lb, ceiling=removed - add_lb)
        # V3 memoised seal: every join a rope node; seal materialises each band word once and memoises
        ms = a["memo_seal"]
        visits = ms["visit"] * sp
        checks = (ms["copy"] + ms["recurse"]) * sp          # memo-bit loads on non-atom children
        atoms, copies = ms["atom"] * sp, (ms["copy"] + ms["root_copy"]) * sp
        frames = (ms["recurse"] + ms["root_expand"]) * sp
        mp = ms["mispredicts"] * sp
        gt64 = ms["copy_gt64"] * sp
        add_lb = (puts * STORE + visits * P["hop_mlp"] + visits * STORE + (atoms + copies) * STORE) / 1e6
        add_nomiss = (puts * 2 * STORE + visits * P["hop_l1"] + checks * P["hop_l1"] * 0.5 + visits * STORE
                      + atoms * STORE + (copies - gt64) * P["copy32"] + gt64 * P["copy64"] + frames * 8 * UOP) / 1e6
        add_est = add_nomiss + mp * P["miss"] / 1e6
        add_est_half = add_nomiss + 0.5 * mp * P["miss"] / 1e6
        reg["bodies"]["V3_memo_seal"] = dict(visits=visits, visits_per_put=visits / puts, checks=checks,
                                             atoms=atoms, copies=copies, frames=frames, mispredicts=mp,
                                             mispredicts_per_join=mp / puts, max_depth=ms["max_depth"],
                                             added_floor=add_lb, ceiling=Gc - add_lb + seal_credit,
                                             added_est_nomiss=add_nomiss, added_est=add_est,
                                             est=Gc - add_est + seal_credit, est_half_miss=Gc - add_est_half + seal_credit)
        # V3 + branch-free node logging (V4's trick applied to ropes): forwarding mispredicts removed
        log_lb = ((steps - puts) * STORE + steps * 2 * UOP) / 1e6
        v3 = reg["bodies"]["V3_memo_seal"]
        reg["bodies"]["V3_plus_branchfree_log"] = dict(ceiling=v3["ceiling"] + fwd_hi - log_lb,
                                                       est=v3["est_half_miss"] + fwd_mid - 2 * log_lb)
        # V4 flat tape through a branch-free join log, replayed in creation order before the seal
        # floor of the replay: per join one sequential log load and two source loads (half a cycle each on
        # two load ports), two 32-byte stores (one store-port cycle each), about 6 uops of handle decode;
        # cold joins also move their bytes at the chunk price
        replay_lb = (puts * (2 * STORE + 3 * 2 * UOP + 6 * UOP) + a["cold_bytes"] * sp * P["chunk_byte"]) / 1e6
        # floor of the in-loop log: one 8-byte store on EVERY step (unconditional) plus select/advance uops
        log4_lb = (steps * STORE + steps * 2 * UOP) / 1e6
        # realistic replay: an inline join is two 32-byte slot copies (2 x word_copy_le32_avx2) plus about
        # 0.5 ns of log load and handle decode; a cold join two <= 64-byte copies plus 1 ns and its bytes
        replay_est = (a["inline_puts"] * sp * (2 * P["copy32"] + 0.5) + a["cold_puts"] * sp * (2 * P["copy64"] + 1.0)
                      + a["cold_bytes"] * sp * P["chunk_byte"]) / 1e6
        log_est = (steps * (STORE + 4 * UOP)) / 1e6
        reg["bodies"]["V4_join_log_replay"] = dict(
            removed_copy_ceiling=Gc, removed_fwd_ceiling=fwd_hi, replay_floor=replay_lb, log_floor=log4_lb,
            ceiling=Gc + fwd_hi - replay_lb - log4_lb,
            est=0.5 * Gc + fwd_mid - replay_est - log_est,
            est_range=[0.3 * Gc + fwd_lo - replay_est - 2 * log_est, 0.7 * Gc + fwd_hi - replay_est - log_est],
            replay_est=replay_est, log_est=log_est)
        # design-independent bounds
        reg["bounds"] = dict(
            zero_cost_rope=Gc,
            zero_cost_rope_plus_fwd=Gc + fwd_hi,
            per_join_allowance_ns=(Gc + fwd_hi - BAR) * 1e6 / puts,
            per_join_floor_ns=2 * STORE + P["hop_mlp"],
            any_rope_le=Gc + fwd_hi - puts * (2 * STORE + P["hop_mlp"]) / 1e6,
            downclosed_nomemo_preBM8_atlas=a["ub_any_rope_ns"] * sp / 1e6)
        out["regimes"][tag] = reg

    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/rope_price.json").write_text(json.dumps(out, indent=1) + "\n")
    f = lambda x: f"{x:.2f}"  # noqa: E731
    print("A. shipped BM8 join work, x1 (stale eliminate stage %.3f ms)" % stage_elim)
    for b, c in cg.items():
        print(f"   b{b}: copy Ir {c['ir_copy']:.3f} Bcm {c['bcm_copy']:.3f} | forwarding Ir {c['ir_fwd']:.3f} "
              f"Bcm {c['bcm_fwd']:.3f} ({c['fwd_bcm_step']:.3f}/step) | annotated {c['annotated']}")
    print(f"   mispredict time {f(miss_ms)} (transfer i9/callgrind {transfer:.3f}); copy-only join work: "
          f"(a) callgrind share {f(copy_a)}, (b) kernel bench {f(copy_b[0])}-{f(copy_b[1])}, "
          f"(c) pre-BM8 atlas {f(put_atlas)} x BM8/A {f(copy_c[0])}-{f(copy_c[1])} -> G_copy {f(G_copy)}; "
          f"forwarding mispredicts {f(fwd_cg)}")
    for tag, reg in out["regimes"].items():
        fm = reg["fwd_miss"]
        print(f"[{tag}] G_copy {f(reg['G_copy'])}  forwarding {f(fm['oracle_h20'])} / {f(fm['gshare14'])} / "
              f"{f(fm['callgrind'])} (oracle-h20 / gshare14 / callgrind)  seal credit {f(reg['seal_credit'])}")
        for k, v in reg["bounds"].items():
            print(f"   bound {k}: {f(v)}")
        for name, v in reg["bodies"].items():
            extra = {k: (round(x, 3) if isinstance(x, float) else x) for k, x in v.items()}
            print(f"   {name}: {extra}")


if __name__ == "__main__":
    main()
