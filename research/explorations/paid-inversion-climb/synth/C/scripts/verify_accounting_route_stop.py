#!/usr/bin/env python3
"""Independent accounting/measurement verifier of the route STOP W1 in synth/C/w-feed-w-composition.md.

Build-free: Python 3 + numpy. Imports nothing from the inventor's witness (w_composition.py) or synth/tools.py.
Reads two immutable evidence bundles with `git show` (sha256 asserted, nothing fetched), plus
research/cost-map/results/i9-prices.json and research/explorations/synth-operation-holes/results/holes.json.
Constants that come from records (checks, readbacks) carry their file:line in a comment.

Usage (repository root):
    python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/verify_accounting_route_stop.py
Prints only; the verifier's file quotes the key lines.
"""
import hashlib
import io
import itertools
import json
import os
import subprocess
import sys
import tarfile

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))

CFT = ("origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz",
       "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8")
FR = ("origin/evidence:front-ranks/run-20261223T233056Z.tar.gz",
      "b9f4af4601ea8ff75b60dd80205522b95c5a6c0bad382c01864078c1a8b46194")
OUT_B = 838_800_784            # Wikidata x4 output bytes (bundle "len")
M_X1 = 26_567_581              # retained rows (visits) x1
TARGET = OUT_B / 10e9 * 1e3    # 10 GB/s on x4, ms
CEIL_GBS = 33.9                # highest whole-machine IMC rate seen (contended-first-touch readback/extras.txt:28)
MODEL_TOTAL = 352.677          # plan.py predict --mode 10t_direct --release 0.5.35 (map/prices.md:20)

L = []


def say(s=""):
    L.append(s)


def med(x):
    return float(np.median(np.asarray(x, dtype=float)))


def gmean(x):
    return float(np.exp(np.mean(np.log(np.asarray(x, dtype=float)))))


def bundle(blob, sha):
    raw = subprocess.run(["git", "-C", REPO, "show", blob], capture_output=True, check=True).stdout
    got = hashlib.sha256(raw).hexdigest()
    if got != sha:
        sys.exit("sha256 mismatch for %s: %s" % (blob, got))
    return tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz")


def jsonl(tf, member):
    return [json.loads(x) for x in tf.extractfile(member).read().decode().splitlines() if x.strip()]


# ------------------------------------------------------------------------------------------------------------------
# 1. The measured call (contended-first-touch bundle)
def measured_call():
    rows = jsonl(bundle(*CFT), "run-20261223T164557Z/counts.jsonl")
    sel = lambda cell, phase, group=None: [r for r in rows if r.get("cell") == cell and r.get("phase") == phase
                                           and r.get("group") == group]
    t = [r["result"] for r in sel("insitu-10", "time")]
    priv = sel("insitu-10", "count", "priv")
    stall = sel("insitu-10", "count", "stall")
    rfo = sel("insitu-10", "count", "rfo")
    imc = sel("insitu-10", "imc", "imc")
    c = lambda grp, k: [r["counts"][k] for r in grp]
    wall_time = med([x["call_us"] / 1e3 for x in t])
    wall_count = med([r["result"]["call_us"] / 1e3 for r in priv])
    tc = med(c(priv, "task-clock"))                                         # ms x4
    ghz_reps = [r["counts"]["cycles"] / (r["counts"]["task-clock"] * 1e6) for r in priv]
    ghz = med(ghz_reps)
    to_x1 = lambda cyc: cyc / ghz / 1e6 / 4
    kc = med(c(priv, "cycles:k"))
    flt = med(c(priv, "minor-faults"))
    kpf_reps = [r["counts"]["cycles:k"] / r["counts"]["minor-faults"] for r in priv]
    ipc_reps = [r["counts"]["instructions"] / r["counts"]["cycles"] for r in rfo]
    stall_share = [r["counts"]["stall_mem"] / r["counts"]["cycles"] for r in stall]
    sb_share = [r["counts"]["rs_sb"] / r["counts"]["cycles"] for r in stall]
    rep_bytes = [(r["counts"]["uncore_imc/data_reads/"] + r["counts"]["uncore_imc/data_writes/"]) * 2 ** 20
                 for r in imc]
    rep_win = [r["result"]["call_us"] / 1e3 for r in imc]
    M = dict(
        reps_time=len(t), reps_priv=len(priv), wall=wall_time, wall_rng=(min(x["call_us"] for x in t) / 1e3,
                                                                       max(x["call_us"] for x in t) / 1e3),
        wall_count_phase=wall_count, cpu=tc / 4, ghz=ghz, kernel=to_x1(kc), user=to_x1(med(c(priv, "cycles:u"))),
        rusage_user=med([x["ut_us"] for x in t]) / 4e3, rusage_sys=med([x["st_us"] for x in t]) / 4e3,
        faults=flt, kpf=kc / flt, kpf_rep_median=med(kpf_reps), ins=med(c(rfo, "instructions")) / 4,
        ipc_mixed=med(c(rfo, "instructions")) / med(c(priv, "cycles")), ipc_within=med(ipc_reps),
        stall_ms=to_x1(med(c(stall, "stall_mem"))), stall_within=med(stall_share),
        sb_ms=to_x1(med(c(stall, "rs_sb"))), sb_within=med(sb_share),
        bpb_sum_of_medians=(med(c(imc, "uncore_imc/data_reads/")) + med(c(imc, "uncore_imc/data_writes/")))
        * 2 ** 20 / OUT_B,
        bpb_rep=[b / OUT_B for b in rep_bytes], gbs_rep=[b / (w * 1e6) for b, w in zip(rep_bytes, rep_win)],
        read_bpb=med(c(imc, "uncore_imc/data_reads/")) * 2 ** 20 / OUT_B,
        write_bpb=med(c(imc, "uncore_imc/data_writes/")) * 2 ** 20 / OUT_B)
    micro = {}
    for name in sorted({r["cell"] for r in rows if str(r.get("cell", "")).startswith("micro-w10-shared-fresh")}):
        p = sel(name, "count", "priv")
        im = sel(name, "imc", "imc")
        k = med([r["counts"]["cycles:k"] / r["counts"]["minor-faults"] for r in p])
        b = med([(r["counts"]["uncore_imc/data_reads/"] + r["counts"]["uncore_imc/data_writes/"]) * 2 ** 20
                 for r in im])
        w = med([r["result"]["wall_us"] / 1e3 for r in im])
        micro[name] = (k, b / (w * 1e6))
    return M, micro


