#!/usr/bin/env python3
"""Witness for synth/C/w-route-stop--verify-mechanisms.md: adversarial check of W1 (the 10 GB/s route STOP on
10t_direct, synth/C/w-feed-w-composition.md), lens MECHANISM SPACE.

Build-free: Python 3 only. Reads two immutable evidence bundles with `git show` (no fetch, no ref change; sha256
checked) and the claim's own witness output (out/w_composition.json). It prices every mechanism class that could cut
the fresh call and that the claim's family list omits or prices differently, then composes each with the claim's
realistic stack and ceilings.

Inputs
  * origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz (sha256 6239a09c...50fed8): the fresh public
    decode_parallel x4 call at ten threads on the i9 (insitu-10) and the W=10 fresh/populated page micro cells;
  * origin/evidence:pool-ideal-delivery/run-20261215T142829Z.tar.gz (sha256 d53a153b...fce0ef): #3437, the i9
    ideal-delivery diagnostic at ten unpinned threads (single and paired oracle arms), for measured super-additivity;
  * synth/C/scripts/out/w_composition.json: the claim's requirement, stack, coupling points;
  * constants below, each with the file:line it comes from.

Units. "real x1" = measured CPU ms of the 0.5.35 call / 4. "model x1" = the planner's units, 1 model ms = 0.38534 ms
wall (anchor); 1 real ms = 0.41261 ms wall (S proportional). The claim reports both conversions; so does this file.
Evidence classes: MEASURED (bundle), PRICED (counts x prices), ORACLE (a free removal, not a body), UNKNOWN.

Usage (repository root):
  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_mechanisms_classes.py
Outputs: scripts/out/verify_mechanisms_classes.json and .txt (also printed).
"""
import ast
import hashlib
import io
import json
import math
import os
import statistics
import subprocess
import sys
import tarfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
OUT = os.path.join(HERE, "out")

B_CTF = ("origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz",
         "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8",
         "run-20261223T164557Z/counts.jsonl")
B_PID = ("origin/evidence:pool-ideal-delivery/run-20261215T142829Z.tar.gz",
         "d53a153bbcd247bc3cd38dfc697f11aa0a7f7f2be8a1321e575f1baaabfce0ef",
         "run-20261215T142829Z/score.json")

OUT_BYTES = 838_800_784
OUT_PAGES = 204_786            # ceil(838,800,784 / 4096); w-feed-w-composition.md:203
TARGET = 83.88                 # ms wall, 10 GB/s on Wikidata x4 (map/prices.md:30)
CEIL_GBS = 33.9                # highest whole-machine IMC rate seen (contended-first-touch/readback/extras.txt:24)
KAPPA_W10_BURST = 4214         # kernel cycles a fault, W=10 burst micro (readback/extras.txt:14,34)
COPY_FRESH, COPY_POP = 1053, 2133   # user cycles a page, W=10 paced, spin removed (readback/extras.txt:25-26)
FLOOR_BPB, INDUCED_BPB = 1.407, 2.709            # vocab/prices.md:141-143
FRESH_PAGE_KIB = (1.061, 4.115)                  # read, written a 4 KiB fresh page (vocab/prices.md:141)
CAP_PRICE = (1.8, 4.05, 9.0)   # ms x1 per B/B of capacity traffic (b-seed-sys-output-l3-evict--1--check.md:188)
E1_INV = (10.67, 25.15)        # E1 inventor realistic / ceiling (same check file :13-14)
E1_CHK = (-1.9, 17.24)         # E1 checker realistic / ceiling (same :13-14), verdict STOP (:9)
KEPT_WALL = (18.6, 21.3)       # ms wall the kept buffer took off the call (#3903; map/prices.md:408), not fresh
OWNED_PROJ_WALL = 7.4          # owner's 2 MiB projection at ten workers (owned-huge-first-touch/README.md:80-82)
OWNED_SYS_SHARE = 0.59         # R removed 59% of system CPU on the VM x4 (same lines)
L263_ORACLE, L263_EARLY = 0.969, 0.987   # own-worker finish oracle / early length, VM, null (stops-c.md L263)
L259_REORDER_X1 = 2.5          # whole-block reordering bound (stops-c.md L259), already the stack's sched ceiling
L154_GATE_WALL = (4.4, 10.0)   # free perfect phase gate, ms wall (stops-b.md L154)
COSCHED = {"C1 Huffman i+1 under the chase": (7.8, 0.7), "C2": (3.0, -0.1), "C3": (-6.8, -11.3)}
# b-seed-sys-chase-huff-coschedule.md:239,343 (ceiling, realistic), ms x1
ZERO_SHARE = (0.15, 0.40)      # UNKNOWN share of a 4 KiB fault's kernel cycles spent zeroing (no kernel profile:
#                                kptr_restrict 1); bracket chosen wide, low end flatters folios
SMT_INTERF = (0.10, 0.30)      # UNKNOWN slowdown of a worker while its SMT sibling runs a helper (bracket)


