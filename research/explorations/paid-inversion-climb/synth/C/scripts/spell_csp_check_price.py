#!/usr/bin/env python3
"""spell_csp_check_price.py: checker's re-price of CSP (class-split page spelling, INV1/spelling.md S1).

Build-free arithmetic on recorded inputs only:
  * the inventor's itemised price (spell_csp_price.py, imported unchanged, so its numbers are reproduced here);
  * the raw i9 PMU counts of the 0.5.35 spelling kernel (long-visit-residual), read from the evidence commit
    a6ed34db126687004e7b78317bae502502d92f91:long-visit-pmu-i9/run-20261223T001034Z.tar.gz (sha256 checked against
    research/explorations/long-visit-residual/pmu-i9/readback/bundle.sha256). The archive is parsed as JSON only;
    nothing in it is executed. Streams (lv_pmu, default build, count-warm, 1 thread, 5.3 GHz): `short` = the short
    codes alone, `long` = the LONG codes alone (true lengths, in tour order), `real` = the shipped stream;
  * the recorded corrections of INV/vocab/prices.md: first-touch coupling tax 5.6-13.6% on a traffic-neutral saving
    (whole-call reconciliation), checked bookkeeping read with a 1.3x margin (calibration rule 8).

Model A = the inventor's items + the recorded corrections. Model B = a measured analog: pass 1 at the shipped short
stream's achieved slot rate (memory stall per code either scaled with the work or held constant), pass 2 at the
shipped LONG-only stream's achieved non-stall slot rate plus its measured memory stall a LONG, mispredicts at
max(CSP's own rate, the LONG-only stream's), then the same corrections. Cycles convert to ms x1 at 4.881 GHz.

    python3 spell_csp_check_price.py [--json OUT]
"""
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
sys.path.insert(0, str(HERE.parent))
import spell_csp_price as P  # noqa: E402  (the inventor's pricer, unchanged)

GHZ = P.GHZ
BAR = P.BAR
COMMIT = "a6ed34db126687004e7b78317bae502502d92f91"
MEMBER = "long-visit-pmu-i9/run-20261223T001034Z.tar.gz"
SHA = (REPO / "research/explorations/long-visit-residual/pmu-i9/readback/bundle.sha256").read_text().split()[0]
TAX = dict(low=0.056, mid=0.096, high=0.136)
MARGIN = 1.3


def pmu_streams():
    raw = subprocess.run(["git", "-C", str(REPO), "show", f"{COMMIT}:{MEMBER}"], check=True,
                         capture_output=True).stdout
    got = hashlib.sha256(raw).hexdigest()
    assert got == SHA, (got, SHA)
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        name = next(m.name for m in tf.getmembers() if m.name.endswith("counts.jsonl"))
        lines = tf.extractfile(name).read().decode().splitlines()
    acc, region = {}, {}
    for line in lines:
        r = json.loads(line)
        if r.get("meta") or r.get("build") != "default" or r.get("mode") != "count-warm":
            continue
        key = (r["corpus"], r["stream"])
        region[key] = r["region"]
        reps = r["region"]["reps"]
        for k, v in r["counts"].items():
            acc.setdefault(key, {}).setdefault(k, []).append(v / reps)
    out = {}
    for key, d in acc.items():
        g = region[key]
        out[key] = dict(codes=g["codes"], visits=g["visits"], out_bytes=g["out_bytes"],
                        **{k: statistics.median(v) for k, v in d.items()})
    return out, got


