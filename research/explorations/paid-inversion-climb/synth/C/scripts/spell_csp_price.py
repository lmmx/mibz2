#!/usr/bin/env python3
"""spell_csp_price.py: itemised charged price of class-split page spelling (CSP) against the shipped spelling loop.

Build-free arithmetic. Inputs:
  * measured shipped prices, i9 PMU readback of the 0.5.35 production kernel (1 thread, warm, 5.3 GHz):
    research/explorations/long-visit-residual/pmu-i9/readback/extras.txt
      x1:  short code 2.98 cycles (11.55 instr), LONG visit 46.8 cycles (floor 19.4 + ordering 20.5 + bytes 6.9),
           0.825 entry mispredicts a visit at 24.8 cycles; warm user 3,001 cycles a 4 KiB output page
      c00/c07 (held-out): short 3.02/3.01, LONG 45.7/46.3 cycles, a mispredict 24.4 cycles
  * full x1 counts: synth/tools.py T.N (m) and research/cost-map/results/block-costs.tsv (long_spells, num_pages)
  * capture ratios: spell_csp_census.py --json and spell_csp_replay.py --json (class split, 64 B iterations, batches)
Units: core cycles, converted to ms x1 at the 10-thread clock 4.881 GHz (map/prices.md:65), times a transfer factor.

    python3 spell_csp_price.py CENSUS.json REPLAY.json [--json OUT]
"""
import csv
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve()
INV = HERE.parents[3]
REPO = HERE.parents[6]
sys.path.insert(0, str(INV / "synth"))
import tools as T  # noqa: E402

GHZ = 4.881
BAR = T.BAR_MS

# ---- shipped (measured) -------------------------------------------------------------------------------
SHIP = {"x1": dict(short=2.98, long=46.8, misp=24.8, long_bytes=99.8),
        "dev": dict(short=3.015, long=46.0, misp=24.4, long_bytes=53.3)}

# ---- CSP per-unit fused-uop counts (derivations in spelling.md section 2.1) ------------------------------
U = dict(
    pass1=5.875,         # per code, 8x unrolled: tape movsx + adv load + slot load + store + add = 5,
                         # + per 8 codes 2 checkpoint stores, 2 guard tests (p0 <= limit - 16 - 4*max_adv), 3 loop
                         # (codes arrive pre-scaled as signed 2w from the chase, so no shift)
    page_ovh=0.5,        # per code: the shipped per-page call and set-up overhead (11.55 - 11 instr), kept as is
    mask=46 + 16,        # per page: 16 YMM loads, 8 vpacksswb, 8 vpermq, 8 vpmovmskb, 6 combine; 16 word-transition
    walk=8,              # per LONG: tzcnt, blsr, branch-free word advance (4), index (2)
    fill_common=28,      # per LONG: position recovery 21 (cp load, group load, 3 extracts, 3 adv loads, 2 adds,
                         # 6 select, 1 add), code/len/src loads 4, class test 1, loop 2
    fill_a=13,           # 17..64 B with the head already stored: 2 min, 3 loads, 3 stores
    fill_b_base=7,       # > 64 B: tail 6 + set-up 1
    fill_b_iter=6,       # per 64 B step: 2 YMM loads, 2 YMM stores, add, cmp/jcc
    table_per_code=7,    # capture-time tables per dictionary code (pi, adv, src, slot copy)
)
# issue rates (fused uops a cycle) and other assumptions: floor / realistic / pessimistic
CASES = {
    "floor":       dict(r1=4.0, rmask=4.0, rfill=4.0, p1_floor=1.5, p1_add=0.0, misp2=0.15, bytes=0.6,
                        chase=0.0, l1=0.0, exit_per_page=None, tau=1.0),
    "realistic":   dict(r1=3.19, rmask=3.5, rfill=3.0, p1_floor=1.5, p1_add=0.0, misp2=0.23, bytes=1.2,
                        chase=0.10, l1=0.0, exit_per_page=None, tau=1.0),
    "pessimistic": dict(r1=3.19, rmask=3.0, rfill=2.6, p1_floor=1.5, p1_add=0.40, misp2=0.40, bytes=1.2,
                        chase=0.25, l1=0.10, exit_per_page=1.0, tau=0.7),
}


def x1_totals():
    longs = pages = 0
    with open(REPO / "research/cost-map/results/block-costs.tsv") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if r["is_open"] == "1":
                longs += int(r["long_spells"])
                pages += int(r["num_pages"])
    return dict(m=T.N["m"], n=T.N["n"], long=longs, pages=pages, blocks=233, codes_dict=233 * 1839)


def regime(tag, cen, rep):
    c, k = cen[tag], rep["counts"][tag]
    if tag == "x1":
        t = x1_totals()
        b_iters = k["b_iters"] / k["long"] * (SHIP["x1"]["long_bytes"] / (c["long_bytes"] / c["long"]))
    else:  # a held-out corpus of the same output size: m/n and class mix from the 8 dev captures
        n = T.N["n"]
        m = round(n * c["m"] / c["n"])
        lg = round(m * c["long"] / c["m"])
        t = dict(m=m, n=n, long=lg, pages=round(m * c["pages"] / c["m"]), blocks=233,
                 codes_dict=233 * round(1839 * (c["m"] / c["n"]) / (T.N["m"] / T.N["n"])))
        b_iters = k["b_iters"] / k["long"]
    t["short"] = t["m"] - t["long"]
    t["frac_b"] = k["long_b"] / k["long"]
    t["b_iters_per_long"] = b_iters
    t["batches_per_page"] = k["batches"] / k["pages"]
    return t