def med(xs):
    return statistics.median(xs)


def blob(spec):
    ref, sha, member = spec
    raw = subprocess.run(["git", "-C", REPO, "show", ref], capture_output=True, check=True).stdout
    got = hashlib.sha256(raw).hexdigest()
    if got != sha:
        sys.exit(f"{ref}: sha256 {got} != {sha}")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        return tf.extractfile(member).read().decode()


def ctf_rows():
    rows = []
    for line in blob(B_CTF).splitlines():
        if line.strip():
            r = json.loads(line)
            for k in ("result", "counts", "cellspec"):
                if isinstance(r.get(k), str):
                    r[k] = ast.literal_eval(r[k])
            rows.append(r)
    return rows


def cell(rows, name, phase, group=None):
    return [r for r in rows if r.get("cell") == name and r.get("phase") == phase and r.get("group") == group]


LINES = []


def say(s=""):
    LINES.append(s)
    print(s)


def main():
    comp = json.load(open(os.path.join(OUT, "w_composition.json")))
    rows = ctf_rows()
    res = {"bundles": {"contended-first-touch": B_CTF[:2], "pool-ideal-delivery": B_PID[:2]}}

    # ---------------------------------------------------------------------------------------------- 1. the call
    priv = cell(rows, "insitu-10", "count", "priv")
    stall = cell(rows, "insitu-10", "count", "stall")
    tlb = cell(rows, "insitu-10", "count", "tlb")
    imc = cell(rows, "insitu-10", "imc", "imc")
    ghz = med([r["counts"]["cycles"] / (r["counts"]["task-clock"] * 1e6) for r in priv])
    x1 = lambda c: c / ghz / 1e6 / 4
    cpu = x1(med([r["counts"]["cycles"] for r in priv]))
    kern = x1(med([r["counts"]["cycles:k"] for r in priv]))
    flt = med([r["counts"]["minor-faults"] for r in priv])
    kappa = med([r["counts"]["cycles:k"] for r in priv]) / flt
    frac = lambda key: med([r["counts"][key] / r["counts"]["cycles"] for r in stall])
    stall_mem, stall_l1d, rs_sb = (frac(k) * cpu for k in ("stall_mem", "stall_l1d", "rs_sb"))
    walk = x1(med([r["counts"]["st_walk_active"] for r in tlb]))
    byts = (med([r["counts"]["uncore_imc/data_reads/"] for r in imc])
            + med([r["counts"]["uncore_imc/data_writes/"] for r in imc])) * 2 ** 20   # as w_composition.py
    win = med([r["result"]["call_us"] / 1e3 for r in imc])
    stall_mem_abs = x1(med([r["counts"]["stall_mem"] for r in stall]))
    bpb, gbs = byts / OUT_BYTES, byts / (win * 1e6)
    fresh_line = OUT_PAGES * COPY_FRESH / ghz / 1e6 / 4
    ft_oracle = kern + fresh_line
    scratch = flt - OUT_PAGES
    a_resid = x1(med([r["counts"]["cycles:k"] for r in priv]) - flt * KAPPA_W10_BURST)
    scratch_k = scratch * KAPPA_W10_BURST / ghz / 1e6 / 4
    k_out = kern * OUT_PAGES / flt           # generous: all kernel cycles scale with output faults
    S = comp["serial_idle_ms"]
    conv = comp["conv_wall_per_real_ms"]
    anchor = 0.38534
    wall_now = comp["measured"]["call_ms"]
    say("== 1. The fresh call (MEASURED, bundle %s, insitu-10, %d count reps)" % (B_CTF[1][:12], len(priv)))
    say("  wall %.1f ms; CPU %.1f ms x1 at %.3f GHz; kernel %.1f (%d faults x %.0f cycles); output pages %d, "
        "other faults %d" % (wall_now, cpu, ghz, kern, flt, kappa, OUT_PAGES, scratch))
    say("  first touch in situ = kernel %.1f + fresh-line user work %.1f (%d cycles a page) = %.1f ms x1"
        % (kern, fresh_line, COPY_FRESH, ft_oracle))
    say("  kernel beyond faults x %d (A) %.1f ms x1; other faults at %d %.1f ms x1; output faults' share %.1f"
        % (KAPPA_W10_BURST, a_resid, KAPPA_W10_BURST, scratch_k, k_out))
    say("  stalls (share of the stall group's cycles x CPU): any memory %.1f (%.1f as absolute cycles, the claim's "
        "method), L1D miss outstanding %.1f, store buffer full %.1f ms x1; store page walks active %.1f ms x1"
        % (stall_mem, stall_mem_abs, stall_l1d, rs_sb, walk))
    say("  DRAM %.3f B/B at %.2f GB/s (%.1f%% of %.1f); S %.2f ms; %.4f ms wall a real ms x1"
        % (bpb, gbs, 100 * gbs / CEIL_GBS, CEIL_GBS, S, conv))
    res["call"] = dict(wall=wall_now, cpu=cpu, ghz=ghz, kernel=kern, faults=flt, kappa=kappa, fresh_line=fresh_line,
                       ft_oracle=ft_oracle, a_resid=a_resid, scratch_faults=scratch, scratch_kernel=scratch_k,
                       k_out=k_out, stall_mem=stall_mem, stall_l1d=stall_l1d, rs_sb=rs_sb, store_walk=walk,
                       bpb=bpb, gbs=gbs, S=S, conv=conv)

    # ------------------------------------------------------------------- 2. zeroing = no-RFO write-allocate (micro)
    say("\n== 2. Page zeroing doubles as the write-allocate (MEASURED micro, W=10 shared, 204,777 pages)")
    micro = {}
    for pace in ("p0", "p4500"):
        for pages in ("fresh", "populated"):
            name = "micro-w10-shared-%s-%s" % (pages, pace)
            t = [r["result"] for r in cell(rows, name, "time")]
            im = cell(rows, name, "imc", "imc")
            npg = t[0]["map_pages"]
            rd = med([r["counts"]["uncore_imc/data_reads/"] for r in im]) * 2 ** 20 / npg / 1024
            wr = med([r["counts"]["uncore_imc/data_writes/"] for r in im]) * 2 ** 20 / npg / 1024
            micro[name] = dict(wall=med([x["wall_us"] for x in t]) / 1e3, read_kib=rd, write_kib=wr)
            say("  %-36s wall %6.1f ms  %.2f KiB a page (%.2f read, %.2f written)"
                % (name, micro[name]["wall"], rd + wr, rd, wr))
    f0, p0 = micro["micro-w10-shared-fresh-p0"], micro["micro-w10-shared-populated-p0"]
    extra_bpb = ((p0["read_kib"] + p0["write_kib"]) - (f0["read_kib"] + f0["write_kib"])) / 4
    rfo_pen = OUT_PAGES * (COPY_POP - COPY_FRESH) / ghz / 1e6 / 4
    zero_gain = [z * k_out for z in ZERO_SHARE]
    say("  pre-zeroed pages (zeroing moved out of the fault) write to cold lines: +%.2f B/B and user +%.1f ms x1 "
        "(%d vs %d cycles a page);" % (extra_bpb, rfo_pen, COPY_POP, COPY_FRESH))
    say("  kernel saved %.1f-%.1f ms x1 at zeroing share %.2f-%.2f -> net %+.1f..%+.1f ms x1 and the traffic rise "
        "deepens E2: CLOSED" % (zero_gain[0], zero_gain[1], ZERO_SHARE[0], ZERO_SHARE[1],
                               zero_gain[0] - rfo_pen, zero_gain[1] - rfo_pen))
    res["zeroing"] = dict(micro=micro, extra_bpb=extra_bpb, rfo_penalty=rfo_pen, kernel_saved=zero_gain)

    # ----------------------------------------------------------------- 3. measured super-additivity (#3437)
    sc = json.loads(blob(B_PID))
    arms = sc["arms"]
    w = {k: v["median_wall_s"] * 1e3 for k, v in arms.items() if "median_wall_s" in v}
    cpuarm = {k: v["median_process_cpu_s"] for k, v in arms.items() if "median_process_cpu_s" in v}
    say("\n== 3. Measured composition of oracle pairs on the i9 at ten unpinned threads (#3437, bundle %s; "
        "pool route, recycled output)" % B_PID[1][:12])
    pairs = []
    singles = [k for k in ("S", "C", "M", "E", "R", "D")]
    for i, a in enumerate(singles):
        for b in singles[i + 1:]:
            ab = a + b if a + b in w else (b + a if b + a in w else None)
            if ab is None:
                continue
            sa, sb, sj = w["none"] - w[a], w["none"] - w[b], w["none"] - w[ab]
            ratio = sj / (sa + sb) if sa > 0 and sb > 0 else float("nan")
            pairs.append((a + b, sa, sb, sj, ratio))
    for p, sa, sb, sj, r in sorted(pairs, key=lambda x: -(x[4] if x[4] == x[4] else -9)):
        say("  %-3s singles %5.1f + %5.1f ms, joint %5.1f ms -> joint/sum %s" %
            (p, sa, sb, sj, ("%.3f" % r) if r == r else "n/a (a single loses)"))
    ce = [x for x in pairs if x[0] == "CE"][0]
    ce_cpu = (cpuarm["none"] - cpuarm["CE"]) / ((cpuarm["none"] - cpuarm["C"]) + (cpuarm["none"] - cpuarm["E"]))
    inter = sc["pair_log_contrasts"]["CE"]["interaction"]
    say("  largest: CE joint/sum %.3f (wall), %.3f (process CPU); log interaction %.4f [%.4f, %.4f]"
        % (ce[4], ce_cpu, inter[0], inter[1], inter[2]))
    cmax = max(x[4] for x in pairs if x[4] == x[4])
    res["superadditivity"] = dict(pairs=pairs, ce_wall=ce[4], ce_cpu=ce_cpu, ce_log_interaction=inter, c_max=cmax)

    # ----------------------------------------------------------------- 4. requirement and the claim's stack
    req = comp["requirement"]
    cs = req["c"]
    clist = [("1.051", cs["optimistic (0.5.35 stack / registered)"]), ("0.836", cs["planner (1 - alpha 0.164)"]),
             ("0.669", cs["direct (#3940 realisation x planner)"])]
    st = comp["stack"]["3940"]
    real_stack, ceil_nv, ceil_v = st["sum_real"], st["sum_ceil_no_visits"], st["sum_ceil"]
    e1_real, e1_ceil = st["real"]["output-memory"], st["ceil"]["output-memory"]
    e1_ceil_chk = e1_ceil * E1_CHK[1] / E1_INV[1]
    real_stack_c, ceil_nv_c = real_stack - e1_real, ceil_nv - e1_ceil + e1_ceil_chk
    need_real, need_model = req["real_x1"][0], req["model_x1"]
    say("\n== 4. Requirement and the claim's stack (from out/w_composition.json)")
    say("  10 GB/s = %.2f ms: %.1f ms wall off; %.1f real (S proportional) .. %.1f (S fixed) ms x1; %.1f model"
        % (TARGET, wall_now - TARGET, need_real, req["real_x1"][1], need_model))
    say("  stack on #3940's head: realistic %.2f, ceilings %.2f without visits, %.2f with the visit oracle (model)"
        % (real_stack, ceil_nv, ceil_v))
    say("  E1 is carried at the inventor's values (%.2f / %.2f under the stack); its check is STOP (realistic %.1f, "
        "ceiling %.2f vs %.2f)" % (e1_real, e1_ceil, E1_CHK[0], E1_CHK[1], E1_INV[1]))
    say("  E1 at its check: realistic stack %.2f (E1 not adopted), ceilings %.2f without visits (E1 scaled by %.3f)"
        % (real_stack_c, ceil_nv_c, E1_CHK[1] / E1_INV[1]))
    for lbl, s_ in (("claim", real_stack), ("E1 at its check", real_stack_c)):
        say("  c needed by the realistic stack (%s): %.2f (real conv) .. %.2f (anchor)"
            % (lbl, need_real / s_, need_model / s_))
    say("  c needed at ceilings without visits: claim %.3f .. %.3f; E1 at its check %.3f .. %.3f"
        % (need_real / ceil_nv, need_model / ceil_nv, need_real / ceil_nv_c, need_model / ceil_nv_c))
    say("  largest measured c on the i9 (#3437 CE, oracles, pool route) %.3f: the realistic leg needs %.1fx that"
        % (cmax, (need_real / real_stack) / cmax))
    res["requirement"] = dict(need_real=need_real, need_real_fixed=req["real_x1"][1], need_model=need_model,
                              c=dict(clist), real_stack=real_stack, ceil_nv=ceil_nv, ceil_v=ceil_v,
                              real_stack_e1chk=real_stack_c, ceil_nv_e1chk=ceil_nv_c, e1_ceil_chk=e1_ceil_chk)

    def wall_after(stack_model, extra_real, c, k_model, c_on_extra=True):
        return wall_now - c * k_model * stack_model - (c if c_on_extra else 1.0) * conv * extra_real

    def walls(stack_model, extra_real, c):
        """min and max over the two conversions and c on / off the extra (MEASURED or ORACLE) term."""
        v = [wall_after(stack_model, extra_real, c, k, on) for k in (conv, anchor) for on in (True, False)]
        return min(v), max(v)

    # ----------------------------------------------------------------- 5. the classes
    say("\n== 5. Mechanism classes on the fresh call (real ms x1 unless stated)")
    cls = {}
    # 5a FT oracle
    cls["FT oracle (all first touch free)"] = dict(cls="ORACLE", top=ft_oracle, supported=None,
                                                   note="kernel + fresh-line user work; not a body")
    cls["kernel oracle (all kernel free)"] = dict(cls="ORACLE", top=kern, supported=None, note="")
    # 5b page size (folios): PRICED from fault count and an UNKNOWN zeroing share
    fol = {}
    for n in (4, 16):
        for z in ZERO_SHARE:
            fol[(n, z)] = k_out * (1 - ((1 - z) + n * z) / n) + walk * (1 - 1 / n)
    k1_lo, k1_hi = min(fol.values()), max(fol.values())
    owned = (conv and OWNED_PROJ_WALL / conv, OWNED_SYS_SHARE * kern)
    cls["page size of the fresh output (16-64 KiB folios; platform/owner)"] = dict(
        cls="PRICED", top=k1_hi, low=k1_lo, supported=None,
        note="i9 mTHP = never (machine contract #3906); VM 16 KiB folios 211k->58k faults, 440->380 ms at W=4")
    cls["2 MiB owned pages (R/A, L273/L274)"] = dict(
        cls="PRICED projection", top=owned[1], low=owned[0], supported=owned[0],
        note="owner projection 7.4 ms wall; VM share 59% of system CPU; zeroing 2 MiB on the i9 unpriced; FRAG fail")
    for (n, z), v in sorted(fol.items()):
        say("  folio %2d KiB, zeroing share %.2f: kernel %.1f + store walks %.1f -> saves %.1f ms x1"
            % (4 * n, z, k_out * (1 - ((1 - z) + n * z) / n), walk * (1 - 1 / n), v))
    say("  2 MiB owned pages: owner's projection %.1f ms wall = %.1f ms x1; at the VM's 59%% of system CPU %.1f ms x1"
        % (OWNED_PROJ_WALL, owned[0], owned[1]))
    # 5c helper threads on the ten idle SMT siblings
    interf = [s * kern * 4 / 10 / conv for s in SMT_INTERF]
    k2 = (kern - interf[1], kern - interf[0])
    kept_x1 = tuple(x / conv for x in KEPT_WALL)
    cls["helper first touch on idle SMT siblings (thread budget/owner)"] = dict(
        cls="PRICED ceiling", top=k2[1], low=k2[0], supported=kept_x1,   # a scale (kept buffer), not a body
        note="L176 0.818 on the retired append route failed CPU 1.0285>1.02; L198 VM lose (VMA lock, cold pages)")
    say("  helper on SMT siblings: kernel %.1f moved off the workers, sibling interference %.0f-%.0f%% costs "
        "%.1f-%.1f -> %.1f-%.1f ms x1;" % (kern, 100 * SMT_INTERF[0], 100 * SMT_INTERF[1], interf[0], interf[1],
                                           k2[0], k2[1]))
    say("    best-supported scale: the kept buffer's measured %.1f-%.1f ms wall (no faults, pays RFO) = %.1f-%.1f ms x1"
        % (KEPT_WALL[0], KEPT_WALL[1], kept_x1[0], kept_x1[1]))
    # 5d coupling at the target
    pts = comp["coupling"]["points"]
    lo_s, hi_s = comp["coupling"]["slopes"]
    g0, k0 = pts[1]

    def kap(g):
        return k0 + (hi_s if g > g0 else lo_s) * (g - g0)

    coup = {}
    say("  fault cost against the DRAM rate at the target (rate = B/B x %.2f GB/s):" % (OUT_BYTES / TARGET / 1e6))
    for b in (FLOOR_BPB, 1.787, g0 / (OUT_BYTES / TARGET / 1e6), 2.707, 2.882, 3.39, bpb):
        g = b * OUT_BYTES / TARGET / 1e6
        d = flt * (kap(g) - kappa) / ghz / 1e6 / 4
        coup[round(b, 3)] = (g, kap(g), d)
        say("    %.3f B/B -> %5.2f GB/s -> %5.0f cycles a fault -> kernel %+5.1f ms x1%s"
            % (b, g, kap(g), d, "  (above the ceiling)" if g > CEIL_GBS else ""))
    cls["fault cost via DRAM rate (coupling)"] = dict(
        cls="PRICED (UNKNOWN transfer)", top=-coup[FLOOR_BPB][2], low=-coup[2.882][2], supported=None,
        note="credit only below %.2f B/B; a tax in the E2-feasible band" % (g0 / (OUT_BYTES / TARGET / 1e6)))
    # 5e kernel residual and other faults
    cls["kernel residual A + other faults (cause UNKNOWN)"] = dict(
        cls="UNKNOWN (bounded)", top=a_resid + scratch_k, supported=None,
        note="inside the kernel oracle; first-call contract (fresh process) excludes cross-call scratch reuse")
    cls["pre-zeroed pages (init_on_free / zero pool; boot option)"] = dict(
        cls="PRICED + MEASURED micro", top=zero_gain[1] - rfo_pen, low=zero_gain[0] - rfo_pen, supported=None,
        note="+%.2f B/B against E2: closed" % extra_bpb)
    # 5f traffic
    ind = [INDUCED_BPB * p for p in CAP_PRICE]
    cls["induced traffic removed (scratch residency, phase gating; E1 is STOP)"] = dict(
        cls="PRICED oracle", top=ind[2], low=ind[0], supported=0.0,
        note="full removal %.1f/%.1f/%.1f; no surviving body: E1 check STOP, L151/L153 slower, L154 gate <= %.1f-%.1f "
             "ms wall; feed-scratch-residency queued (UNKNOWN)" % (ind[0], ind[1], ind[2], *L154_GATE_WALL))
    say("  induced traffic %.3f B/B fully removed: %.1f / %.1f / %.1f ms x1 at %.2f / %.2f / %.2f a B/B"
        % (INDUCED_BPB, ind[0], ind[1], ind[2], *CAP_PRICE))
    cls["DRAM queueing credit on user stalls"] = dict(
        cls="UNKNOWN (bounded)", top=stall_l1d, supported=0.0,
        note="needs B/B < %.2f at the target; at E2-feasible traffic the rate is above today's" %
             (g0 / (OUT_BYTES / TARGET / 1e6)))
    for k, (c_, r_) in COSCHED.items():
        cls["co-schedule " + k] = dict(cls="PRICED", top=c_, supported=r_, note="b-seed-sys-chase-huff-coschedule.md")
    s2 = (1 - L263_ORACLE) * wall_now / conv
    cls["own-worker finish (L263)"] = dict(cls="MEASURED VM oracle, null", top=s2,
                                           supported=(1 - L263_EARLY) * wall_now / conv, note="i9 L3 not represented")
    cls["serial + idle S removed"] = dict(cls="ORACLE", top=S / conv, supported=0.0, note="L262 STOP: cost moved")
    say("  own-worker finish oracle %.3f -> %.1f ms x1 (VM, null); all serial + idle %.2f ms wall -> %.1f ms x1"
        % (L263_ORACLE, s2, S, S / conv))
    for k, v in cls.items():
        sup = v["supported"]
        sup = ("%.1f-%.1f" % sup) if isinstance(sup, tuple) else ("-" if sup is None else "%.1f" % sup)
        say("  %-72s %-24s top %6.1f  supported %-10s %s" % (k, v["cls"], v["top"], sup, v["note"]))
    res["classes"] = cls

    # ----------------------------------------------------------------- 6. compositions
    say("\n== 6. Compositions against 83.88 ms (wall range over the two conversions, c on/off the added term)")
    comps = {}

    def show(lbl, stack_model, extra_real):
        out = {}
        for cl, c in clist:
            lo, hi = walls(stack_model, extra_real, c)
            out[cl] = (lo, hi)
        comps[lbl] = out
        lo, hi = out["1.051"]
        say("  %-64s c 1.051: %5.1f-%5.1f ms (%.2f-%.2f GB/s), short %4.1f-%4.1f ms wall | c 0.836: %5.1f | c 0.669: %5.1f"
            % (lbl, lo, hi, OUT_BYTES / hi / 1e6, OUT_BYTES / lo / 1e6, lo - TARGET, hi - TARGET,
               out["0.836"][0], out["0.669"][0]))
        return out

    show("realistic stack (claim)", real_stack, 0.0)
    show("realistic stack + FT oracle %.1f" % ft_oracle, real_stack, ft_oracle)
    show("realistic stack + kernel oracle %.1f" % kern, real_stack, kern)
    show("E1 at its check + FT oracle", real_stack_c, ft_oracle)
    show("realistic stack + helper, kept-buffer scale %.1f" % kept_x1[1], real_stack, kept_x1[1])
    show("realistic stack + helper ceiling %.1f" % k2[1], real_stack, k2[1])
    show("realistic stack + folios, priced top %.1f" % k1_hi, real_stack, k1_hi)
    show("realistic stack + 2 MiB owned, VM share %.1f" % owned[1], real_stack, owned[1])
    # every omitted class at its best-supported value (first touch capped by the kernel oracle; overlaps removed)
    sup_union = min(kept_x1[1], kern) + 0.0 + (1 - L263_EARLY) * wall_now / conv + COSCHED[
        "C1 Huffman i+1 under the chase"][1]
    show("realistic stack + supported union of omitted classes %.1f" % sup_union, real_stack, sup_union)
    # how many oracles does it take? CPU terms scale with c; the S oracle removes the S left after them
    say("  oracle chain on the realistic stack at c 1.051 (best case over conversions; S oracle = the S left):")
    chain = [("FT oracle", ft_oracle, "cpu"), ("all serial+idle S left", None, "S"),
             ("own-worker finish oracle", s2, "cpu"), ("induced traffic at the geometric price", ind[1], "cpu"),
             ("co-schedule C1 ceiling", COSCHED["C1 Huffman i+1 under the chase"][0], "cpu")]
    acc, s_on, crossed, steps = 0.0, False, None, []
    for name, v, kind in chain:
        if kind == "cpu":
            acc += v
        else:
            s_on = True
        wv = walls(real_stack, acc, clist[0][1])[0]
        if s_on:
            wv *= 1 - S / wall_now
        mark = "  <- crosses" if wv <= TARGET and crossed is None else ""
        if mark:
            crossed = name
        steps.append((name, wv))
        say("    + %-40s %s -> %5.1f ms x1 of CPU terms, wall %5.1f ms%s"
            % (name, ("%5.1f" % v) if v is not None else "  S  ", acc, wv, mark))
    res["oracle_chain"] = steps
    res["oracle_chain_crosses_at"] = crossed
    res["supported_union"] = sup_union

    # ceiling leg: the reopen threshold with an FT family
    say("\n== 7. Ceiling leg: what an FT family (owner levers) does to reopen (b) and to the c = 0.669 enumeration")
    thr = {}
    need669_r = req["real_x1"][0] / clist[2][1]
    need669_m = req["needed_model_x1"]["direct (#3940 realisation x planner)"]
    for lbl, x in (("2 MiB projection", owned[0]), ("folios low", k1_lo), ("folios high", k1_hi),
                   ("helper ceiling", k2[1]), ("FT oracle", ft_oracle)):
        xm = x * conv / anchor
        thr[lbl] = (need_real / (ceil_nv + x), need_model / (ceil_nv + xm), ceil_v + x, need669_r, ceil_v + xm, need669_m)
        say("  %-18s %5.1f x1: c >= %.2f-%.2f at every ceiling (claim 1.04-1.11); c 0.669 union %.1f vs %.1f (real), "
            "%.1f vs %.1f (anchor) -> %s" % (lbl, x, thr[lbl][0], thr[lbl][1], ceil_v + x, need669_r, ceil_v + xm,
                                            need669_m, "reachable" if (ceil_v + x >= need669_r or ceil_v + xm >= need669_m)
                                            else "none"))
    ft_min669 = (need669_r - ceil_v, (need669_m - ceil_v) * anchor / conv)
    say("  an FT family of %.1f (real conv) .. %.1f (anchor) ms x1 at its ceiling is enough for the c 0.669 union"
        % ft_min669)
    res["ft_min_for_c0669_union"] = ft_min669
    vis_need = {"claim": (need_real / clist[0][1] - real_stack, need_model / clist[0][1] - real_stack),
                "E1 at its check": (need_real / clist[0][1] - real_stack_c, need_model / clist[0][1] - real_stack_c),
                "E1 at check + 2 MiB projection": (need_real / clist[0][1] - real_stack_c - owned[0],
                                                   need_model / clist[0][1] - real_stack_c - owned[0] * conv / anchor)}
    for k, v in vis_need.items():
        say("  reopen (a) visit body needed at c 1.051, realistic incumbents (%s): %.1f-%.1f ms x1" % (k, v[0], v[1]))
    res["ceiling_leg"] = dict(thresholds=thr, visit_needed=vis_need)

    # E2
    say("\n== 8. E2 is a second, independent closure")
    cut_needed = (bpb - CEIL_GBS / (OUT_BYTES / TARGET / 1e6), bpb - 0.85 * CEIL_GBS / (OUT_BYTES / TARGET / 1e6))
    ft_cut = (FRESH_PAGE_KIB[0] + FRESH_PAGE_KIB[1] - 4.0) / 4
    say("  10 GB/s needs a cut of %.2f B/B (%.2f at 85%% of the ceiling); first-touch classes remove at most %.2f B/B "
        "(fresh-page traffic beyond the 4 KiB written)" % (cut_needed[0], cut_needed[1], ft_cut))
    say("  the remainder (%.2f-%.2f B/B) must come from induced traffic: E1 STOP by its check; L151, L153 slower; scratch "
        "residency queued, UNKNOWN." % (cut_needed[0] - ft_cut, cut_needed[1] - ft_cut))
    say("  CPU value of that minimum cut at %.2f-%.2f a B/B: %.1f-%.1f ms x1 (%.1f-%.1f at 85%%): the E2 closure binds "
        "whatever CPU is saved, and lifting it buys little CPU"
        % (CAP_PRICE[0], CAP_PRICE[2], (cut_needed[0] - ft_cut) * CAP_PRICE[0], (cut_needed[0] - ft_cut) * CAP_PRICE[2],
           (cut_needed[1] - ft_cut) * CAP_PRICE[0], (cut_needed[1] - ft_cut) * CAP_PRICE[2]))
    res["E2"] = dict(cut_needed=cut_needed, ft_cut=ft_cut)
    res["compositions"] = comps

    os.makedirs(OUT, exist_ok=True)
    with open(os.path.join(OUT, "verify_mechanisms_classes.json"), "w") as f:
        json.dump(res, f, indent=1, default=str)
    with open(os.path.join(OUT, "verify_mechanisms_classes.txt"), "w") as f:
        f.write("\n".join(LINES) + "\n")


if __name__ == "__main__":
    main()