def model_b(t, tag, S, L, R, inv_real, misp_cyc, chase_cyc, margin):
    """Measured-analog price of CSP for one regime. S/L/R: short, LONG-only and real streams (per-unit ratios are
    taken from them; totals from t). Returns cycles by item."""
    u1 = P.U["pass1"] + P.U["page_ovh"]                         # 6.375 fused uops a code (inventor's count)
    u1_book = 0.5                                               # of which checkpoints 2/8 + guards 2/8
    s_rate = S["uops_ret"] / S["cycles"]
    s_rate_ns = S["uops_ret"] / (S["cycles"] - S["stall_mem"])
    s_stall = S["stall_mem"] / S["codes"]
    p1_prop = u1 / s_rate
    p1_const = s_stall + u1 / s_rate_ns
    p1 = 0.5 * (p1_prop + p1_const)
    # pass 2: CSP uops a LONG = walk 8 + fill (inventor's mix for this regime) + mask 62 a page
    fb = t["frac_b"]
    iters_b = t["b_iters_per_long"] / fb if fb else 0.0
    fill = (1 - fb) * (P.U["fill_common"] + P.U["fill_a"]) + fb * (P.U["fill_common"] + P.U["fill_b_base"]
                                                                  + P.U["fill_b_iter"] * iters_b)
    mask_pl = P.U["mask"] * t["pages"] / t["long"]
    u2 = P.U["walk"] + fill + mask_pl
    u2_book = P.U["walk"] + 21 + mask_pl                         # walk, position recovery, mask
    v = L["visits"]
    l_stall = L["stall_mem"] / v
    l_misp = L["misp_all"] / v
    l_rate = L["uops_ret"] / (L["cycles"] - L["stall_mem"] - L["misp_all"] * misp_cyc)
    exits_pl = t["batches_per_page"] * t["pages"] / t["long"]
    misp = max(0.23 + exits_pl, l_misp)
    p2 = l_stall + u2 / l_rate + misp * misp_cyc
    items = {
        "pass 1 (all codes)": t["m"] * p1,
        "pass 2 (LONG fill, mask, walk, recovery, mispredicts, memory stall)": t["long"] * p2,
        "chase pi load": t["m"] * chase_cyc,
        "capture tables": t["codes_dict"] * P.U["table_per_code"] / 3.5,
    }
    book = (t["m"] * u1_book / s_rate_ns + t["long"] * u2_book / l_rate + t["m"] * chase_cyc
            + t["codes_dict"] * P.U["table_per_code"] / 3.5)
    items["bookkeeping margin (x%.1f on checkpoints, guards, mask, walk, recovery, chase, tables)" % margin] = \
        (margin - 1) * book
    csp = sum(items.values())
    ship = R["cycles"] * t["scale"]
    return dict(p1_prop=p1_prop, p1_const=p1_const, p1=p1, p2=p2, u2=u2, l_rate=l_rate, s_rate=s_rate,
                s_rate_ns=s_rate_ns, l_stall=l_stall, l_misp=l_misp, misp=misp, ship=ship, inv_real=inv_real,
                items=items, csp=csp, book=book, saving=ship - csp)


def ms(c):
    return c / (GHZ * 1e6)


