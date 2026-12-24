#!/usr/bin/env python3
"""ind_pesw_uops.py: charged ceiling and realistic saving of IND-1 PES-W on the actual host, build-free.

The i9 is an i9-10900K (Comet Lake-S, a Skylake core: map/prices.md:14, stops-a.md:32): 4-wide rename and
retire (fused-domain uops), one store-data port (port 4), two load ports, 32 KiB L1d, 256 KiB L2. The
inventor priced added instructions at a 6-wide floor (IPC 6) with two store-data ports, which is not this
core (vocab/prices.md:115-116 already says "a 4-wide core").

Shipped side (measured, deterministic): callgrind per-line Ir and Bc of eliminate_narrow_bm8_avx2
(out_scratch_flat.rs:2060-2245, NarrowArena accessors inlined) on the three calibration blocks
(/home/user/scratch/pic/calib/cg-b{1,51,379}.out, via ind_cgsplit.parse). Fused-domain uops of the hot
step = Ir - Bc (every conditional branch macro-fused with its cmp/test on Skylake; this equals
BM8's uops only if no instruction is multi-uop; the PES-W listings are made on the same basis, every
cmp/test + jcc macro-fused and every store, load and load-op one fused uop, so unlamination rules move
both sides alike). The cold join (put_cold_bm8 + copy, :2640-2760) is identical in both.

PES-W side (listed, PRICED): one D = 2 step as specified (unified side-s move with hoisted anchors and the
DUMMY unlink, branch-free join, TailWindow with refill) plus the two repairs the check found necessary
(C2 select for a cached head the step rewrites; two u16 anchor loads instead of the u32 one). FLOOR
listing: BMI2 (shrx/andn/rorx), unpacked aw/bw/wx/wy, flags reused where the order allows, every cmp/test
+ jcc fused, NO spills (impossible at D = 2: 16 loop-carried values plus >= 6 temporaries against 15
GPRs, so the floor is optimistic). PLAIN listing adds the spill traffic that pressure forces.

    python3 ind_pesw_uops.py
"""
import os
import re
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from ind_cgsplit import BLOCKS, CAL  # noqa: E402

UNIDENTIFIED = {}


