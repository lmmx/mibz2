#!/usr/bin/env python3
"""jlr_price.py: the checker's ledger for candidate join-log-replay-V4 (C / b-seed-dyn-rope-elim-fused-sealwire,
candidate 2), x1 and held out, in x1 CPU ms (233 Open blocks, 10t_direct). Build-free.

Inputs (all read-only): out/jlr_check.json and out/jlr_cache.json (this checker's own scripts: counts, branch-stream
simulations, locality model), out/rope_price.json (the inventor's G_copy and callgrind forwarding values, used only
as the inventor's own optimistic maxima and to reproduce the inventor's arithmetic), the atlas via synth/tools.py
(vocab/prices.md), research/cost-map/results/block-costs.tsv (x1 and per-block maxima), and instruction counts read
from the shipped assembly (objdump -d of /home/user/scratch/pic/arms/base/target-default/release/examples/pic_call,
eliminate_narrow_bm8_avx2 at 0x64980-0x64e50, pin 10ffe9de12b6; addresses in SHIPPED_ASM below).

Separation: instruction counts come from the assembly (shipped) or a written instruction sequence (V4); branch
misses from the checker's predictor models; times only from atlas prices and the i9 clock. Nothing here is a wall
time. Ceilings take every removed cost at the inventor's own maximum and every added cost at its floor; estimates
take central values.

    python3 jlr_price.py
"""
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
sys.path.insert(0, str(INV / "synth"))
import tools as T  # noqa: E402

A = T.atlas()
NS = {k: float(v["ns_10t"]) for k, v in A.items() if "ns_10t" in v}
CYC = 1 / 4.881                  # ns a cycle at the 10-worker clock (map/prices.md:65)
UOP = CYC / 4                    # Skylake-core allocation is 4 fused uops a cycle (i9-10900K, Comet Lake)
MISS = NS["branch_miss"]
X1 = dict(steps=2_668_970, puts=1_647_746, put_bytes=32_908_218)
BAR = 10.58

# shipped BM8 forwarding/join section, instructions a step by path (objdump addresses)
SHIPPED_ASM = dict(
    common=5,      # 64b00 cmpl $0,0x8(%rsp); 64b05/64b0a/64b0f three spills; 64b14 je (callgrind line 2093)
    wx0=3,         # 64bb1 xor; 64bb3 mov 0xc(%rsp); 64bb7 jmp
    wy_test=3,     # 64b1a mov 0xc(%rsp); 64b1f test; 64b22 je (line 2095)
    wy0=2,         # 64bb9 xor; 64bbb mov 0x8(%rsp)
    inline=31,     # 64b28 .. 64baf: tests n>32, m>32, end>limit, decode, 2 vmovups loads, 2 stores, handle, stop
    cold_pre=6,    # tests up to the taken ja (4 for n>32, 6 for m>32, 15 for end>limit; most cold joins are n or m)
    cold_call=11,  # 64d6f .. 64d9d: spills, lea, vzeroupper, call, reloads, jmp
    cold_body=115, # put_cold_bm8 inclusive Ir a cold join (callgrind 93389/805, 55803/484, 65981/583 = 116.0/115.3/113.2)
)
# V4 in-loop sequence (written out in the check file): 2 word loads, m/n decode 4, s 1, s_eff (xor, mov,
# test/cmovz x2) 6, escape test 2, h 3, fwd 2, word select 2, log slot 2 (two 4 B stores; packing into one 8 B store
# costs 2 more instructions; never an 8 B reload of the two spilled 4 B halves, which blocks store forwarding),
# cnt 2 (cmp/sbb), stop 1, failed 2 = 29, plus the 3 existing spills = 32; tight = 30 with BMI2 shrx and no new
# spill, central 33 (one new spill/reload for the log base or cnt), loose 37 (four)
V4_LOOP = dict(tight=30, central=33, loose=37)
# replay a log entry: inline = load 1, split 2, decode 4 (2 with BMI2), pa/pb 4, two class tests 4, end 2,
# 2 loads + 2 stores + lea 5, stop 1, loop 3 (the end>limit test is redundant after a successful loop); cold = the
# decode/tests 14 + call block 11 + put_cold_bm8 115
REPLAY = dict(inline=(22, 24, 26), cold=(130, 140, 150))
IPC_REAL = (4.0, 3.5, 3.0)         # floor (allocation width), central, pessimistic for the throughput-bound replay


def load(p):
    return json.loads((HERE / p).read_text())