# ------------------------------------------------------------------------------------------------------------------
# 2. #3940 front-ranks on the i9 (bench-front-ranks-i9 bundle): process wall against the call itself
def front_ranks():
    tf = bundle(*FR)
    out = {}
    for build in ("default", "jcc32"):
        rows = jsonl(tf, "run-20261223T233056Z/runs-%s.jsonl" % build)
        for corpus in ("wikidata-x4", "wikidata-distinct"):
            arm = {"base": {}, "cand": {}}
            for r in rows:
                if r.get("corpus") == corpus:
                    arm["base" if "-base/" in r["arm"] else "cand"][r["round"]] = r
            ks = sorted(set(arm["base"]) & set(arm["cand"]))
            d = {"n": len(ks), "out": arm["base"][ks[0]]["out"]}
            for f in ("wall", "api_s", "cpu", "read_s", "verify_s"):
                b = [arm["base"][k][f] for k in ks]
                cnd = [arm["cand"][k][f] for k in ks]
                pr = [y / x for x, y in zip(b, cnd)]
                d[f] = dict(base=med(b) * 1e3, cand=med(cnd) * 1e3, ratio_of_medians=med(cnd) / med(b),
                            paired_median=med(pr), paired_geomean=gmean(pr))
            out[(build, corpus)] = d
    verdict = json.loads(tf.extractfile("run-20261223T233056Z/verdict.json").read())
    return out, verdict


# ------------------------------------------------------------------------------------------------------------------
# 2b. The composition factor c: the 0.5.35 par_fused stack bench (bench-worker-kernel-stack-i9)
WKS = ("origin/evidence:worker-kernel-stack-i9/run-20261219T230725Z.tar.gz",
       "ad3175cab36d9871edaff31cc8f60699010bb28887d5a28c702a1916dbc4df09")


def stack_bench():
    tf = bundle(*WKS)
    rows = jsonl(tf, "run-20261219T230725Z/ab_par_fused.jsonl")
    summ = json.loads(tf.extractfile("run-20261219T230725Z/summary.json").read())
    out = {}
    for build in ("default", "jcc32"):
        cell = {}
        for r in rows:
            if r["build"] == build and r["cell"] == "10t_par_fused":
                cell.setdefault(r["arm"], {})[r["round"]] = r
        base = cell["pf_base"]
        rep = summ["builds"][build]["10t_par_fused"]
        res = {"base_rounds": [(base[k]["wall_s"] * 1e3, base[k]["order_pos"]) for k in sorted(base)],
               "minflt": med([r["minflt"] for r in base.values()]), "rss_mb": med([r["rss_kb"] for r in base.values()]) / 1e3}
        for arm, a in cell.items():
            if arm == "pf_base":
                continue
            ks = sorted(set(base) & set(a))
            pr = [a[k]["wall_s"] / base[k]["wall_s"] for k in ks]
            pr2 = [a[k]["wall_s"] / base[k]["wall_s"] for k in ks if k >= 2]
            res[arm] = dict(report=rep[arm]["ratio"], pred=rep[arm]["pred_ratio"], geomean=gmean(pr),
                            paired_median=med(pr), ratio_of_medians=med([a[k]["wall_s"] for k in ks]) /
                            med([base[k]["wall_s"] for k in ks]), geomean_r2=gmean(pr2))
        out[build] = res
    return out