def price(t, tag, case):
    a = CASES[case]
    s = SHIP[tag]
    ship = t["short"] * s["short"] + t["long"] * s["long"]
    items = []
    p1 = max(a["p1_floor"], (U["pass1"] + U["page_ovh"]) / a["r1"]) + a["p1_add"]
    items.append(("pass 1: one 16 B slot store and true advance per code (all codes)", t["m"] * p1, "PRICED"))
    items.append(("page LONG mask (sign of pre-scaled class codes) and word transitions",
                  t["pages"] * U["mask"] / a["rmask"], "PRICED"))
    items.append(("mask walk per LONG", t["long"] * U["walk"] / a["rmask"], "PRICED"))
    fb = t["frac_b"]
    iters_b = t["b_iters_per_long"] / fb if fb else 0.0
    fill = (1 - fb) * (U["fill_common"] + U["fill_a"]) + fb * (U["fill_common"] + U["fill_b_base"]
                                                              + U["fill_b_iter"] * iters_b)
    items.append(("pass 2 fill per LONG: position recovery, loads, exact copy", t["long"] * fill / a["rfill"],
                  "PRICED"))
    items.append(("pass 2 class/trip mispredicts", t["long"] * a["misp2"] * s["misp"], "UNKNOWN rate"))
    items.append(("LONG byte volume residual", t["long"] * a["bytes"], "PRICED"))
    exits = t["pages"] * (a["exit_per_page"] if a["exit_per_page"] is not None else t["batches_per_page"])
    items.append(("batch loop exits (one mispredict a batch of 4 pages or a tile)", exits * s["misp"], "PRICED"))
    items.append(("chase: pi lookup, one L1 load a visit", t["m"] * a["chase"], "UNKNOWN slack"))
    items.append(("capture: pi, adv, src and slot tables", t["codes_dict"] * U["table_per_code"] / a["rmask"],
                  "PRICED"))
    items.append(("L1 pressure of the added tables (pessimistic only)", t["m"] * a["l1"], "UNKNOWN"))
    csp = sum(v for _, v, _ in items)
    # codes in the guard tail of each block (4 * max_adv + 16 B, against the shipped 4,096 B exact tail) keep the
    # shipped price: deduct their share of the gross saving (max_adv 1,607 B on the captures -> 2,348 B a block)
    tail = t["blocks"] * max(0, 4 * 1607 + 16 - 4096) / t["n"]
    items.append(("guard tail on the shipped path (share of the gross saving)", (ship - csp) * tail, "PRICED"))
    csp += (ship - csp) * tail
    save_cyc = ship - csp
    ms = lambda cyc: cyc / (GHZ * 1e6)  # noqa: E731
    other = csp - t["m"] * p1
    be = (ship - other - BAR * GHZ * 1e6 / a["tau"]) / t["m"]  # pass-1 cycles a code at which saving == bar
    return dict(case=case, ship_cycles=ship, csp_cycles=csp, saving_cycles=save_cyc, breakeven_pass1=be,
                ship_ms=ms(ship), csp_ms=ms(csp), saving_ms=ms(save_cyc) * a["tau"], tau=a["tau"],
                pass1_cycles_per_code=p1, fill_uops_per_long=fill,
                items=[(w, round(ms(v), 3), cls) for w, v, cls in items])


def main():
    cen = json.loads(Path(sys.argv[1]).read_text())
    rep = json.loads(Path(sys.argv[2]).read_text())
    out = {}
    for tag in ("x1", "dev"):
        t = regime(tag, cen, rep)
        print(f"== {tag}: m {t['m']:,} long {t['long']:,} pages {t['pages']:,} frac_B {t['frac_b']:.3f} "
              f"B iters/LONG {t['b_iters_per_long']:.3f} batches/page {t['batches_per_page']:.3f}")
        out[tag] = dict(totals=t, cases={})
        for case in CASES:
            r = price(t, tag, case)
            out[tag]["cases"][case] = r
            print(f"  {case:11s} shipped {r['ship_ms']:.2f} ms, CSP {r['csp_ms']:.2f} ms; pass 1 "
                  f"{r['pass1_cycles_per_code']:.3f} cyc/code, fill {r['fill_uops_per_long']:.1f} uops/LONG; "
                  f"saving {r['saving_ms']:.2f} ms x1 (tau {r['tau']}) vs bar {BAR}; bar needs pass 1 <= "
                  f"{r['breakeven_pass1']:.3f} cyc/code")
            for w, v, cls in r["items"]:
                print(f"      {v:8.3f}  {w} [{cls}]")
    if "--json" in sys.argv:
        Path(sys.argv[sys.argv.index("--json") + 1]).write_text(json.dumps(out, indent=1) + "\n")


if __name__ == "__main__":
    main()