def parse(block):
    """Per-(file, line) self cost (Ir, Bc, Bcm). A corrected copy of ind_cgsplit.parse: that parser credits
    each file's '<counts for unidentified lines in FILE>' row to the file's last annotated line
    (out_scratch_flat.rs:2738, inside the cold range 2640-2760), and, when callgrind_annotate's hash order
    puts the 'files could not be found' list after that file, the list's rows as well (seen: +48,054 Bcm on
    line 2738 in one of six runs). Here the file context ends at every separator, unidentified rows are
    kept apart, and Perl's hash order is pinned."""
    env = dict(os.environ, PERL_HASH_SEED="0", PERL_PERTURB_KEYS="0")
    out = subprocess.run(["callgrind_annotate", "--auto=yes", "--context=0", "--show=Ir,Bc,Bcm",
                          f"{CAL}/cg-{block}.out"], capture_output=True, text=True, env=env).stdout
    cur, line, acc = None, None, {}
    num = r"([\d,]+|\.)"
    pat = re.compile(r"^\s*" + num + r"(?:\s+\([^)]*\))?\s+" + num + r"(?:\s+\([^)]*\))?\s+" + num +
                     r"(?:\s+\([^)]*\))?\s(.*)$")
    unid = {}
    for t in out.splitlines():
        m = re.match(r"-- Auto-annotated source: (.*)", t)
        if m:
            cur, line = m.group(1).rsplit("/", 1)[-1], None
            continue
        if t.startswith("The following files"):
            cur, line = None, None
            continue
        if t.startswith("-----"):
            line = None                       # a separator ends the line context (rows need a new marker)
            continue
        m = re.match(r"-- line (\d+) -", t)
        if m:
            line = int(m.group(1))
            continue
        m = pat.match(t)
        if m and cur and line is not None:
            rest = m.group(4).strip()
            v = [0 if g == "." else int(g.replace(",", "")) for g in m.groups()[:3]]
            if rest.startswith("<counts for unidentified lines"):
                unid[cur] = v
                continue
            if rest.startswith("=>"):
                continue                      # inclusive cost of a call: not self cost
            a = acc.setdefault((cur, line), [0, 0, 0])
            for i in range(3):
                a[i] += v[i]
    UNIDENTIFIED[block] = unid
    return acc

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
# TIGHT listing: the same body with the most flag and value reuse I can find (the side difference dA = aw - bw
# sets the flags the tail and window selects use; one min(wx, wy) gives `both`; t = m + n is shared by end and
# the joined word). Still no spills.
PESW_TIGHT = [
    ("cmp aw,bw; w = min (mov, cmova); gt, eq (seta, sete)", 5),
    ("range guard (lea, cmp+jae); left -= w macro-fused with the loop jnz", 3),
    ("x == y exit (cmp+je)", 1),
    ("P, base, pP selects (mov+cmov each)", 6),
    ("side base A_s = A + 4*gt (movzx, lea)", 2),
    ("back exit pP == base (cmp+je)", 1),
    ("C1 at D = 2: W_s1 select (mov, cmov), base == W_s1 (cmp+je)", 3),
    ("base16 (shlx) + two u16 anchor loads", 3),
    ("Qa = eq ? prev(base,s) : base (test, mov, cmov)", 3),
    ("P16, pP16, Qa16, nq16 (shlx each)", 4),
    ("next(pP,s)=0, next(Qa,s)=P, prev(nq,s)=P", 3),
    ("link(P,s) = Qa | nq<<16 (shlx, or, store)", 3),
    ("ww(P) = w | word<<32 (shlx, or, store)", 3),
    ("eq unlink at eq ? W1A : DUMMY (mov, test, cmov, shlx, store)", 5),
    ("m, n, pa, pb (shrx, shrx, bzhi, bzhi)", 4),
    ("two 32 B loads", 2),
    ("t = m+n, end = stop+t (lea, lea)", 2),
    ("both = min(wx,wy) != 0 (mov, cmp, cmova, test) and guard (m|n) > 32 | end > limit (mov, or, cmp, "
     "setcc x2, or+jnz)", 10),
    ("p2 = both ? stop+m : stop (lea, cmov)", 2),
    ("two 32 B stores", 2),
    ("word = both ? (t<<19 | stop) : (wx | wy) (shlx, or, mov, or, cmov)", 5),
    ("stop = both ? end : stop (cmov)", 1),
    ("C2: cached head := ww(P) where W_tA == P (cmp, cmove; both sides)", 4),
    ("dB = bw - aw, dA = aw - bw (mov, sub x2; the second sets the flags of cmp aw,bw)", 4),
    ("side 0 tails: x' (cmovbe), aw' (mov, cmova), wx' (rorx, cmovbe)", 5),
    ("side 1 tails: y' (cmovae), bw' (mov, cmovb), wy' (rorx, cmovae)", 5),
    ("side 0 window: shlx W0B, ww(W0B) u64 load, prev(W0B,0) u16 load, 3 cmov", 6),
    ("side 1 window: the same", 6),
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
        coldbc = sum(v[1] for (f, l), v in acc.items() if f == "out_scratch_flat.rs" and 2640 <= l <= 2760)
        un = UNIDENTIFIED[b].get("out_scratch_flat.rs", [0, 0, 0])
        out[b] = dict(ir=ir / st, bc=bc / st, uops=(ir - bc) / st, cold=cold / st, coldbc=coldbc / st,
                      unid=un[0] / st)
    return out


def ms_per_uop_step(ipc):
    return (1.0 / ipc) / GHZ * STEPS_X1 / 1e6     # ns a step -> ms x1


def bm8_bcm():
    out = {}
    for b, c in BLOCKS.items():
        acc = parse(b)
        st = c["steps"]
        out[b] = sum(v[2] for (f, l), v in acc.items()
                     if f == "out_scratch_flat.rs" and (2060 <= l <= 2245 or 2640 <= l <= 2760)) / st
    return out


def main():
    hot = bm8_hot()
    bcm = bm8_bcm()
    print("1. BM8, the shipped step (callgrind, corrected parse; lines 2060-2245 hot, 2640-2760 cold join):")
    for b, h in hot.items():
        print(f"   {b}: hot Ir {h['ir']:.2f}, Bc {h['bc']:.2f}, fused uops ~ {h['uops']:.2f} a step; cold join "
              f"{h['cold']:.2f} Ir a step (identical in PES-W); out_scratch_flat.rs counts without a line "
              f"('unidentified', location unknown) {h['unid']:.2f} Ir a step; hot + cold Bcm {bcm[b]:.3f} a step")
    bm8_uops = max(h["uops"] for h in hot.values())          # the most favourable to PES-W
    floor = sum(u for _i, u in PESW_FLOOR)
    plain = floor + sum(u for _i, u in SPILLS)
    tight = sum(u for _i, u in PESW_TIGHT)
    nohd = tight - 4        # TIGHT without the cached heads and C2: ww(W_tA) is loaded after the stores, at an
    #                         address known a step ahead (same loads and selects, the 4 C2 uops go)
    print(f"\n2. PES-W D=2 step, listed in fused-domain uops (no spills unless stated):")
    print(f"   FLOOR listing {floor}; PLAIN (FLOOR + spills) {plain}; TIGHT {tight}; TIGHT-noHD {nohd}")
    for item, u in PESW_TIGHT:
        print(f"   {u:3d}  {item}")
    print("   FLOOR items (less flag reuse):")
    for item, u in PESW_FLOOR:
        print(f"   {u:3d}  {item}")
    for item, u in SPILLS:
        print(f"   {u:3d}  {item}")
    win_only = 3 + 4 + 12          # C1 select+test, C2 selects, the two refills
    print(f"   cross-check: L192 arm L (branchless type/equality/empty step, no window) measured Ir 128.0 vs 87.7 "
          f"= +40.3 a step; TIGHT minus its window-only items ({win_only}) adds +{tight - bm8_uops - win_only:.1f}")

    rm_ceil = REMOVED["b51"] * MISS_NS * STEPS_X1 / 1e6
    rm_mean = sum(REMOVED.values()) / 3 * MISS_NS * STEPS_X1 / 1e6
    c1 = 0.0006 * (MISS_NS + 2 * 3.91) * STEPS_X1 / 1e6     # C1 reload: mispredict + 2 dependent L2 hops
    back = 0.00044 * (MISS_NS + 2 * 3.91) * STEPS_X1 / 1e6

    def net(removed, added, ipc):
        return removed - added * ms_per_uop_step(ipc) - c1 - back

    print(f"\n3. Removed pool: ceiling 0.833 a step = {rm_ceil:.2f} ms x1, mean 0.803 = {rm_mean:.2f}; rare exits: "
          f"C1 reloads {c1:.3f}, back exits {back:.3f} ms x1")
    print("   one added fused uop a step costs: IPC 6 (inventor) %.4f, IPC 4 (this core's floor) %.4f, IPC 3.6 %.4f, "
          "IPC 3.17 %.4f ms x1" % tuple(ms_per_uop_step(k) for k in (6, 4, 3.6, 3.17)))
    print(f"   inventor's arithmetic reproduced: ceiling 8.11 - 25 at IPC 6 = "
          f"{rm_ceil - 25 * ms_per_uop_step(6) - 0.0452 - 0.0043:.2f} (5.78 claimed); realistic 7.82 - 35 at IPC 3.6 = "
          f"{rm_mean - 35 * ms_per_uop_step(3.6) - 0.0452 - 0.0043:.2f} (2.47 claimed)")
    print(f"   their counts at this core's floor: ceiling {net(rm_ceil, 25, 4):.2f}; realistic at IPC 3.17 "
          f"{net(rm_mean, 35, 3.17):.2f}")
    print(f"   break-even added uops (IPC 4, ceiling pool): {rm_ceil / ms_per_uop_step(4):.1f} a step")

    print("\n4. PRICED (vocab prices: 3.65 ns a mispredict; added uops at this core's issue floor or realistic IPC):")
    print("   listing        added  CEILING(IPC4,0.833)  realistic(IPC3.6,0.803)  realistic(IPC3.17,0.803)")
    for name, u in (("TIGHT-noHD", nohd), ("TIGHT", tight), ("FLOOR", floor), ("PLAIN", plain)):
        d = u - bm8_uops
        print(f"   {name:12s} {d:+6.1f}  {net(rm_ceil, d, 4):+19.2f}  {net(rm_mean, d, 3.6):+23.2f}  "
              f"{net(rm_mean, d, 3.17):+24.2f}")

    print("\n5. Sensitivities (UNKNOWN class):")
    for name, r in (("gshare-16 model", 0.562), ("TAGE model", 0.574)):
        pool = r * MISS_NS * STEPS_X1 / 1e6
        print(f"   removable pool under the {name} (ind_pesw_predictors.py, x1 pooled) {r:.3f} a step = {pool:.2f} ms:"
              f" CEILING (TIGHT-noHD) {net(pool, nohd - bm8_uops, 4):+.2f}; realistic (TIGHT, IPC 3.6) "
              f"{net(pool, tight - bm8_uops, 3.6):+.2f}")
    td = 0.28 * 97.617 / 1.2112 / GHZ          # induction topdown: 28% of slots bad speculation (live.md:411)
    pool_td_c = REMOVED["b51"] * td * STEPS_X1 / 1e6
    pool_td_m = sum(REMOVED.values()) / 3 * td * STEPS_X1 / 1e6
    print(f"   mispredict price from the induction topdown (28% of 97.617 cycles at 1.2112 misses a step, 0.5.33): "
          f"{td:.2f} ns; pool {pool_td_c:.2f} / {pool_td_m:.2f} ms; CEILING (TIGHT-noHD) "
          f"{net(pool_td_c, nohd - bm8_uops, 4):+.2f}; realistic (TIGHT, IPC 3.6) {net(pool_td_m, tight - bm8_uops, 3.6):+.2f}")
    print(f"   every elimination mispredict (hot + cold, {max(bcm.values()):.3f} a step) removed at zero cost: "
          f"{max(bcm.values()) * MISS_NS * STEPS_X1 / 1e6:.2f} ms at 3.65 ns, "
          f"{max(bcm.values()) * td * STEPS_X1 / 1e6:.2f} ms at {td:.2f} ns (bar 10.58)")
    cold_uops = min(h["cold"] - h["coldbc"] for h in hot.values())
    unid = min(h["unid"] for h in hot.values())
    print("   non-additive bound: BM8's in-situ step time minus PES-W's issue time (no latency, no stall):")
    for lab, u, ipc in (("TIGHT-noHD at IPC 4 (floor)", nohd, 4), ("TIGHT-noHD + 6 spill uops at IPC 3.4", nohd + 6, 3.4),
                        ("PLAIN at IPC 3.4", plain, 3.4)):
        for lab_c, extra in (("", 0.0), (" + unidentified", unid)):
            t = (u + cold_uops + extra) / ipc / GHZ + 0.05 * MISS_NS   # residual guard/cold mispredicts ~0.05 a step
            row = "  ".join(f"BM8 {tb} ns: {(tb - t) * STEPS_X1 / 1e6:+6.2f}" for tb in (6.8, 7.8, 9.2))
            print(f"      {lab + lab_c:44s} PES-W {t:.2f} ns a step;  {row} ms x1")


if __name__ == "__main__":
    main()