# ------------------------------------------------------------------------------------------------------------------
def main():
    M, micro = measured_call()
    say("== 1. Measured call (bundle %s, sha256 asserted)" % CFT[1][:12])
    say("  wall %.1f ms median of %d time reps [%.1f, %.1f]; count-phase reps median %.1f ms" % (
        M["wall"], M["reps_time"], *M["wall_rng"], M["wall_count_phase"]))
    say("  CPU (task-clock/4) %.2f ms x1 at %.3f GHz; user %.1f, kernel %.2f; rusage user %.1f sys %.1f" % (
        M["cpu"], M["ghz"], M["user"], M["kernel"], M["rusage_user"], M["rusage_sys"]))
    say("  faults %d; kernel cycles/fault: ratio of medians %.0f, median of per-rep ratios %.0f" % (
        M["faults"], M["kpf"], M["kpf_rep_median"]))
    say("  instructions %.0f M x1; IPC mixed-group %.3f, within rfo group %.3f" % (
        M["ins"] / 1e6, M["ipc_mixed"], M["ipc_within"]))
    say("  memory-stalled %.1f ms x1 = %.1f%% of CPU (within the stall group %.1f%%); store buffer %.1f ms x1 = "
        "%.1f%% (within %.1f%%)" % (M["stall_ms"], 100 * M["stall_ms"] / M["cpu"], 100 * M["stall_within"],
                                    M["sb_ms"], 100 * M["sb_ms"] / M["cpu"], 100 * M["sb_within"]))
    say("  IMC: sum of medians %.3f B/B (read %.3f write %.3f); per rep %s, median %.3f; GB/s per rep %s, median %.2f" % (
        M["bpb_sum_of_medians"], M["read_bpb"], M["write_bpb"], ", ".join("%.3f" % x for x in M["bpb_rep"]),
        med(M["bpb_rep"]), ", ".join("%.2f" % x for x in M["gbs_rep"]), med(M["gbs_rep"])))
    par = M["cpu"] * 4 / 10
    S_mixed, S_same = M["wall"] - par, M["wall_count_phase"] - par
    conv = M["wall"] / M["cpu"]                       # ms wall per real ms x1 (S proportional)
    say("  CPU x4/10 = %.2f ms; S = %.2f (time-phase wall) or %.2f (same count reps); %.5f ms wall a real ms x1" % (
        par, S_mixed, S_same, conv))
    say("  E2: %.3f B/B -> wall >= %.1f ms at %.1f GB/s (%.2f GB/s); 10 GB/s allows %.3f B/B (%.2f at 85%%)" % (
        M["bpb_sum_of_medians"], M["bpb_sum_of_medians"] * OUT_B / (CEIL_GBS * 1e6), CEIL_GBS,
        OUT_B / (M["bpb_sum_of_medians"] * OUT_B / CEIL_GBS), CEIL_GBS * TARGET * 1e6 / OUT_B,
        0.85 * CEIL_GBS * TARGET * 1e6 / OUT_B))
    pts = sorted([v for v in micro.values()] + [(M["kpf"], med(M["gbs_rep"]))], key=lambda x: x[1])
    say("  kappa points (cycles/fault @ GB/s): " + "; ".join("%.0f @ %.2f" % p for p in pts) +
        "  [the call's point divides ALL kernel cycles by faults]")
    g_win = M["bpb_sum_of_medians"] * OUT_B / (M["wall"] * 1e6)
    for g in (g_win, med(M["gbs_rep"])):
        lo_s = (pts[1][0] - pts[0][0]) / (g - pts[0][1])
        hi_s = (pts[2][0] - pts[1][0]) / (pts[2][1] - g)
        dg = g * conv / M["wall"]                                  # GB/s gained per real ms x1 saved at fixed traffic
        tax = [s_ * dg * M["faults"] / (M["ghz"] * 1e9) / 4 * 1e3 for s_ in (lo_s, hi_s)]
        say("  coupling at %.2f GB/s: slope %.1f below, %.1f above (cycles a fault per GB/s); tax %.3f .. %.3f ms x1 "
            "per real ms x1 saved" % (g, lo_s, hi_s, *tax))

    # ---- 2. ledger --------------------------------------------------------------------------------------------
    st = json.load(open(os.path.join(REPO, "research/explorations/synth-operation-holes/results/holes.json")))[
        "routes"]["direct"]["stages"]
    tot_chain = sum(st.values())
    other = MODEL_TOTAL - tot_chain
    say("")
    say("== 2. Ledger (holes.json direct stages; corrections from vocab/prices.md)")
    say("  chain sum %.3f + other_overhead/fallback %.3f = %.3f; measured %.2f -> model high by %.2f (%.1f%%)" % (
        tot_chain, other, MODEL_TOTAL, M["cpu"], MODEL_TOTAL - M["cpu"], 100 * (MODEL_TOTAL - M["cpu"]) / MODEL_TOTAL))
    corr = {"scan+huffman": (37.9, 39.2), "eliminate": (18.2, 24.6), "chase": (29.2, 29.2)}
    lo = MODEL_TOTAL + sum(a - st[k] for k, (a, b) in corr.items())
    hi = MODEL_TOTAL + sum(b - st[k] for k, (a, b) in corr.items())
    WIRE_MEASURED = 20.42           # vocab/prices.md:148-151 (scalar wire_fwd_edges_aa on the direct route, #3718)
    dw = WIRE_MEASURED - st["wire"]
    say("  claim's three corrections: table %.1f .. %.1f, measured call %+.1f .. %+.1f above it" % (
        lo, hi, M["cpu"] - hi, M["cpu"] - lo))
    say("  + the wiring correction (+%.2f, vocab/prices.md:148-151): table %.1f .. %.1f, measured %+.1f .. %+.1f; "
        "with P6's 13.9 as well %+.1f .. %+.1f" % (dw, lo + dw, hi + dw, M["cpu"] - hi - dw, M["cpu"] - lo - dw,
                                                   M["cpu"] - hi - dw + 13.9, M["cpu"] - lo - dw + 13.9))
    parts = {"first touch": 41.34, "CRC": 12.752, "RLE1": 3.628, "stores": 3.56, "visit work": 14.65}
    rem = st["spell+check"] - sum(parts.values())
    fresh = st["spell+check"] - parts["visit work"] + other
    front = (37.9 + 39.2) / 2 + st["mtf"] + st["pass1"]
    cons = st["arena"] + (18.2 + 24.6) / 2 + st["seal"] + st["wire"]
    chv = 29.2 + parts["visit work"]
    base = front + cons + chv + fresh
    say("  spell+check %.3f: remainder %.2f; fresh-output path %.2f = %.1f%% of the corrected base %.1f (%.1f%% of the "
        "measured call); inversion work %.1f (front %.1f, construction %.1f, chase+visit %.1f)" % (
            st["spell+check"], rem, fresh, 100 * fresh / base, base, 100 * fresh / M["cpu"], front + cons + chv, front,
            cons, chv))
    pages_x1 = OUT_B / 4096 / 4
    user_ft = pages_x1 * 1053 / (M["ghz"] * 1e9) * 1e3          # extras.txt:25 (W=10 fresh copy cycles a page)
    ft = M["kernel"] + user_ft
    say("  in-situ 'first touch' %.2f = kernel %.2f + user %.2f; of the kernel, 13,666 scratch faults 2.95 and the "
        "unnamed residual 12.25 (extras.txt:16-17) are not output first touch: output pages %.1f (matched micro 44.0 "
        "+ user %.1f), excess over 41.34: %+.1f (claim +28.9)" % (
            ft, M["kernel"], user_ft, 44.03 + user_ft, user_ft, 44.03 + user_ft - 41.34))
    SC = json.load(open(os.path.join(REPO, "research/cost-map/results/i9-prices.json")))["stage_counters_i9"]["default"]
    cyc = lambda route, names: sum((SC[route]["stages"][n].get("cycles_x4_med") or 0.0) for n in names) / 4 / 4.9e9 * 1e3
    fin_d, fin_s = cyc("10t_direct", ["spelling", "rle1", "crc"]), cyc("10t_stream", ["spelling", "spell_settle", "rle1", "crc"])
    plan = ["huffman_scan", "mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk"]
    say("  0.5.33 counters: finish direct %.1f vs stream %.1f (excess %.1f); plan %.1f vs %.1f (excess %.1f); "
        "direct wiring %.2f ms x1" % (fin_d, fin_s, fin_d - fin_s, cyc("10t_direct", plan), cyc("10t_stream", plan),
                                      cyc("10t_direct", plan) - cyc("10t_stream", plan),
                                      SC["10t_direct"]["stages"]["wiring"]["ms_x4"]["median"] / 4))
    ins033 = sum((x.get("insns_x4_med") or 0) for x in SC["10t_direct"]["stages"].values()) / 4
    say("  instructions 0.5.33 stage sum %.0f M x1 vs measured %.0f M (%+.1f%%)" % (
        ins033 / 1e6, M["ins"] / 1e6, 100 * (M["ins"] / ins033 - 1)))
    # E1's route-excess split (checker's section 4.1, re-derived): instructions at the stream CPI vs CPI remainder
    e1x = {}
    for s_ in ("mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk"):
        dd, ss = SC["10t_direct"]["stages"][s_], SC["10t_stream"]["stages"][s_]
        dcyc = dd["cycles_x4_med"] - ss["cycles_x4_med"]
        dins = dd["insns_x4_med"] - ss["insns_x4_med"]
        insn_part = dins * ss["cycles_x4_med"] / ss["insns_x4_med"]
        e1x[s_] = ((dcyc) / 4 / 4.9e9 * 1e3, insn_part / 4 / 4.9e9 * 1e3, (dcyc - insn_part) / 4 / 4.9e9 * 1e3)
    say("  E1 route excess (total / instruction part / CPI part, ms x1): " + "; ".join(
        "%s %.2f/%.2f/%.2f" % (k, *v) for k, v in e1x.items()) + "; sums %.2f / %.2f / %.2f" % tuple(
        sum(v[i] for v in e1x.values()) for i in range(3)))

    # ---- 3. #3940 on the i9 ------------------------------------------------------------------------------------
    FRd, verdict = front_ranks()
    say("")
    say("== 3. #3940 front-ranks, bench-front-ranks-i9 (bundle %s, sha256 asserted)" % FR[1][:12])
    for (build, corpus), d in FRd.items():
        say("  %-7s %-18s n=%d out %d B" % (build, corpus, d["n"], d["out"]))
        for f in ("wall", "api_s", "cpu", "read_s", "verify_s"):
            x = d[f]
            say("     %-8s base %8.2f cand %8.2f  diff %+8.2f  ratio of medians %.4f  paired median %.4f  "
                "paired geomean %.4f" % (f, x["base"], x["cand"], x["cand"] - x["base"], x["ratio_of_medians"],
                                        x["paired_median"], x["paired_geomean"]))
    vx = verdict["table"]["default"]["wikidata-x4"]
    say("  scorer's x4 default ratio %.4f [%.4f, %.4f] on base %.2f ms: it is the PROCESS wall (read + call + verify + "
        "exit), reproduced above as the paired geomean of `wall`" % (vx["ratio"], vx["lo"], vx["hi"], vx["base_ms"]))
    d = FRd[("default", "wikidata-x4")]
    api_save = d["api_s"]["base"] - d["api_s"]["cand"]
    api_rng = sorted([d["api_s"]["base"] * (1 - d["api_s"]["paired_median"]),
                      d["api_s"]["base"] * (1 - d["api_s"]["paired_geomean"]), api_save])
    cpu_save_x1 = (d["cpu"]["base"] - d["cpu"]["cand"]) / 4
    pred_ratio = 0.9500                         # map/prices.md:387 (plan.py run K: 139.47 of 146.81, -7.34 model wall)
    model_call, run_k_wall = 146.81, 7.34       # map/prices.md:387 and :443 (decode_parallel model 146.81)
    naive_cpu = 32.537 * 0.4058 - 34.534 * (1 - 0.00706)    # run K's stage deltas before the +1.44 overlap
    naive_wall = -naive_cpu * model_call / MODEL_TOTAL
    r_claim = (1 - 0.960) / (1 - pred_ratio)
    r_call = [x / (d["api_s"]["base"] * (1 - pred_ratio)) for x in api_rng]
    r_abs = [x / run_k_wall for x in api_rng]
    say("  call (api_s) saving %.2f ms (range %.2f .. %.2f) = %.1f%% of %.2f ms; CPU saving %.2f ms x1; "
        "wall per CPU ms %.3f (throughput conversion %.4f)" % (api_save, api_rng[0], api_rng[-1],
                                                               100 * api_save / d["api_s"]["base"], d["api_s"]["base"],
                                                               cpu_save_x1, api_save / cpu_save_x1, conv))
    say("  realisation against the planner (run K 0.9500, -%.2f model wall): claim %.2f (process-wall 0.960 used as a "
        "call ratio); corrected %.2f (against -%.2f) .. %.2f (against 5%% of the measured base), range %.2f .. %.2f" % (
            run_k_wall, r_claim, api_save / run_k_wall, run_k_wall, api_save / (d["api_s"]["base"] * (1 - pred_ratio)),
            min(r_abs), max(r_call)))
    say("  against run K's naive stage deltas before overlap (%.2f ms x1, %.2f model wall): wall %.2f .. %.2f, CPU %.2f" % (
        -naive_cpu, naive_wall, api_save / naive_wall, api_save / (d["api_s"]["base"] * naive_wall / model_call),
        cpu_save_x1 / -naive_cpu))
    say("  CAL/VERDICT.md:21-22 credits 5.4 ms wall = 14.1 ms x1 (0.67x of 21.0): the call actually saved %.1f ms wall "
        "= %.1f model / %.1f real ms x1 (%.2f .. %.2f x of 21.0)" % (
            api_save, api_save / (M["wall"] / MODEL_TOTAL), api_save / conv,
            api_rng[0] / conv / 21.0, api_rng[-1] / (M["wall"] / MODEL_TOTAL) / 21.0))
    dd = FRd[("default", "wikidata-distinct")]
    say("  distinct: call saving %.2f ms on %.1f ms (%.4f), %.2f ms per 838.8 MB; process ratio %.4f (no misread there)" % (
        dd["api_s"]["base"] - dd["api_s"]["cand"], dd["api_s"]["base"], dd["api_s"]["ratio_of_medians"],
        (dd["api_s"]["base"] - dd["api_s"]["cand"]) * OUT_B / dd["out"], dd["wall"]["paired_geomean"]))

    # ---- 3b. c from the par_fused stack bench -------------------------------------------------------------------
    SB = stack_bench()
    say("")
    say("== 3b. Composition factor from bench-worker-kernel-stack-i9 (bundle %s, sha256 asserted), cell 10t_par_fused"
        % WKS[1][:12])
    c_rob = []
    for build, res in SB.items():
        say("  %s: pf_base rounds (ms/order position) %s; median minflt %d, RSS %.0f MB (output not fresh)" % (
            build, " ".join("%.1f/%d" % x for x in res["base_rounds"]), res["minflt"], res["rss_mb"]))
        sums = {k: 0.0 for k in ("report", "geomean", "paired_median", "ratio_of_medians", "geomean_r2")}
        for arm in ("pf_v6b", "pf_p6", "pf_r7a", "pf_r7b", "pf_v6b_p6", "pf_stack"):
            x = res[arm]
            sp = 1 - x["pred"]
            say("    %-10s pred %.4f | report %.4f (geomean %.4f) -> %.2fx; paired median %.4f -> %.2fx; ratio of "
                "medians %.4f -> %.2fx; geomean without rounds 0-1 %.4f -> %.2fx" % (
                    arm, x["pred"], x["report"], x["geomean"], (1 - x["report"]) / sp, x["paired_median"],
                    (1 - x["paired_median"]) / sp, x["ratio_of_medians"], (1 - x["ratio_of_medians"]) / sp,
                    x["geomean_r2"], (1 - x["geomean_r2"]) / sp))
            if arm in ("pf_v6b", "pf_p6", "pf_r7a", "pf_r7b"):
                for k in sums:
                    sums[k] += 1 - x[k]
        st_ = res["pf_stack"]
        say("    stack saving against the sum of the four measured arms: report statistic %.3f; paired median %.3f; "
            "ratio of medians %.3f; without rounds 0-1 %.3f" % tuple(
                (1 - st_[k]) / sums[k] for k in ("report", "paired_median", "ratio_of_medians", "geomean_r2")))
        c_rob += [(1 - st_["paired_median"]) / (1 - st_["pred"]), (1 - st_["ratio_of_medians"]) / (1 - st_["pred"])]
    c_robust = med(c_rob)
    say("  robust c (paired median, ratio of medians; both builds): %s -> central %.3f. The claim's 1.051 is the "
        "default build's paired geomean, which carries pf_base's two cold first runs" % (
            ", ".join("%.3f" % x for x in c_rob), c_robust))

    # ---- 4. requirement --------------------------------------------------------------------------------------
    anchor = M["wall"] / MODEL_TOTAL
    dwall = M["wall"] - TARGET
    need = {"real S-prop": dwall / conv, "real S-fixed": dwall / 0.4, "anchor": dwall / anchor}
    say("")
    say("== 4. Requirement: 10 GB/s = %.2f ms; %.2f ms of wall to remove" % (TARGET, dwall))
    say("  realised ms x1: real (S proportional) %.1f, real (S fixed) %.1f, model at the anchor %.5f: %.1f" % (
        need["real S-prop"], need["real S-fixed"], anchor, need["anchor"]))
    c_claim = {"1.051": (1 - 0.9135) / (1 - 0.9177), "0.836": 1 - 0.1641, "0.669": r_claim * (1 - 0.1641)}
    say("  claim's c: " + ", ".join("%.3f" % v for v in c_claim.values()) +
        "; corrected 'direct' c = r(#3940) x (1 - alpha) = %.2f .. %.2f, one front-CPU body only (no stack factor)" % (
            r_call[0] * 0.8359, r_call[-1] * 0.8359))
    rest_wall = dwall - api_save
    need_rest = {"real S-prop": rest_wall / conv, "real S-fixed": rest_wall / 0.4, "anchor": rest_wall / anchor}
    say("  after #3940's measured %.2f ms: %.2f ms wall -> realised %.1f (real S-prop) / %.1f (S fixed) / %.1f (anchor)" % (
        api_save, rest_wall, *need_rest.values()))
    CS = (1.051, c_robust, 0.836)
    for c in CS:
        say("    c %.3f: priced savings needed, all bodies %.1f / %.1f / %.1f; from the others after #3940's measured "
            "saving %.1f / %.1f / %.1f" % (c, *[v / c for v in need.values()], *[v / c for v in need_rest.values()]))

    # ---- 5. stacks ---------------------------------------------------------------------------------------------
    say("")
    say("== 5. Stacks (model ms x1). Claim's table re-summed, then corrected with the checks and measurements")
    fold_step, fold_band = 740_600 / 2_670_000, 0.182          # INV1/bands.md (fold removes 27.7% steps, 18.2% bands)
    claim = {  # id: (family, realistic, ceiling) after the claim's kept factors (w-feed-w-composition.md W2 table)
        "#3940": ("front", 0.05 * MODEL_TOTAL, 23.8 * MODEL_TOTAL / 329.38), "FJ1": ("front", 1.70, 23.40),
        "MTF": ("front", 2.5 * 0.75, 8.53 * 0.75), "Huffman": ("front", 0.0, 2.70), "magic": ("front", 0.0, 3.60),
        "fold+PPL": ("construction", 6.28, 14.36), "P0": ("construction", 1.57, 3.04),
        "misp": ("construction", 2.5 * (1 - fold_step), 8.69 * (1 - fold_step)),
        "aa-int": ("construction", 3.2 * (1 - fold_band), 7.6 * (1 - fold_band)),
        "rope": ("construction", 0.81 * 0.6, 8.07 * 0.6), "sched": ("scheduling", 0.0, 2.5), "crc": ("crc", 0.0, 4.9)}
    ex = {"mtf": 7.37 / 4, "pass1": 15.85 / 4, "induction": 23.96 / 4, "wiring": 33.83 / 4, "chase": 22.83 / 4}

    def e1_claim(fams):
        e = dict(ex)
        if "front" in fams:
            e["pass1"] = 0.0
        if "construction" in fams:
            e["induction"] *= 1 - fold_step
            e["wiring"] *= 1 - fold_band
        return (e["mtf"] + e["pass1"] + e["induction"] + e["chase"]) * 0.835 - 3.94, sum(e.values()) - 0.81

    vis_claim = M_X1 * (2.6 - 0.557) * 1e-6
    r_e1, c_e1 = e1_claim({"front", "construction"})
    sr = sum(v[1] for v in claim.values()) + r_e1
    sc = sum(v[2] for v in claim.values()) + c_e1
    say("  claim: E1 under the stack %.2f / %.2f; realistic %.1f; ceiling %.1f without visits, %.1f with the visit "
        "oracle %.2f" % (r_e1, c_e1, sr, sc, sc + vis_claim, vis_claim))
    def gbs(credit, a, b, c):
        """GB/s range: anchor conversion on the low sum, real conversion on the high sum; credit = ms wall fixed"""
        return OUT_B / (M["wall"] - credit - anchor * c * a) / 1e6, OUT_B / (M["wall"] - credit - conv * c * b) / 1e6

    for lbl, s_ in (("realistic", sr), ("ceiling w/o visits", sc), ("ceiling + visits", sc + vis_claim)):
        say("    %-19s c needed %.2f (real) .. %.2f (anchor); GB/s (anchor .. real conv): " % (
            lbl, need["real S-prop"] / s_, need["anchor"] / s_) + "; ".join(
            "c %.3f %.2f .. %.2f" % (c, *gbs(0.0, s_, s_, c)) for c in CS + (c_claim["0.669"],)))
    # corrected E1 (checker: CPI part only, attribution 0.5 x removal 0.835 realistic, cost 9.85; floor cost 1.89)
    cpi = {k: v[2] for k, v in zip(("mtf", "pass1", "induction", "wiring", "chase"), e1x.values())}

    def e1_checked(fams, floor=1.89, drop_wiring=False):
        e = dict(cpi)
        if "front" in fams:
            e["pass1"] = 0.0
        if "construction" in fams:
            e["induction"] *= 1 - fold_step
            e["wiring"] *= 1 - fold_band
        if "visits" in fams:
            e["chase"] = 0.0                       # every visit removed: no chase left to un-stall
        if drop_wiring:
            e["wiring"] = 0.0                      # wiring stall already credited by aa-int at the measured wire price
        b = sum(e.values())
        return b * 0.5 * 0.835 - 9.85, b - floor

    say("  E1 checked standalone: realistic %.2f, ceiling %.2f (check: -1.86 / 17.24); under the stack %.2f / %.2f" % (
        *e1_checked(set()), *e1_checked({"front", "construction"})))
    vis_corr = M_X1 * (2.17 - 0.557) * 1e-6                 # vocab/prices.md:97-100 realistic 2.17 ns (chase 1.10)
    # corrected bodies other than #3940 (realistic low/high, ceiling low/high)
    corr_rest = {
        "FJ1": ("front", 0.70, 0.70, 11.10, 11.10),         # INV1/front-joint--1--check.md:7-13 (stated body inexact)
        "MTF": ("front", 1.875, 1.875, 6.40, 6.40),         # mtf--2--check.md:3-4 (2.5 realistic), c1 floor 8.53
        "Huffman": ("front", 0.0, 2.9, 2.70, 9.0),          # INV1/huffman.md:143,169 (~4.4 incl. magic ~1.5; 11.6 incl. 2.57)
        "magic": ("front", 0.0, 0.0, 3.60, 3.60),           # huffman--2--check.md:16-24 (body -0.1; family bound 3.60)
        "fold+PPL": ("construction", 6.28, 6.28, 14.36, 14.36),   # under check (manifest: checking)
        "P0": ("construction", 1.57, 1.57, 3.04, 3.04),     # VM only, under check
        "misp": ("construction", 0.0, 0.0, 8.69 * (1 - fold_step), 8.69 * (1 - fold_step)),  # induction--1--check.md:12-20
        "aa-int": ("construction", 3.2 * (1 - fold_band), 7.6 * (1 - fold_band), 7.6 * (1 - fold_band),
                   (st["seal"] + WIRE_MEASURED - 10.1) * (1 - fold_band)),    # W00 Pick 3 lb 10.1, real wire 20.42
        "rope": ("construction", 0.486, 0.486, 4.842, 4.842),  # under check
        "sched": ("scheduling", 0.0, 0.0, 2.5, 2.5), "crc": ("crc", 0.0, 0.0, 4.9, 4.9)}
    fams_all = {"front", "construction"}
    e1_lo = e1_checked(fams_all)
    e1_hi = e1_checked(fams_all, floor=0.81, drop_wiring=True)
    rr_lo = sum(v[1] for v in corr_rest.values()) + max(0.0, e1_lo[0])
    rr_hi = sum(v[2] for v in corr_rest.values()) + max(0.0, e1_hi[0])
    cc_lo = sum(v[3] for v in corr_rest.values()) + e1_lo[1]
    cc_hi = sum(v[4] for v in corr_rest.values()) + e1_hi[1]
    e1_vis = e1_checked(fams_all | {"visits"})
    e1_vis_hi = e1_checked(fams_all | {"visits"}, floor=0.81, drop_wiring=True)
    cv_lo = cc_lo - e1_lo[1] + e1_vis[1] + vis_corr
    cv_hi = cc_hi - e1_hi[1] + e1_vis_hi[1] + vis_corr
    say("  corrected (other bodies; #3940 measured separately): realistic %.1f .. %.1f; ceiling %.1f .. %.1f without "
        "visits, %.1f .. %.1f with the corrected visit oracle %.2f (E1's chase term dropped)" % (
            rr_lo, rr_hi, cc_lo, cc_hi, cv_lo, cv_hi, vis_corr))
    T1 = (("realistic", rr_lo, rr_hi), ("ceiling w/o visits", cc_lo, cc_hi), ("ceiling + visits", cv_lo, cv_hi))
    for lbl, a, b in T1:
        say("    T1 %-19s c needed %.2f .. %.2f; GB/s: " % (lbl, need_rest["real S-prop"] / b, need_rest["anchor"] / a) +
            "; ".join("c %.3f %.2f .. %.2f" % (c, *gbs(api_save, a, b, c)) for c in CS))
    for c in CS:
        nr, na = need_rest["real S-prop"] / c, need_rest["anchor"] / c
        say("    T1 visit body needed at c %.3f: others realistic %.1f .. %.1f; others at ceiling %.1f .. %.1f" % (
            c, nr - rr_hi, na - rr_lo, nr - cc_hi, na - cc_lo))
    say("    free visit oracle: corrected %.2f (%.2f net of E1's chase term); the claim's %.2f uses the stale chase price"
        % (vis_corr, vis_corr - (e1_lo[1] - e1_vis[1]), vis_claim))
    # T2: #3940 kept at its planner value inside the stack; ceiling at least its measured CPU saving
    k_r, k_c = claim["#3940"][1], max(claim["#3940"][2], cpu_save_x1 * MODEL_TOTAL / M["cpu"])
    t2 = (("realistic", k_r + rr_lo, k_r + rr_hi), ("ceiling w/o visits", claim["#3940"][2] + cc_lo, k_c + cc_hi),
          ("ceiling + visits", claim["#3940"][2] + cv_lo, k_c + cv_hi))
    say("  T2 (#3940 at its planner value %.2f inside the stack; ceiling %.2f .. %.2f):" % (k_r, claim["#3940"][2], k_c))
    for lbl, a, b in t2:
        say("    T2 %-19s %.1f .. %.1f; c needed %.2f .. %.2f; GB/s: " % (
            lbl, a, b, need["real S-prop"] / b, need["anchor"] / a) +
            "; ".join("c %.3f %.2f .. %.2f" % (c, *gbs(0.0, a, b, c)) for c in CS))
    for c in CS:
        nr, na = need["real S-prop"] / c, need["anchor"] / c
        say("    T2 visit body needed at c %.3f: others realistic %.1f .. %.1f; others at ceiling %.1f .. %.1f" % (
            c, nr - t2[0][2], na - t2[0][1], nr - t2[1][2], na - t2[1][1]))
    say("  E2 caps every composition that leaves %.3f B/B unchanged at %.2f GB/s; no checked body cuts traffic" % (
        M["bpb_sum_of_medians"], OUT_B / (M["bpb_sum_of_medians"] * OUT_B / CEIL_GBS)))

    # ---- 6. enumeration --------------------------------------------------------------------------------------
    say("")
    fams = ["construction", "crc", "front", "output-memory", "scheduling", "visits"]
    subs = [s for n in range(1, 7) for s in itertools.combinations(fams, n)]
    with_om = [s for s in subs if "output-memory" in s]
    say("== 6. Enumeration: %d non-empty family subsets, of which %d contain output-memory (the claim says 63 contain it)"
        % (len(subs), len(with_om)))

    def claim_union(sub, vcap):
        tot = sum(v[2] for v in claim.values() if v[0] in sub)
        if "output-memory" in sub:
            tot += e1_claim(set(sub))[1]
        if "visits" in sub:
            tot += vcap
        return tot

    def corr_union(sub, hi, with3940=False):
        tot = sum((v[4] if hi else v[3]) for v in corr_rest.values() if v[0] in sub)
        if with3940 and "front" in sub:
            tot += k_c if hi else claim["#3940"][2]
        if "output-memory" in sub:
            tot += (e1_checked(set(sub), floor=0.81, drop_wiring=hi and "construction" in sub) if hi
                    else e1_checked(set(sub)))[1]
        if "visits" in sub:
            tot += vis_corr
        return tot

    for c, cl in ((1.051, "1.051"), (c_robust, "%.3f" % c_robust), (0.836, "0.836"), (c_claim["0.669"], "0.669")):
        for nk in ("real S-prop", "anchor"):
            needc = need[nk] / c
            best = max(claim_union(s, vis_claim) for s in with_om)
            mins = []
            for n in range(1, 7):
                mins = [s for s in with_om if len(s) == n and claim_union(s, vis_claim) >= needc]
                if mins:
                    break
            say("  claim values  c %s %-11s need %6.1f max union %6.1f -> %s" % (
                cl, nk, needc, best, "; ".join("+".join(x) for x in mins) or "NONE"))
    for c in CS:
        for nk in ("real S-prop", "anchor"):
            needc = need_rest[nk] / c
            for hi in (False, True):
                best = max(corr_union(s, hi) for s in with_om)
                mins = []
                for n in range(1, 7):
                    mins = [s for s in with_om if len(s) == n and corr_union(s, hi) >= needc]
                    if mins:
                        break
                say("  T1 corrected %-4s c %.3f %-11s need %6.1f (after #3940) max union %6.1f -> %s" % (
                    "high" if hi else "low", c, nk, needc, best, "; ".join("+".join(x) for x in mins) or "NONE"))
    for c in CS:
        for nk in ("real S-prop", "anchor"):
            needc = need[nk] / c
            for hi in (False, True):
                best = max(corr_union(s, hi, True) for s in with_om)
                mins = []
                for n in range(1, 7):
                    mins = [s for s in with_om if len(s) == n and corr_union(s, hi, True) >= needc]
                    if mins:
                        break
                say("  T2 corrected %-4s c %.3f %-11s need %6.1f max union %6.1f -> %s" % (
                    "high" if hi else "low", c, nk, needc, best, "; ".join("+".join(x) for x in mins) or "NONE"))
    print("\n".join(L))


if __name__ == "__main__":
    main()
