#!/usr/bin/env python3
"""spell_s2_check_price.py: independent charged price of S2 `classtape-shipped-loop` (checker, cell-spelling 2).

Build-free arithmetic. Inputs, all existing records (nothing is measured here):
  * the raw counters of the i9 PMU run the inventor cites (bench-long-visit-pmu-i9, run-20261223T001034Z, 0.5.35
    default build, one pinned core, warm): counts.jsonl inside origin/evidence:long-visit-pmu-i9/
    run-20261223T001034Z.tar.gz (sha256 e96f17ea...), read with `git show` (no fetch, no ref change), or a path given
    with --counts. Per-unit contrasts are recomputed from it exactly as readback_extra.py does (medians over reps);
  * x1 counts: research/cost-map/results/block-costs.tsv (m, long_spells, dictionary codes = 256 + bands_short +
    bands_long) and synth/tools.py T.N; held-out regime: map's m/n 0.2247 and LONG 61.49% of bytes, with the PMU's
    c00/c07 per-unit prices; also the 8 dev captures' mix (out/spell_csp_census.json);
  * per-instruction facts from the shipped binary (spell_s2_check_asm.py): the short loop is 11 instructions /
    9 fused uops with `shl r11d,4`; the branch waits on `movzx eax, byte [rbp+r11]` (indexed L1 load, 5 cycles);
    the LONG path's long_word decode is 11 instructions / 9 fused uops that a pre-validated src/adv removes;
  * prices.md: branch_miss 3.65 ns (10t) for the construction class branch; ms x1 at 4.881 GHz (map/prices.md).

    python3 spell_s2_check_price.py [--counts counts.jsonl] [--json OUT]
"""
import csv
import hashlib
import io
import json
import statistics
import subprocess
import sys
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve()
INV = HERE.parents[3]
REPO = HERE.parents[6]
sys.path.insert(0, str(INV / "synth"))
import tools as T  # noqa: E402

GHZ = 4.881
BAR = T.BAR_MS
BUNDLE = "origin/evidence:long-visit-pmu-i9/run-20261223T001034Z.tar.gz"
BUNDLE_SHA = "e96f17ea9d0e1050a435b5e6fc8001ce7e5c57beb6e1dd489873e5efca47291b"
INVENTOR = dict(ceiling=3.0, realistic=1.2, pessimistic=-1.1)


def counts():
    if "--counts" in sys.argv:
        lines = Path(sys.argv[sys.argv.index("--counts") + 1]).read_text().splitlines()
    else:
        raw = subprocess.run(["git", "-C", str(REPO), "show", BUNDLE], check=True, capture_output=True).stdout
        assert hashlib.sha256(raw).hexdigest() == BUNDLE_SHA, "bundle hash mismatch"
        with tarfile.open(fileobj=io.BytesIO(raw)) as tf:
            m = next(x for x in tf.getmembers() if x.name.endswith("/counts.jsonl"))
            lines = tf.extractfile(m).read().decode().splitlines()
    return [json.loads(x) for x in lines][1:]


def pmu(recs, build, corpus):
    def med(stream, ev):
        v = [r["counts"][ev] for r in recs if (r["build"], r["corpus"], r["mode"], r["stream"]) ==
             (build, corpus, "count-warm", stream) and r["counts"] and r["counts"].get(ev) is not None]
        return statistics.median(v)

    def reg(stream):
        return next(r["region"] for r in recs if (r["build"], r["corpus"], r["mode"], r["stream"]) ==
                    (build, corpus, "count-warm", stream))
    g, gr = reg("short"), reg("real")
    codes, V = g["codes"] * g["reps"], gr["visits"] * gr["reps"]
    pv = lambda ev, a, z: (med(a, ev) - med(z, ev)) / V  # noqa: E731
    return dict(
        short_cyc=med("short", "cycles") / codes, short_uops=med("short", "uops_ret") / codes,
        short_instr=med("short", "instructions") / codes, short_stall_l1d=med("short", "stall_l1d") / codes,
        short_l1_miss=med("short", "ml_l1_miss") / codes, short_fe_slots=med("short", "idq_not_deliv") / codes,
        floor_cyc=pv("cycles", "sorted64", "short"), floor_uops=pv("uops_ret", "sorted64", "short"),
        order_cyc=pv("cycles", "fix64", "sorted64"), order_misp=pv("misp_all", "fix64", "sorted64"),
        order_recovery=pv("recovery_cyc", "fix64", "sorted64"), order_stall_mem=pv("stall_mem", "fix64", "sorted64"),
        len_misp=pv("misp_all", "real", "fix64"), bytes_cyc=pv("cycles", "real", "fix64"),
        visit_cyc=pv("cycles", "real", "short"), visit_misp=pv("misp_all", "real", "short"),
        long_bytes=gr["long_bytes"] / gr["visits"])