def main():
    st, sha = pmu_streams()
    cen = json.loads((HERE.parent / "out/spell_csp_census.json").read_text())
    rep = json.loads((HERE.parent / "out/spell_csp_replay.json").read_text())
    res = dict(pmu_sha256=sha, streams={f"{a}/{b}": v for (a, b), v in st.items()}, regimes={})
    print(f"PMU bundle sha256 {sha} (matches bundle.sha256)")
    for (corp, strm) in sorted(st):
        d = st[(corp, strm)]
        if strm in ("short", "long", "real"):
            unit = d["visits"] if strm == "long" else d["codes"]
            print(f"  {corp:4s} {strm:5s} cycles {d['cycles'] / 1e6:8.2f}M  per unit {d['cycles'] / unit:6.3f}  "
                  f"slots {d['uops_ret'] / unit:6.2f}  stall_mem {d['stall_mem'] / unit:5.3f}  misp "
                  f"{d['misp_all'] / unit:5.3f}  (unit = {'LONG' if strm == 'long' else 'code'}, n {unit:,})")
    for tag, corpora in (("x1", ["x1"]), ("dev", ["c00", "c07"])):
        t = P.regime(tag, cen, rep)
        inv = {c: P.price(t, tag, c) for c in P.CASES}
        r = dict(totals=t, inventor={c: dict(saving_ms=v["saving_ms"], breakeven=v["breakeven_pass1"],
                                             items=v["items"]) for c, v in inv.items()})
        print(f"\n== {tag}: inventor floor {inv['floor']['saving_ms']:.2f} / realistic "
              f"{inv['realistic']['saving_ms']:.2f} / pessimistic {inv['pessimistic']['saving_ms']:.2f} ms x1 "
              f"(reproduced by importing spell_csp_price.py)")
        # ---- Model A: inventor's realistic items + margin + tax ----
        it = {w: v for w, v, _ in inv["realistic"]["items"]}
        book_a = sum(v for w, v in it.items() if w.startswith(("page LONG mask", "mask walk", "batch loop exits",
                                                                "chase:", "capture:")))
        p1_ms = it["pass 1: one 16 B slot store and true advance per code (all codes)"]
        book_a += p1_ms * 0.5 / (P.U["pass1"] + P.U["page_ovh"])          # checkpoints + guards share of pass 1
        fill_ms = it["pass 2 fill per LONG: position recovery, loads, exact copy"]
        book_a += fill_ms * 21 / inv["realistic"]["fill_uops_per_long"]    # recovery share of the fill
        a_pre = inv["realistic"]["saving_ms"] - (MARGIN - 1) * book_a
        A = {k: a_pre * (1 - x) for k, x in TAX.items()}
        A_nomargin = {k: inv["realistic"]["saving_ms"] * (1 - x) for k, x in TAX.items()}
        ceil = {k: inv["floor"]["saving_ms"] * (1 - x) for k, x in TAX.items()}
        print(f"  Model A: bookkeeping at inventor rates {book_a:.2f} ms; x{MARGIN} margin -> pre-tax {a_pre:.2f}; "
              f"after tax low/mid/high {A['low']:.2f} / {A['mid']:.2f} / {A['high']:.2f}  (no margin: "
              f"{A_nomargin['low']:.2f} / {A_nomargin['mid']:.2f} / {A_nomargin['high']:.2f})")
        print(f"  ceiling (inventor floor case, tax low/mid): {ceil['low']:.2f} / {ceil['mid']:.2f}")
        # break-even pass 1 under Model A (mid tax, margin): pass-1 cycles a code at which the net saving == bar
        need = BAR / (1 - TAX["mid"])
        be_a = inv["realistic"]["pass1_cycles_per_code"] - (need - a_pre) * GHZ * 1e6 / t["m"]
        be_a0 = inv["realistic"]["pass1_cycles_per_code"] - (need - inv["realistic"]["saving_ms"]) * GHZ * 1e6 / t["m"]
        print(f"  Model A break-even pass 1 (mid tax): {be_a:.3f} cyc/code with margin, {be_a0:.3f} without "
              f"(inventor, no tax: {inv['realistic']['breakeven_pass1']:.3f}; floor 1.594)")
        r["model_a"] = dict(bookkeeping_ms=book_a, pre_tax=a_pre, after_tax=A, no_margin=A_nomargin, ceiling=ceil,
                            breakeven_margin=be_a, breakeven_nomargin=be_a0)
        # ---- Model B: measured analog, per corpus ----
        r["model_b"] = {}
        for corp in corpora:
            S, L, R = st[(corp, "short")], st[(corp, "long")], st[(corp, "real")]
            tt = dict(t)
            if tag == "x1":
                tt["scale"] = 1.0
            else:
                tt["scale"] = t["n"] / R["out_bytes"]
            misp_cyc = P.SHIP[tag]["misp"]
            out = {}
            for margin in (1.0, MARGIN):
                b = model_b(tt, tag, S, L, R, inv_real=None, misp_cyc=misp_cyc, chase_cyc=0.10, margin=margin)
                out[margin] = b
            b0, b1 = out[1.0], out[MARGIN]
            net = {k: ms(b1["saving"]) * (1 - x) for k, x in TAX.items()}
            net0 = {k: ms(b0["saving"]) * (1 - x) for k, x in TAX.items()}
            # break-even pass 1 under Model B (mid tax, margin)
            other = b1["csp"] - tt["m"] * b1["p1"]
            be_b = (b1["ship"] - other - need * GHZ * 1e6) / tt["m"]
            print(f"  Model B [{corp}]: shipped {ms(b1['ship']):.2f} ms (real stream x {tt['scale']:.3f}); pass 1 "
                  f"{b1['p1_prop']:.3f}-{b1['p1_const']:.3f} (central {b1['p1']:.3f}) cyc/code at short-stream slot "
                  f"rate {b1['s_rate']:.3f} ({b1['s_rate_ns']:.3f} non-stall); pass 2 {b1['p2']:.2f} cyc/LONG "
                  f"({b1['u2']:.1f} uops at {b1['l_rate']:.3f}/cycle + stall {b1['l_stall']:.2f} + misp "
                  f"{b1['misp']:.3f} x {misp_cyc})")
            for w, v in b1["items"].items():
                print(f"      {ms(v):8.3f} ms  {w}")
            print(f"    saving pre-tax {ms(b0['saving']):.2f} (no margin) / {ms(b1['saving']):.2f} (margin); after tax "
                  f"low/mid/high {net['low']:.2f} / {net['mid']:.2f} / {net['high']:.2f} (no margin "
                  f"{net0['low']:.2f} / {net0['mid']:.2f} / {net0['high']:.2f}); break-even pass 1 {be_b:.3f} cyc/code")
            # split of the gross (no-margin) saving into a LONG part and a short part, for L257
            if tag == "x1":
                ship_long = t["long"] * P.SHIP["x1"]["long"]
                ship_short = t["short"] * P.SHIP["x1"]["short"]
                long_part = ship_long - t["long"] * (b0["p2"] + b0["p1"])
                short_part = ship_short - t["short"] * b0["p1"]
                print(f"    split (no margin, pre-tax): LONG part {ms(long_part):.2f} ms (L257 control-flow ceiling "
                      f"6.3-7.1), short part {ms(short_part):.2f} ms, whole-set chase+tables "
                      f"{ms(b0['items']['chase pi load'] + b0['items']['capture tables']):.2f} ms")
                r["split"] = dict(long_ms=ms(long_part), short_ms=ms(short_part))
            r["model_b"][corp] = dict(p1=b1["p1"], p1_prop=b1["p1_prop"], p1_const=b1["p1_const"], p2=b1["p2"],
                                      u2=b1["u2"], ship_ms=ms(b1["ship"]), pre_tax_nomargin=ms(b0["saving"]),
                                      pre_tax_margin=ms(b1["saving"]), after_tax=net, after_tax_nomargin=net0,
                                      breakeven=be_b, items={w: ms(v) for w, v in b1["items"].items()})
        res["regimes"][tag] = r
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(res, indent=1, default=str) + "\n")


if __name__ == "__main__":
    main()