def main():
    chk = load("out/jlr_check.json")["pooled"]
    cache = load("out/jlr_cache.json")["pooled"]
    inv = load("out/rope_price.json")
    rows = [r for r in csv.DictReader(open(INV.parents[2] / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
            if int(r["puts"]) > 0]
    max_puts = max(int(r["puts"]) for r in rows)
    out = {}
    print(f"prices: branch_miss {MISS} ns, cycle {CYC:.4f} ns, uop floor {UOP:.4f} ns, first touch "
          f"{T.FLOORS['first_touch'] / T.N['n'] * 1e6:.4f} ns/B")
    for tag in ("x1", "dev"):
        p = chk[tag]
        steps_s, joins_s = p["steps"], p["joins"]
        ex = p["branches"]["exec_shipped"]
        wx0 = steps_s - ex["fy"]
        wy0 = ex["fy"] - joins_s
        inl, cold = p["inline"], p["cold"]
        if tag == "x1":
            ss, sp = X1["steps"] / steps_s, X1["puts"] / joins_s
        else:
            ss = sp = 233 / 8
        steps, joins = steps_s * ss, joins_s * sp
        a = SHIPPED_ASM
        sec = (a["common"] * steps_s + a["wx0"] * wx0 + (a["wy_test"] + a["wy0"]) * wy0
               + (a["wy_test"] + a["inline"]) * inl + (a["wy_test"] + a["cold_pre"] + a["cold_call"] + a["cold_body"]) * cold)
        sec_step = sec / steps_s
        fwd_lines_step = (a["common"] * steps_s + a["wy_test"] * (steps_s - wx0)) / steps_s
        # ---- branch misses (checker's predictors; net = whole V4 stream incl. replay minus shipped)
        net = {}
        gross = {}
        for pr in ("gshare16", "gshare14", "tage_lite"):
            s0, s1 = p["branches"][pr]["shipped"], p["branches"][pr]["v4"]
            net[pr] = (sum(s0.values()) - sum(s1.values())) / steps_s
            gross[pr] = (s0.get("fx", 0) + s0.get("fy", 0)) / steps_s
        fwd_net_ms = {k: v * steps * MISS / 1e6 for k, v in net.items()}
        reg = inv["regimes"][tag]
        G_copy = reg["G_copy"]
        fwd_cg = reg["fwd_miss"]["callgrind"]
        # ---- in-loop instruction change (positive = saving), priced at the allocation rate
        d_in = {k: sec_step - v for k, v in V4_LOOP.items()}
        d_in_ms = {k: v * steps * UOP / 1e6 for k, v in d_in.items()}
        # ---- replay
        rep = {}
        for i, lab in enumerate(("floor", "central", "pess")):
            ipc = IPC_REAL[i]
            rep[lab] = (inl * sp * REPLAY["inline"][i] + cold * sp * REPLAY["cold"][i]) / ipc * CYC / 1e6
        hz8 = p["hazards"]["blocked_le8"] * sp
        stlf = hz8 * 12 * CYC / 1e6                   # a blocked forward waits about 12 cycles for the commit
        rep["central"] += stlf
        rep["pess"] += 2 * stlf
        # ---- locality (checker's LRU model)
        lc = cache[tag]["ms"]
        c3 = cache[tag]["counts"]
        add3 = (c3["chain3.miss"][1] - c3["chain3.miss"][0]) * cache[tag]["scale"]
        seal_mid = add3 * 8.0 / 1e6                  # exposed share of an L3 hop beyond the seal's ~13 ns a node
        loop_mid = 0.5 * (lc["loop_gain_mlp"] + lc["loop_gain_exposed"])
        # ---- first touch of the log (fresh call, 10 workers, the largest block's log each)
        ft_pg = -(-8 * (max_puts + 1) // 4096)
        ft = 10 * ft_pg * 4096 * T.FLOORS["first_touch"] / T.N["n"]        # FLOORS is ms x1 over n bytes
        # ---- ledgers
        fwd_lines_floor = fwd_lines_step * steps * UOP / 1e6
        v4_loop_floor = V4_LOOP["tight"] * steps * UOP / 1e6
        ceiling = (G_copy + fwd_lines_floor + fwd_cg + lc["loop_gain_exposed"]
                   - v4_loop_floor - rep["floor"] - lc["seal_loss_mlp"])
        absolute = G_copy + fwd_lines_floor + fwd_cg + lc["loop_gain_exposed"] - 0 - 2.0 - lc["seal_loss_mlp"]
        fwd_mid = 0.5 * (fwd_net_ms["gshare14"] + fwd_net_ms["tage_lite"])
        est = fwd_mid + d_in_ms["central"] + loop_mid - rep["central"] - seal_mid - 0.5 * ft
        hi = fwd_net_ms["tage_lite"] + d_in_ms["tight"] + lc["loop_gain_exposed"] - rep["floor"] - lc["seal_loss_mlp"]
        lo = (fwd_net_ms["gshare16"] + d_in_ms["loose"] + lc["loop_gain_mlp"] - rep["pess"] - lc["seal_loss_exposed"]
              - ft)
        r = dict(steps=steps, joins=joins, mix=dict(wx0=wx0 / steps_s, wy0=wy0 / steps_s, inline=inl / steps_s,
                                                     cold=cold / steps_s),
                 shipped_section_instr_step=sec_step, fwd_lines_instr_step=fwd_lines_step, v4_loop_instr_step=V4_LOOP,
                 d_in_instr_step=d_in, d_in_ms=d_in_ms, fwd_gross_rate=gross, fwd_net_rate=net, fwd_net_ms=fwd_net_ms,
                 fwd_callgrind_gross_ms=fwd_cg, G_copy_inventor=G_copy, replay_ms=rep, replay_stlf_ms=stlf,
                 locality=dict(loop_gain=[lc["loop_gain_mlp"], lc["loop_gain_exposed"]],
                               seal_loss=[lc["seal_loss_mlp"], lc["seal_loss_exposed"]], seal_mid=seal_mid,
                               loop_mid=loop_mid),
                 first_touch_ms=ft, first_touch_pages_per_worker=ft_pg, fwd_lines_floor_ms=fwd_lines_floor,
                 v4_loop_floor_ms=v4_loop_floor, ceiling=ceiling, absolute_bound=absolute, est=est, est_range=[lo, hi],
                 inventor=reg["bodies"]["V4_join_log_replay"])
        out[tag] = r
        print(f"[{tag}] steps {steps:,.0f} joins {joins:,.0f}; mix wx0 {r['mix']['wx0']:.3f} wy0 {r['mix']['wy0']:.3f} "
              f"inline {r['mix']['inline']:.3f} cold {r['mix']['cold']:.3f}")
        print(f"   inventor (reproduced from its json): ceiling {r['inventor']['ceiling']:.3f} est {r['inventor']['est']:.3f}"
              f" = 0.5 x G_copy {G_copy:.3f} + fwd + ... ; log floor {r['inventor']['log_floor']:.3f}")
        print(f"   shipped section {sec_step:.2f} instr/step (FWD lines {fwd_lines_step:.2f}); V4 loop {V4_LOOP} -> change "
              + ", ".join(f"{k} {v:+.2f}/step {d_in_ms[k]:+.2f} ms" for k, v in d_in.items()))
        print(f"   forwarding misses: gross {', '.join(f'{k} {v:.3f}' for k, v in gross.items())} /step; net (whole V4 "
              f"stream) {', '.join(f'{k} {v:.3f}/step = {fwd_net_ms[k]:.2f} ms' for k, v in net.items())}; "
              f"callgrind-transfer gross {fwd_cg:.2f} ms")
        print(f"   replay floor {rep['floor']:.2f} central {rep['central']:.2f} (STLF {stlf:.2f}) pess {rep['pess']:.2f} ms")
        print(f"   locality: loop gain {lc['loop_gain_mlp']:.2f}-{lc['loop_gain_exposed']:.2f} (mid {loop_mid:.2f}); seal-walk "
              f"loss {lc['seal_loss_mlp']:.2f}-{lc['seal_loss_exposed']:.2f} (mid {seal_mid:.2f}); first touch {ft:.2f} "
              f"({ft_pg} pages/worker)")
        print(f"   CEILING {ceiling:.2f} = G_copy {G_copy:.2f} + FWD lines {fwd_lines_floor:.2f} + fwd {fwd_cg:.2f} + loop "
              f"locality {lc['loop_gain_exposed']:.2f} - V4 loop floor {v4_loop_floor:.2f} - replay floor {rep['floor']:.2f}"
              f" - seal locality {lc['seal_loss_mlp']:.2f}; absolute bound (V4 loop free, replay 2.0) {absolute:.2f}")
        print(f"   ESTIMATE {est:+.2f} ms (range {lo:+.2f} .. {hi:+.2f})")
    (HERE / "out").mkdir(exist_ok=True)
    (HERE / "out/jlr_price.json").write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