def x1_regime():
    rows = [r for r in csv.DictReader(open(REPO / "research/cost-map/results/block-costs.tsv"), delimiter="\t")
            if r["is_open"] == "1"]
    S = lambda k: sum(int(r[k]) for r in rows)  # noqa: E731
    m, lg = T.N["m"], S("long_spells")
    assert m == S("m")
    codes = sum(256 + int(r["bands_short"]) + int(r["bands_long"]) for r in rows)
    return dict(m=m, long=lg, short=m - lg, codes=codes, long_codes=S("bands_long"), n=T.N["n"])


def heldout_regimes(cen, p):
    n = T.N["n"]
    out = {}
    m = round(0.2247 * n)                                   # map: held-out m/n 0.2247, LONG 61.49% of bytes
    lg = round(0.6149 * n / p["long_bytes"])
    out["map"] = dict(m=m, long=lg, short=m - lg, n=n)
    c = cen["dev"]                                          # the 8 dev captures' mix at the same output size
    m2 = round(n * c["m"] / c["n"])
    lg2 = round(m2 * c["long"] / c["m"])
    out["dev_captures"] = dict(m=m2, long=lg2, short=m2 - lg2, n=n)
    for r in out.values():
        r["codes"] = round(233 * 1839.12 * (r["m"] / n) / (T.N["m"] / n))
        r["long_codes"] = round(0.2494 * r["codes"])
    return out


# case parameters: ceiling (every cost at its floor, every saving at its mechanism bound), realistic, pessimistic
CASES = {
    "ceiling": dict(shl="prop", entry_dc=5.0, long_uops="prop", len_dc=6.0, chase=0.0, build="floor", l1=0.0),
    "realistic": dict(shl=0.25, entry_dc=4.0, long_uops=2.0, len_dc=4.0, chase=0.075, build="branchfree", l1=0.01),
    "pessimistic": dict(shl=0.15, entry_dc=2.0, long_uops=1.25, len_dc=1.0, chase=0.25, build="branchy", l1=0.05),
}
# long_uops realistic: 9 removed fused uops at the 4-wide issue rate (2.25 cycles) less one predicted LONG-path check of
# an adv sentinel for words > 65,535 B (u16 adv; the shipped long_slot is u32), 0.25 cycles. Pessimistic: 5 effective.
# entry_dc: the removed widths load is an indexed L1 load (5 cycles, map/prices.md rand_hop_l1_32k); realistic 4 allows
# load-port contention (3 loads a short code). len_dc: post-recovery the shipped length class waits mov/shl/load/sub
# (about 7 cycles) while S2's adv is loaded before the entry branch; ceiling 6.
# chase (cycles a lane-step): ceiling 0 (pi applied where codes are packed, or the load hides in MLP slack);
# realistic 0.075 (one L1 load uop off the hop chain, stack-resident table: all 16 GPRs are live, spell_s2_check_asm.py);
# pessimistic 0.25 (a lane spilled or the table base rematerialised; L275 memory-held lane 0.4-0.7 ns a hop).
# build (cycles a dictionary code): floor 7 uops at 4/cycle (class test, pi store, adv store, LONG descriptor store, loop);
# realistic 12 uops at IPC 3.5 (slot copy or in-place 2c numbering, validation); pessimistic adds a 25% class
# mispredict (LONG is 24.9% of dictionary codes, seal order is data-dependent) at prices.md branch_miss.
LANE_STEPS_PER_HOP = 1 / (1 - 0.28)        # 26.8-28.7% idle lane-steps (chase-lane-drain); idle lanes run the body
LONG_DECODE_UOPS = 9                       # spell_s2_check_asm.py: long_word decode removed by pre-validated src/adv
BRANCH_MISS_CYC = 3.65 * GHZ               # prices.md branch_miss (10t) in cycles


def price(t, p, case):
    a = CASES[case]
    items = []
    shl = p["short_cyc"] / p["short_uops"] if a["shl"] == "prop" else a["shl"]
    items.append(("shl removed: 1 fused uop a short code (24.86 M x1)", -t["short"] * shl, "PRICED"))
    items.append(("entry branch resolves one indexed L1 load earlier: mispredicts x cycles",
                  -t["long"] * p["order_misp"] * a["entry_dc"], "UNKNOWN (bound PRICED)"))
    lu = LONG_DECODE_UOPS * p["floor_cyc"] / p["floor_uops"] if a["long_uops"] == "prop" else a["long_uops"]
    items.append(("LONG path: long_word decode (9 fused uops) removed by pre-validated src/adv", -t["long"] * lu,
                  "PRICED"))
    items.append(("length-class branches resolve on adv (already loaded): length mispredicts x cycles",
                  -t["long"] * p["len_misp"] * a["len_dc"], "UNKNOWN (bound PRICED)"))
    items.append(("chase: pi load on every lane-step (idle lanes included, 1.39 a hop)",
                  t["m"] * LANE_STEPS_PER_HOP * a["chase"], "UNKNOWN slack"))
    if a["build"] == "floor":
        b = 7 / 4.0
    elif a["build"] == "branchfree":
        b = 12 / 3.5
    else:
        b = 7 / 3.5 + 0.25 * BRANCH_MISS_CYC
    items.append(("capture: pi (and the stop entry), adv u16, LONG descriptors at negative i, slot' copy",
                  t["codes"] * b, "PRICED"))
    items.append(("L1 pressure: adv u16 (+1.8 KB a block on a ~31 KB dictionary set)", t["m"] * a["l1"], "UNKNOWN"))
    items.append(("fallback (i16 tape, u16 LONG advance): no x1 block", 0.0, "PROVED (chase_side check)"))
    net = sum(v for _, v, _ in items)
    ms = lambda c: c / (GHZ * 1e6)  # noqa: E731
    return dict(case=case, saving_ms=round(-ms(net), 3), shl_cyc=shl, long_uops_cyc=lu,
                items=[(w, round(ms(v), 3), cls) for w, v, cls in items])


