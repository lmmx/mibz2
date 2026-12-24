#!/usr/bin/env python3
"""INV1 cell mtf: the charged bound on any exact body for `Syms -> Runs` (build-free).

Three evidence classes, kept apart in the output:
- PRICED: the i9 PMU decomposition of the shipped `mtf_rle2` stage (research/cost-map/results/
  i9-stage-counters.json, v0.5.33, Wikidata x4, ten workers, direct route) per literal; the hot
  path's fused-domain uop accounting (hot-loop-chain-mtf-front/results/mca/hot-A.s, Skylake rules);
  the measured move-free oracle (mtf-dense-ranks-wikidata, dead-ends.tsv:196) and free-handoff
  oracles (dead-ends.tsv:252, :258) scaled to the stage table; the census of rare paths.
- PROVED (exhaustive): the lane-swap move body below equals the list move for every rank 0..31
  (a vpshufb/vperm2i128/vpor simulation on the identity list; the move is content-independent).
- UNKNOWN: the i9's un-lamination of indexed 3-operand VEX load-ops, and the i9 move share.

    python3 mtf_bound.py [--census F]   # F: mtf_census.py --json output (default: recompute)

Pins: stage table x1 ms (synth/tools.py STAGE_MS, release 0.5.35); captures per
../../../captures/MANIFEST.json (decoder origin/master 10ffe9de12b6).
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
ROOT = INV.parents[2]
sys.path.insert(0, str(INV / "synth"))
import tools as T  # noqa: E402

STAGE = T.STAGE_MS["mtf"]                 # 32.537 x1 ms
BAR = T.BAR_MS                            # 10.58
BUDGET = T.hole(["Syms"], ["Runs"])["budget_direct"]   # 21.96
LIT_X1 = 15_147_621                       # literals, Wikidata x1 records route (hot-loop journal census)
REC_X1 = 16_326_954                       # records, all x1 blocks (block-costs.tsv mtf_runs)
GHZ_10T = 4.881                           # i9 all-core clock at ten threads (vocab/prices.md rand_hop_l1_32k)
MISS_NS = 3.65                            # branch_miss, ten threads

# Shipped hot path (hot-A.s, 25 instructions) in Skylake fused-domain uops. `u` = un-laminated
# count (indexed 3-operand VEX load-op = 2; indexed RMW = 3), `f` = if every load-op stayed fused.
HOT = [  # (instruction, class, f, u)
    ("movzx s,[syms+q]", "symbol", 1, 1),
    ("cmp s,33 ; jae far", "move", 1, 1),
    ("shl s,6", "move", 1, 1),
    ("vpshufb a [rdx+r9-0x40]", "move", 1, 2),
    ("vpshufb b [rdx+r9-0x30]", "move", 1, 2),
    ("vpshufb c [rdx+r9-0x10]", "move", 1, 2),
    ("vpor", "move", 1, 1),
    ("vpshufb d [rdx+r9-0x20]", "move", 1, 2),
    ("vpor", "move", 1, 1),
    ("vmovd r10d,xmm2", "move", 1, 1),
    ("movzx c,r10b", "move", 1, 1),
    ("test w,w", "walk", 1, 1),
    ("tzcnt t2,w", "walk", 1, 1),
    ("blsr w,w", "walk", 1, 1),
    ("bzhi tot,after,t2", "walk", 1, 1),
    ("shrx tot,tot,tz", "walk", 1, 1),
    ("cmp tot,127 ; ja long", "walk", 1, 1),
    ("mov [out],tot8", "output", 1, 1),
    ("mov [out+1],c", "output", 1, 1),
    ("add out,2", "output", 1, 1),
    ("add [rsp+c*4+0x200],tot", "output", 2, 3),
    ("mov tz,t2", "walk", 1, 1),
    ("jmp", "walk", 1, 1),
]

# The cheapest exact branch-free move known for a 32-entry head on AVX2 without AVX-512:
# X = [f0 | f1] in one ymm, Y = lane swap of X (vperm2i128), row r = [a|c] and [b|d] (64 B);
# X' = vpshufb(X,[a|c]) | vpshufb(Y,[b|d]). Same rows as the shipped STEPS, regrouped by lane.
# (Prior art: #1238 attempt 1 `YMM_STEPS`, d5e95794, an untested i9 rescue; not new here.)
LANE_SWAP = [
    ("movzx s,[syms+q]", "symbol", 1, 1),
    ("cmp s,33 ; jae far", "move", 1, 1),
    ("shl s,6", "move", 1, 1),
    ("add s,steps (one-register row address)", "move", 1, 1),
    ("vperm2i128 Y,X,X,1", "move", 1, 1),
    ("vpshufb X1,X,[s]", "move", 1, 1),
    ("vpshufb Y1,Y,[s+32]", "move", 1, 1),
    ("vpor X,X1,Y1", "move", 1, 1),
    ("vmovd r10d,xmm(X)", "move", 1, 1),
    ("movzx c,r10b", "move", 1, 1),
]

ORACLE_MOVE_SHARE = 13.3 / 41.8          # mtf-dense-ranks-wikidata: front 41.8 ms, move-free 28.5 ms
FREE_PAIRS_MS = 2.3                      # dead-ends.tsv:252 at i9 stage prices (~1.7/256.95 ms x4 call)
FREE_BITMAPS_SHARE = 0.086               # hot-loop journal: everything after the front's Pass 1 = 0.086


def vpshufb(src, ctl):
    """AVX2 vpshufb on 32 bytes: per 128-bit lane, bit 7 zeroes, low 4 bits index the lane."""
    out = np.zeros(32, np.int64)
    for i in range(32):
        lane = 16 * (i // 16)
        c = int(ctl[i])
        out[i] = -1 if c & 0x80 else src[lane + (c & 15)]
    return out


def steps_row(nn):
    """The shipped STEPS row nn (runs.rs `steps()`): a, b, c, d as 16-byte controls."""
    Z = 0x80
    a, b, c, d = [0] * 16, [Z] * 16, [0] * 16, [Z] * 16
    for i in range(16):
        if nn < 16:
            a[i] = nn if i == 0 else (i - 1 if i <= nn else i)
            c[i] = i
        else:
            a[i] = Z if i == 0 else i - 1
            c[i] = Z if i == 0 else (i - 1 if i <= nn - 16 else i)
            if i == 0:
                b[i] = nn - 16
                d[i] = 15
    return a, b, c, d


def por(x, y):
    return np.where(x < 0, y, np.where(y < 0, x, -2))   # -2 flags a collision (never expected)


def check_moves():
    """Exhaustive over r in 0..31 on the identity list: shipped 4-shuffle body and the lane-swap body
    both equal the list move. Returns (ok_shipped, ok_lane_swap)."""
    ok_a = ok_b = True
    for r in range(32):
        lst = list(range(32))
        want = [lst[r]] + lst[:r] + lst[r + 1:]
        a, b, c, d = steps_row(r)
        f0, f1 = np.arange(16), np.arange(16, 32)
        # shipped: f0' = shuf(f0,a)|shuf(f1,b); f1' = shuf(f1,c)|shuf(f0,d) (xmm = one lane)
        sh = lambda s, k: vpshufb(np.concatenate([s, s]), np.array(k + k))[:16]  # noqa: E731
        nf0 = por(sh(f0, a), sh(f1, b))
        nf1 = por(sh(f1, c), sh(f0, d))
        got = np.concatenate([nf0, nf1]).tolist()
        ok_a &= got == want
        # lane swap: X = [f0|f1], Y = [f1|f0]; X' = shuf(X,[a|c]) | shuf(Y,[b|d])
        X = np.concatenate([f0, f1])
        Y = np.concatenate([f1, f0])
        X1 = vpshufb(X, np.array(a + c))
        Y1 = vpshufb(Y, np.array(b + d))
        got2 = por(X1, Y1).tolist()
        ok_b &= got2 == want
    return ok_a, ok_b


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--census")
    args = ap.parse_args()
    sc = json.loads((ROOT / "research/cost-map/results/i9-stage-counters.json").read_text())
    out = {}
    lit_x4 = 4 * LIT_X1
    print("== PRICED: i9 PMU decomposition of mtf_rle2 (v0.5.33, Wikidata x4, per literal)")
    for build in ("default", "jcc32"):
        for mode in ("10t_direct", "1t"):
            s = sc["builds"][build][mode]["roles"]["all"]["stages"]["mtf_rle2"]
            cyc = s["cycles_med"] / lit_x4
            ins = s["insns_med"] / lit_x4
            slots = s["retiring_pct"] / 100 * 4 * s["cycles_med"] / lit_x4
            miss = s["br_misses_med"] / lit_x4
            row = dict(cycles=round(cyc, 3), insns=round(ins, 2), retired_slots=round(slots, 2),
                       mispredicts=round(miss, 4), retiring=s["retiring_pct"], bad_spec=s["bad_spec_pct"],
                       be=s["be_bound_pct"], fe=s["fe_bound_pct"], ipc=s["ipc"])
            out[f"pmu_{build}_{mode}"] = row
            print(f"  {build:7s} {mode:10s} cycles/lit {cyc:6.3f} insns/lit {ins:5.2f} "
                  f"retired slots/lit {slots:5.2f} mispredicts/lit {miss:.4f}  TMA ret {s['retiring_pct']:.1f}% "
                  f"bad {s['bad_spec_pct']:.1f}% BE {s['be_bound_pct']:.1f}% FE {s['fe_bound_pct']:.1f}%")
    base = out["pmu_default_10t_direct"]
    ms_per_cycle_lit = STAGE / base["cycles"]          # x1 ms per cycle a literal (stage table)
    budget_cyc = BUDGET / ms_per_cycle_lit
    print(f"  stage {STAGE} ms x1 = {base['cycles']} cycles a literal -> {ms_per_cycle_lit:.3f} ms x1 per "
          f"cycle a literal; budget {BUDGET} ms = {budget_cyc:.3f} cycles a literal "
          f"(cut {base['cycles'] - budget_cyc:.2f} cycles, {100 * (1 - BUDGET / STAGE):.1f}%)")
    print(f"  ns a literal at 10t from the stage table: {STAGE * 1e6 / LIT_X1:.3f} "
          f"({STAGE * 1e6 / LIT_X1 * GHZ_10T:.2f} cycles at {GHZ_10T} GHz); a record {STAGE * 1e6 / REC_X1:.3f} ns")
    tma = {k: round(base["cycles"] * base[k] / 100 * ms_per_cycle_lit, 2) for k in ("retiring", "bad_spec", "be", "fe")}
    print(f"  stage ms x1 by TMA class: {tma}")
    out["tma_ms_x1"] = tma

    print("\n== PRICED: hot-path fused-domain uops (hot-A.s, Skylake rules)")
    for name, body in (("shipped", HOT), ("lane_swap", LANE_SWAP)):
        f = sum(x[2] for x in body)
        u = sum(x[3] for x in body)
        by = {}
        for _n, cls, _f, uu in body:
            by[cls] = by.get(cls, 0) + uu
        print(f"  {name:9s} fused (no un-lamination) {f}, un-laminated {u}, by class {by}")
        out[f"uops_{name}"] = dict(fused=f, unlaminated=u, by_class=by)
    hot_u = out["uops_shipped"]["unlaminated"]
    rare = base["retired_slots"] - hot_u
    print(f"  measured retired slots {base['retired_slots']} - hot path {hot_u} = {rare:.2f} slots a literal on "
          "rare paths (word crossings, far moves, long runs, bitmaps); consistent with un-lamination "
          "(without it the rare paths would need "
          f"{base['retired_slots'] - out['uops_shipped']['fused']:.2f})")
    move_u = out["uops_shipped"]["by_class"]["move"]
    lane_u = out["uops_lane_swap"]["by_class"]["move"]
    oracle_removed = move_u          # oracle: the move class replaced by the one byte load (symbol load kept as it)
    oracle_ms = ORACLE_MOVE_SHARE * STAGE
    ms_per_uop = oracle_ms / oracle_removed
    print(f"  move-free oracle (VM, one shuffle port, same uarch family): {ORACLE_MOVE_SHARE:.3f} of the front"
          f" = {oracle_ms:.2f} ms x1 for {oracle_removed} removed fused uops -> {ms_per_uop:.3f} ms x1 a uop a literal")
    tma_share = move_u / base["retired_slots"] * base["retiring"] / 100 + \
        (0.0142 + 0.007) / base["mispredicts"] * base["bad_spec"] / 100
    print(f"  i9 move share by retired slots + far-move mispredicts (upper estimate): {tma_share:.3f} "
          f"= {tma_share * STAGE:.2f} ms x1 (UNKNOWN; the VM oracle measured {ORACLE_MOVE_SHARE:.3f})")
    lane_save = (move_u - lane_u) * ms_per_uop
    v1f_save = 3 * ms_per_uop
    print(f"  lane-swap move: {move_u} -> {lane_u} move uops, saves {move_u - lane_u} -> {lane_save:.2f} ms x1; "
          f"V1f (one-register rows, 4 un-laminations - 1 add) saves 3 -> {v1f_save:.2f} ms x1")
    out.update(oracle_ms=round(oracle_ms, 2), ms_per_uop=round(ms_per_uop, 3), lane_swap_ms=round(lane_save, 2),
               v1f_ms=round(v1f_save, 2), move_share_upper=round(tma_share, 3))

    print("\n== PROVED (exhaustive, r = 0..31): move bodies equal the list move")
    ok_a, ok_b = check_moves()
    print(f"  shipped STEPS 4-shuffle body: {ok_a}; lane-swap body (vperm2i128 + 2 vpshufb + vpor): {ok_b}")
    out.update(proved_shipped=bool(ok_a), proved_lane_swap=bool(ok_b))

    print("\n== PRICED: rare paths from the census (x1 captures, per literal) and their mispredicts")
    if args.census:
        cen = json.loads(Path(args.census).read_text())
    else:
        tmp = HERE / "_census.json"
        subprocess.run([sys.executable, str(HERE / "mtf_census.py"), "--json", str(tmp)], check=True,
                       stdout=subprocess.DEVNULL)
        cen = json.loads(tmp.read_text())
        tmp.unlink()
    for tag in ("x1", "dev"):
        p = cen[tag]["per_literal"]
        events = p["word_cross"] + p["far_moves"] + p["long_runs"]
        print(f"  {tag}: word crossings {p['word_cross']}, far moves {p['far_moves']}, long runs {p['long_runs']}"
              f" -> {events:.4f} rare events a literal (i9 measured {base['mispredicts']} mispredicts a literal)")
        out[f"rare_{tag}"] = dict(word_cross=p["word_cross"], far=p["far_moves"], long=p["long_runs"])
    p = cen["x1"]["per_literal"]
    wc_ms = p["word_cross"] * LIT_X1 * MISS_NS / 1e6
    far_ms = (p["far_moves"] * 1.5) * LIT_X1 * MISS_NS / 1e6
    long_ms = (p["long_runs"] * 2) * LIT_X1 * MISS_NS / 1e6
    print(f"  at one mispredict an event (far 1.5, long 2): word crossings {wc_ms:.2f}, far moves {far_ms:.2f},"
          f" long runs {long_ms:.2f} ms x1; all bad speculation {tma['bad_spec']} ms x1")
    out.update(mispredict_ms=dict(word_cross=round(wc_ms, 2), far=round(far_ms, 2), long=round(long_ms, 2)))

    print("\n== Bound on any exact body for Syms -> Runs (x1 ms; bar {:.2f}, budget {:.2f})".format(BAR, BUDGET))
    # The stage is issue-bound (TMA retiring 74.9%, IPC 2.68, back end 11%): one fused-domain slot a
    # literal is a quarter cycle a literal at the 4-wide rename bound.
    ms_slot = 0.25 * ms_per_cycle_lit
    print(f"  price of one fused slot a literal: 0.25 cycle = {ms_slot:.3f} ms x1 (VM move-free oracle "
          f"cross-check {ms_per_uop:.3f})")
    held = out["uops_shipped"]["by_class"]["output"]          # 2 byte stores, cursor add, count RMW
    in_cell = base["retired_slots"] - held
    p = cen["x1"]["per_literal"]
    rare_events = p["word_cross"] + p["far_moves"] + p["long_runs"]
    floor = {"symbol load": 1, "move (best exact AVX2: lane swap)": lane_u,
             "walk (tzcnt, blsr, bzhi, shrx, fused cap check)": 5,
             "rare paths (5 slots an event, bitmaps free)": round(5 * rare_events, 3)}
    fl = sum(floor.values())
    slots_saved = in_cell - fl
    miss_net = max(0.0, wc_ms - ms_slot)       # branch-free crossing: >= one slot every literal
    ceiling = slots_saved * ms_slot + miss_net
    need_slots = (BAR - miss_net) / ms_slot
    move_needed = lane_u - (need_slots - slots_saved)
    print(f"  held output slots (records, cursor, counts; #3940 hold): {held}; in-cell slots {in_cell:.2f}")
    print(f"  in-cell floor {fl:.2f} slots: {floor}")
    print(f"  CEILING: ({in_cell:.2f} - {fl:.2f}) slots x {ms_slot:.3f} + net word-crossing mispredicts "
          f"{miss_net:.2f} = {ceiling:.2f} ms x1  (bar {BAR}: short by {BAR - ceiling:.2f})")
    print(f"  to reach the bar the move would need <= {move_needed:.2f} slots a literal (lane swap {lane_u}, "
          f"shipped {move_u}); AVX2 has no byte-granular cross-lane permute (vpermb is AVX-512 VBMI)")
    realistic = lane_save
    print(f"  realistic: lane swap alone {(move_u - lane_u) * ms_slot:.2f} (width price) / {lane_save:.2f} "
          f"(oracle price); V1f alone {3 * ms_slot:.2f} / {v1f_save:.2f} (contained in the lane swap)")
    print(f"  oracle cross-checks: move-free oracle {oracle_ms:.2f} (unreachable: one load); free (rank, run) "
          f"pairs 1.7 ms of 256.95 wall = {1.7 / 0.385:.1f} ms x1 (unreachable in this cell: input Syms fixed)")
    dv = cen["dev"]["per_literal"]
    print(f"  held-out (dev census): same per-literal floor; rare events {dv['word_cross'] + dv['far_moves'] + dv['long_runs']:.4f}"
          f" a literal; literals per n 1/{cen['dev']['rows_per_literal']:.3f} against 1/{cen['x1']['rows_per_literal']:.3f}"
          f" -> the same share of the mtf stage, {ceiling / STAGE:.3f}")
    out.update(ms_slot=round(ms_slot, 4), in_cell_slots=round(in_cell, 2), floor_slots=round(fl, 3),
               ceiling=round(ceiling, 2), move_slots_needed=round(move_needed, 2), realistic=round(realistic, 2),
               realistic_width=round((move_u - lane_u) * ms_slot, 2), ceiling_share_of_stage=round(ceiling / STAGE, 3))
    print("\n" + json.dumps(out))


if __name__ == "__main__":
    main()
