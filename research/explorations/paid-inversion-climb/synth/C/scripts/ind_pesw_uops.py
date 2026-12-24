#!/usr/bin/env python3
"""ind_pesw_uops.py: charged ceiling and realistic saving of IND-1 PES-W on the actual host, build-free.

The i9 is an i9-10900K (Comet Lake-S, a Skylake core: map/prices.md:14, stops-a.md:32): 4-wide rename and
retire (fused-domain uops), one store-data port (port 4), two load ports, 32 KiB L1d, 256 KiB L2. The
inventor priced added instructions at a 6-wide floor (IPC 6) with two store-data ports, which is not this
core (vocab/prices.md:115-116 already says "a 4-wide core").

Shipped side (measured, deterministic): callgrind per-line Ir and Bc of eliminate_narrow_bm8_avx2
(out_scratch_flat.rs:2060-2245, NarrowArena accessors inlined) on the three calibration blocks
(/home/user/scratch/pic/calib/cg-b{1,51,379}.out, via ind_cgsplit.parse). Fused-domain uops of the hot
step = Ir - Bc (every conditional branch is macro-fused with its cmp/test on Skylake; an upper bound on
BM8's uops, so it favours PES-W). The cold join (put_cold_bm8 + copy, :2640-2760) is identical in both.

PES-W side (listed, PRICED): one D = 2 step as specified (unified side-s move with hoisted anchors and the
DUMMY unlink, branch-free join, TailWindow with refill) plus the two repairs the check found necessary
(C2 select for a cached head the step rewrites; two u16 anchor loads instead of the u32 one). FLOOR
listing: BMI2 (shrx/andn/rorx), unpacked aw/bw/wx/wy, flags reused where the order allows, every cmp/test
+ jcc fused, NO spills (impossible at D = 2: 16 loop-carried values plus >= 6 temporaries against 15
GPRs, so the floor is optimistic). PLAIN listing adds the spill traffic that pressure forces.

    python3 ind_pesw_uops.py
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ind_cgsplit import BLOCKS, parse  # noqa: E402

STEPS_X1 = 2_668_970          # elimination steps over the 233 Open blocks (map/prices.md:52)
GHZ = 4.881                   # ten-thread all-core clock (vocab/prices.md rand_hop_l1_32k)
MISS_NS = 3.65                # branch_miss, ns at ten threads (vocab/prices.md)
REMOVED = {"b1": 0.762, "b51": 0.833, "b379": 0.815}   # kind + empty Bcm a step (ind_cgbranch.py)

# (item, PES-W floor uops, what BM8 spends on the same function, comment)
PESW_FLOOR = [
    ("w = min(aw,bw); flags gt (CF), eq (ZF) kept in setcc regs", 5),
    ("range guard (lea, cmp+jae) and left -= w", 3),
    ("x == y exit (cmp+je)", 1),
    ("P, base, pP = gt-selects of (y,x), (x,y), (W1A,W0A) (mov+cmov each)", 6),
    ("side offset A_s = A + 4*gt (zero-extended flag, lea)", 2),
    ("back exit pP == base (cmp+je)", 1),
    ("C1: W_s1 = gt ? W1B : W0B (mov+cmov) and base == W_s1 (cmp+je)", 3),
    ("anchor loads prev(base,s), next(base,s): base16 (shl) + 2 u16 loads", 3),
    ("Qa = eq ? prev(base,s) : base (test, mov, cmov)", 3),
    ("node offsets P16, pP16, Qa16, nq16 (shl each)", 4),
    ("stores next(pP,s)=0, next(Qa,s)=P, prev(nq,s)=P", 3),
    ("store link(P,s) = Qa | nq<<16 (shlx, or, store)", 3),
    ("store ww(P) = w | word<<32 (shlx, or, store)", 3),
    ("eq unlink next(eq ? W1A : DUMMY, 1) = 0 (mov, test, cmov, shl, store)", 5),
    ("join operands m, n, pa, pb (shrx, shrx, andn, andn)", 4),
    ("join: two 32 B loads (every step)", 2),
    ("cold guard: both (min trick 3), big = max(m,n) > 32 (5), end (2), over (2), combine+jnz (2)", 14),
    ("p2 = both ? stop+m : stop (lea, test, cmov)", 3),
    ("join: two 32 B stores (every step; junk on empty steps)", 2),
    ("word = both ? ((m+n)<<19 | stop) : (wx | wy) (shl, or, mov, or, test, cmov)", 6),
    ("stop = both ? end : stop (test, cmov)", 2),
    ("C2: for t in 0,1: if W_tA == P, cached head := (w, word) (cmp, cmov x2 sides, packed head)", 4),
    ("tails side 0: x, aw (aw-bw | head), wx (head >> 32) selects", 8),
    ("tails side 1: lt flag, y, bw (bw-aw | head), wy selects", 10),
    ("window refill+shift side 0: prev(W0B,0) load, ww(W0B) load, shl, 3 cmov", 6),
    ("window refill+shift side 1: same", 6),
    ("window flag tests (2) ", 1),
    ("loop branch (test left + jnz; failed exits from the cold path)", 1),
]
SPILLS = [
    ("spill traffic, D = 2: about 7 values over 15 GPRs; loop-carried ones updated every step pay a load "
     "and a store, read-only ones a micro-fused load (estimate)", 10),
]


def bm8_hot():
    out = {}
    for b, c in BLOCKS.items():
        acc = parse(b)
        st = c["steps"]
        ir = sum(v[0] for (f, l), v in acc.items() if f == "out_scratch_flat.rs" and 2060 <= l <= 2245)
        bc = sum(v[1] for (f, l), v in acc.items() if f == "out_scratch_flat.rs" and 2060 <= l <= 2245)
        cold = sum(v[0] for (f, l), v in acc.items() if f == "out_scratch_flat.rs" and 2640 <= l <= 2760)
        out[b] = dict(ir=ir / st, bc=bc / st, uops=(ir - bc) / st, cold=cold / st)
    return out


def ms_per_uop_step(ipc):
    return (1.0 / ipc) / GHZ * STEPS_X1 / 1e6     # ns a step -> ms x1


def main():
    hot = bm8_hot()
    print("BM8 hot step (callgrind, lines 2060-2245):")
    for b, h in hot.items():
        print(f"   {b}: Ir {h['ir']:.2f}/step, cond. branches {h['bc']:.2f}/step, fused uops <= {h['uops']:.2f}/step;"
              f" cold join path (identical in PES-W) {h['cold']:.2f} Ir/step")
    bm8_uops = max(h["uops"] for h in hot.values())          # the most favourable to PES-W
    floor = sum(u for _i, u in PESW_FLOOR)
    plain = floor + sum(u for _i, u in SPILLS)
    print(f"\nPES-W D=2 step: FLOOR listing {floor} fused uops (no spills); PLAIN {plain} (with spills)")
    for item, u in PESW_FLOOR:
        print(f"   {u:3d}  {item}")
    for item, u in SPILLS:
        print(f"   {u:3d}  {item}")
    d_floor, d_plain = floor - bm8_uops, plain - bm8_uops
    print(f"\nadded uops a step over BM8 (BM8 taken at its most favourable {bm8_uops:.2f}): "
          f"floor +{d_floor:.1f}, plain +{d_plain:.1f} (inventor: +25 floor / +35 realistic instructions)")

    rm_ceil = REMOVED["b51"] * MISS_NS * STEPS_X1 / 1e6
    rm_mean = sum(REMOVED.values()) / 3 * MISS_NS * STEPS_X1 / 1e6
    c1 = 0.0006 * (MISS_NS + 2 * 3.91) * STEPS_X1 / 1e6     # C1 reload: mispredict + 2 dependent L2 hops
    back = 0.00044 * (MISS_NS + 2 * 3.91) * STEPS_X1 / 1e6
    print(f"\nremoved mispredicts: ceiling pool 0.833/step = {rm_ceil:.2f} ms x1, mean 0.803/step = {rm_mean:.2f}")
    print(f"rare exits: C1 reloads (0.0006/step at D=2) {c1:.3f} ms, back exits (0.00044) {back:.3f} ms")
    print("\nprices of one added fused uop a step: IPC 6 (inventor floor) %.4f, IPC 4 (this core's floor) %.4f, "
          "IPC 3.6 %.4f, IPC 3.17 %.4f ms x1" % tuple(ms_per_uop_step(i) for i in (6, 4, 3.6, 3.17)))

    def net(removed, added, ipc):
        return removed - added * ms_per_uop_step(ipc) - c1 - back

    print("\nreproduction of the inventor's arithmetic (their counts, their prices):")
    print(f"   ceiling: 8.11 - 25 x IPC6 - 0.05 - 0.004 = {rm_ceil - 25 * ms_per_uop_step(6) - 0.0452 - 0.0043:.2f}"
          f"  (inventor 5.78)")
    print(f"   realistic: 7.82 - 35 x IPC3.6 - 0.05 = {rm_mean - 35 * ms_per_uop_step(3.6) - 0.0452 - 0.0043:.2f}"
          f"  (inventor 2.47)")
    print("their counts at this core's floor (IPC 4): ceiling %.2f; at IPC 3.17 with +35: %.2f"
          % (net(rm_ceil, 25, 4), net(rm_mean, 35, 3.17)))
    print("\ncharged on this core with the listed body:")
    print(f"   CEILING (floor listing, IPC 4, ceiling pool): {net(rm_ceil, d_floor, 4):+.2f} ms x1")
    print(f"   realistic (floor listing): IPC 3.6 {net(rm_mean, d_floor, 3.6):+.2f}, IPC 3.17 {net(rm_mean, d_floor, 3.17):+.2f}")
    print(f"   realistic (plain listing): IPC 3.6 {net(rm_mean, d_plain, 3.6):+.2f}, IPC 3.17 {net(rm_mean, d_plain, 3.17):+.2f}")
    be = rm_ceil / ms_per_uop_step(4)
    print(f"   break-even added uops at the IPC-4 floor and the ceiling pool: {be:.1f} a step "
          f"(the floor listing adds {d_floor:.1f})")
    # the whole elimination mispredict pool at zero added cost (class-2 bound)
    for b in ("b1", "b51", "b379"):
        pass
    print(f"   every elimination mispredict removed at zero cost (0.892/step, b51 incl. guard and cold path): "
          f"{0.892 * MISS_NS * STEPS_X1 / 1e6:.2f} ms x1 < bar 10.58")


if __name__ == "__main__":
    main()