def main():
    recs = counts()
    P = {c: pmu(recs, "default", c) for c in ("x1", "c00", "c07")}
    J = {c: pmu(recs, "jcc32", c) for c in ("x1", "c00", "c07")}
    cen = json.loads((HERE.parent / "out/spell_csp_census.json").read_text())
    out = dict(pmu_default=P, pmu_jcc32=J, regimes={}, prices={})
    for c in ("x1", "c00", "c07"):
        q = P[c]
        print(f"PMU {c}: short {q['short_cyc']:.3f} cyc, {q['short_uops']:.3f} uops, {q['short_instr']:.2f} instr "
              f"(retiring {q['short_uops'] / 4 / q['short_cyc']:.3f} of 4-wide, FE-bound slots "
              f"{q['short_fe_slots'] / 4 / q['short_cyc']:.4f}, stall_l1d {q['short_stall_l1d']:.3f} cyc, L1-miss loads "
              f"{q['short_l1_miss']:.4f}) | LONG floor {q['floor_cyc']:.2f} cyc {q['floor_uops']:.2f} uops | ordering "
              f"{q['order_cyc']:.2f} cyc {q['order_misp']:.3f} misp ({q['order_cyc'] / q['order_misp']:.1f} cyc each; "
              f"recovery {q['order_recovery'] / q['order_misp']:.2f}, stall_mem {q['order_stall_mem'] / q['order_misp']:.2f}"
              f" a misp) | length misp {q['len_misp']:.3f} | visit {q['visit_cyc']:.2f} cyc {q['visit_misp']:.3f} misp")
    x1 = x1_regime()
    ho_p = {k: statistics.mean(P[c][k] for c in ("c00", "c07")) for k in P["x1"]}
    regs = {"x1": (x1, P["x1"])}
    for k, r in heldout_regimes(cen, ho_p).items():
        regs[f"heldout_{k}"] = (r, ho_p)
    for name, (t, p) in regs.items():
        out["regimes"][name] = t
        out["prices"][name] = {}
        print(f"\n== {name}: m {t['m']:,} LONG {t['long']:,} short {t['short']:,} dictionary codes {t['codes']:,}")
        for case in CASES:
            r = price(t, p, case)
            out["prices"][name][case] = r
            print(f"  {case:11s} saving {r['saving_ms']:6.2f} ms x1 (bar {BAR}; {r['saving_ms'] / BAR:.2f} of it; wall "
                  f"{0.322 * r['saving_ms']:.2f}-{0.385 * r['saving_ms']:.2f} ms)")
            for w, v, cls in r["items"]:
                print(f"      {-v:+8.3f}  {w} [{cls}]")
    # mechanism bound: the most any renamed-code loop with the same branch outcomes can take on x1
    q = P["x1"]
    hard = (x1["short"] * q["short_cyc"] / q["short_uops"] + x1["long"] * (
        q["order_misp"] * 5.0 + q["len_misp"] * 6.0 + LONG_DECODE_UOPS * q["floor_cyc"] / q["floor_uops"]))
    free_misp = x1["long"] * (q["order_cyc"] + q["len_misp"] * q["order_cyc"] / q["order_misp"])
    out["bounds"] = dict(mechanism_ms=hard / GHZ / 1e6, all_spelling_mispredicts_free_ms=free_misp / GHZ / 1e6,
                         bar=BAR, inventor=INVENTOR)
    print(f"\nmechanism bound (shl at the measured issue rate, 5/6-cycle earlier resolution of every entry/length "
          f"mispredict, the 9-uop decode at the LONG floor's rate): {hard / GHZ / 1e6:.2f} ms x1 against the bar {BAR}")
    print(f"for scale: every LONG entry and length mispredict made free (not this mechanism): "
          f"{free_misp / GHZ / 1e6:.2f} ms x1")
    print(f"inventor: ceiling {INVENTOR['ceiling']}, realistic {INVENTOR['realistic']}, pessimistic "
          f"{INVENTOR['pessimistic']} ms x1")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
