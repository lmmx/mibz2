"""MODEL s7 pricing of the run-graph SPI constructor (angle spi-forest-kernel), constructor first.

Inputs: E1 Cachegrind per-function totals (out/e1-*.json, copied from cg/ by run_e1.sh: unc/chk builds, LL 256 KiB and 2 MiB, 4 TRAIN blocks
0 37 73 90 and DEV distinct block 700) and the E0 census (out/census-*.jsonl).  Prices: MODEL.md s2 + Corrections.

Conversion (per unit; unit = run for merge3, event = one child cell or chain step for dfs2):
  ns = Ir/4 * 0.205 + Bcm * 3.65 + (D1mr - DLmr_256K) * P_L2 + (DLmr_256K - DLmr_2M) * P_L3 + DLmr_2M * P_DRAM
  0.205 ns/cycle = MODEL's own cycle (short-code spell 2.98 cycles = 0.61 ns).  Ir/4 = 4-wide issue peak.
  P_L2 1.33 [1.02, 2.87] (MODEL random gather L2 with MLP; L1 dependent; L2 latency 14 cycles dependent)
  P_L3 4.45 [1.10, 8.8]  (MODEL L3 gather, already MLP-inclusive at ~3.15 lanes; 12-lane chase price; 43-cycle
                          dependent L3 latency for serial chains)
  P_DRAM merge (streams) 18.9 [0, 39.7]: 64 B at 3.39 GB/s a worker; prefetched; 64 B x 0.62 ns/B (MODEL write)
  P_DRAM dfs (random)    27.9 [8.0, 87.8]: 87.8 / 3.15 lanes; / 11 lanes; dependent DRAM hop (MODEL)
Write misses are charged only at the high end (store buffer hides them; DLmw_2M x 39.7 ns as RFO + writeback).
lo (floor projection, NOT measured): merge 22 Ir/run, 0.12 Bcm/run, streams free; dfs 30 Ir/event,
  0.40 Bcm/event, L2 hits hidden, L3 at the 12-lane chase price 1.10, DRAM at 8.0.
zero-mispredict floor (every corner ideal at once; NOT a forecast): dfs 25 Ir/event, 0 Bcm, L2 hits hidden, L3
  hits at 1.10, DRAM at 8.0; merge as lo; small terms central.
usage: python3 pricing.py        (prints the ledger; writes out/pricing.json)
"""
import json

NSC = 0.205
MP = 3.65
X1_R = 15.549e6                     # x1 runs (W1: TRAIN r 7,632,909 x 2.0371)


def load(tag):
    return json.load(open(f"out/e1-{tag}.json"))


def census(path):
    rows = [json.loads(l) for l in open(path)]
    S = {}
    for d in rows:
        for k, v in d.items():
            if isinstance(v, (int, float)) and not isinstance(v, bool):
                S[k] = S.get(k, 0) + v
    return S, len(rows)


TR, NTR = census("out/census-x1-train-comma.jsonl")
DV, NDV = census("out/census-distinct-dev-comma.jsonl")
EV_R = TR["events"] / TR["r"]                     # 1.8383
X1_EV = EV_R * X1_R

# units in the E1 block sets (from the kernel's own stdout counters)


def units(tag):
    r = ev = 0
    for l in open(f"out/e1-{tag}.stdout"):
        d = json.loads(l)
        r += d["r"]; ev += d["events"]
    return r, ev


def per_unit(set_, fn, unit):
    a = load(f"unc.262144.{set_}")[fn]; b = load(f"unc.2097152.{set_}")[fn]; c = load(f"chk.262144.{set_}")[fn]
    r, ev = units(f"unc.262144.{set_}")
    u = r if unit == "run" else ev
    f = lambda x: x / u
    return dict(u=u, Ir=f(a["Ir"]), Ir_chk=f(c["Ir"]), Bcm=f(a["Bcm"]), Bcm_chk=f(c["Bcm"]), D1mr=f(a["D1mr"]),
                L2m=f(a["DLmr"]), L3m=f(b["DLmr"]), D1mw=f(a["D1mw"]), L2mw=f(a["DLmw"]), L3mw=f(b["DLmw"]))


def price(pu, kind):
    l2h = pu["D1mr"] - pu["L2m"]; l3h = pu["L2m"] - pu["L3m"]; dr = pu["L3m"]
    if kind == "merge":
        pd = (18.9, 0.0, 39.7)
    else:
        pd = (27.9, 8.0, 87.8)
    terms_c = dict(issue=pu["Ir"] / 4 * NSC, mispredict=pu["Bcm"] * MP, L2=l2h * 1.33, L3=l3h * 4.45, DRAM=dr * pd[0])
    central = sum(terms_c.values())
    hi = (pu["Ir_chk"] / 4 * NSC + pu["Bcm_chk"] * MP + l2h * 2.87 + l3h * 8.8 + dr * pd[2] + pu["L3mw"] * 39.7)
    if kind == "merge":
        lo = 22 / 4 * NSC + 0.12 * MP
        ceil = lo
    else:
        lo = 30 / 4 * NSC + 0.40 * MP + l3h * 1.10 + dr * 8.0
        ceil = 25 / 4 * NSC + 0.30 * MP
    return terms_c, central, lo, hi, ceil


out = {}
lines = []
pm = per_unit("train", "merge3", "run"); pdf = per_unit("train", "dfs2", "event")
tm, cm, lm, hm, xm = price(pm, "merge"); td, cd, ld, hd, xd = price(pdf, "dfs")
lines.append(f"E1 TRAIN (4 blocks, {pm['u']} runs, {pdf['u']} events); per unit, unchecked build (checked in brackets)")
for name, pu, t in (("merge3 / run", pm, tm), ("dfs2 / event", pdf, td)):
    lines.append(f"  {name}: Ir {pu['Ir']:.1f} [{pu['Ir_chk']:.1f}]  Bcm {pu['Bcm']:.3f} [{pu['Bcm_chk']:.3f}]  D1mr {pu['D1mr']:.3f}  "
                 f"L2-miss(rd) {pu['L2m']:.3f}  L3-miss(rd) {pu['L3m']:.4f}  D1mw {pu['D1mw']:.3f}  L2-miss(wr) {pu['L2mw']:.3f}  L3-miss(wr) {pu['L3mw']:.4f}")
    lines.append("     central terms ns: " + ", ".join(f"{k} {v:.3f}" for k, v in t.items()))
lines.append(f"  merge ns/run central {cm:.2f} lo {lm:.2f} hi {hm:.2f};  dfs ns/event central {cd:.2f} lo {ld:.2f} hi {hd:.2f}")

# constructor ledger, x1 ms
ROOTS = load("unc.262144.train")["roots"]["Ir"] / 4 / 4 * NSC * 233 / 1e6       # ms x1 (4 blocks -> per block -> x 233)
C = {
    "front: row-order run list + per-byte run records (vs queue pushes)": (3.1, 0.0, 7.1),
    "merge3: run graph (one sequential merge)": (cm * X1_R / 1e6, lm * X1_R / 1e6, hm * X1_R / 1e6),
    "roots + chunks": (ROOTS, ROOTS, ROOTS * 2),
    # dictionary copies run in libc memcpy (outside dfs2's own counts): callgrind block 0, 37,023 Ir in 2,895 calls
    # from dfs2 = 12.8 Ir a word; x1 words = TRAIN words x 2.0371
    "dictionary copies (memcpy from the path buffer)": tuple(TR["words"] * 2.0371 * x / 4 * NSC / 1e6 for x in (12.8, 8.0, 25.6)),
    "dfs2: forward trie DFS incl. dictionary + final pieces": (cd * X1_EV / 1e6, ld * X1_EV / 1e6, hd * X1_EV / 1e6),
    # W1 fixed terms: no row->run index (cells carry run ids), pieces emitted by dfs2 (seal included above); the
    # consumer as W1 priced it wires each piece at a random start, so no order is needed; hi charges W1's sort
    "row->run index / final piece sort / piece seal (W1 fixed terms 34.2)": (0.0, 0.0, 5.44),
}
CONS = (31.50, 26.51, 39.05)
REM = (127.12, 106.22, 131.32)
cc = sum(v[0] for v in C.values()); cl = sum(v[1] for v in C.values()); ch = sum(v[2] for v in C.values())
net_c = REM[0] - CONS[0] - cc
net_lo = REM[1] - CONS[2] - ch
net_hi = REM[2] - CONS[1] - cl
ceil = REM[2] - CONS[1] - (xm * X1_R + xd * X1_EV) / 1e6
ceil_mem = ceil - (pdf["L2m"] - pdf["L3m"]) * 1.10 * X1_EV / 1e6       # charge L3 hits at the 12-lane chase price
lines.append("")
lines.append(f"constructor x1 ms (x1 runs {X1_R/1e6:.3f} M, events {X1_EV/1e6:.3f} M = {EV_R:.4f} r):")
for k, v in C.items():
    lines.append(f"  {k:70s} {v[0]:8.2f} [{v[1]:.2f}, {v[2]:.2f}]")
lines.append(f"  {'TOTAL constructor':70s} {cc:8.2f} [{cl:.2f}, {ch:.2f}]  (pass budget 85.8 = 127.12 - 31.50 - 9.80)")
lines.append(f"consumer (W1, unchanged) {CONS[0]} [{CONS[1]}, {CONS[2]}]; removed {REM[0]} [{REM[1]}, {REM[2]}]")
lines.append(f"NET central {net_c:.2f}  [lo {net_lo:.2f}, hi {net_hi:.2f}]   (lo = removed_lo - consumer_hi - constructor_hi; hi = removed_hi - consumer_lo - constructor_lo)")
lines.append(f"per-run budget all-in: {85.8e6/X1_R:.2f} ns/run = {85.8e6/X1_EV:.2f} ns/event (whole constructor)")
measured_per_run = cm + cd * EV_R
lines.append(f"measured all-in per run: merge {cm:.2f} + {EV_R:.4f} x dfs {cd:.2f} = {measured_per_run:.2f} ns/run "
             f"({measured_per_run/(85.8e6/X1_R):.2f}x the budget)")
# zero-mispredict floor: the DFS at 25 Ir/event with NO mispredicts, L2 hits hidden, L3 hits at the 12-lane chase
# price, DRAM at 8.0; merge at 22 Ir and 0.12 Bcm; plus the small terms
zf_dfs = 25 / 4 * NSC + (pdf["L2m"] - pdf["L3m"]) * 1.10 + pdf["L3m"] * 8.0
zf = (lm * X1_R + zf_dfs * X1_EV) / 1e6 + C["front: row-order run list + per-byte run records (vs queue pushes)"][0] + ROOTS + \
    C["dictionary copies (memcpy from the path buffer)"][0]
lines.append(f"zero-mispredict floor: dfs {zf_dfs:.2f} ns/event; constructor {zf:.1f} ms x1 vs budget 85.8; "
             f"net central-form {REM[0]-CONS[0]-zf:.2f}, net with removed_hi/consumer_lo {REM[2]-CONS[1]-zf:.2f}")
mem_c = (pdf["D1mr"] - pdf["L2m"]) * 1.33 + (pdf["L2m"] - pdf["L3m"]) * 4.45 + pdf["L3m"] * 27.9
lat = (pdf["D1mr"] - pdf["L2m"]) * 2.87 + (pdf["L2m"] - pdf["L3m"]) * 8.8 + pdf["L3m"] * 87.8
lines.append(f"dfs memory per event: MLP-inclusive {mem_c:.2f} ns, fully serial latency {lat:.2f} ns; "
             f"memory alone x events = {mem_c*X1_EV/1e6:.1f} [{lat*X1_EV/1e6:.1f} serial] ms x1")

# DEV regime (distinct block 700, pooled DEV counts)
pmd = per_unit("dev", "merge3", "run"); pdd = per_unit("dev", "dfs2", "event")
_, cmd_, lmd, hmd, _ = price(pmd, "merge"); _, cdd, ldd, hdd, _ = price(pdd, "dfs")
ev_r_dev = DV["events"] / DV["r"]; r_blk_dev = DV["r"] / NDV
us_dev = (cmd_ + cdd * ev_r_dev) * r_blk_dev / 1e3
us_tr = (cm + cd * EV_R) * (TR["r"] / NTR) / 1e3
lines.append("")
lines.append(f"DEV distinct (block 700): merge Ir {pmd['Ir']:.1f}/run Bcm {pmd['Bcm']:.3f}; dfs Ir {pdd['Ir']:.1f}/event Bcm {pdd['Bcm']:.3f} "
             f"D1mr {pdd['D1mr']:.3f} L2m {pdd['L2m']:.3f} L3m {pdd['L3m']:.4f}")
lines.append(f"  ns/run merge {cmd_:.2f}, ns/event dfs {cdd:.2f}; events/r {ev_r_dev:.3f}; r/blk {r_blk_dev:.0f}")
lines.append(f"  constructor per block at i9 prices: DEV {us_dev:.0f} us/blk vs TRAIN {us_tr:.0f} us/blk ({us_dev/us_tr:.2f}x)")
print("\n".join(lines))
out = dict(train_merge=pm, train_dfs=pdf, dev_merge=pmd, dev_dfs=pdd, merge_ns=(cm, lm, hm), dfs_ns=(cd, ld, hd, xd),
           constructor={k: v for k, v in C.items()}, total=(cc, cl, ch), net=(net_c, net_lo, net_hi), ceiling=(ceil, ceil_mem),
           x1_runs=X1_R, x1_events=X1_EV, dev_us_blk=us_dev, train_us_blk=us_tr)
json.dump(out, open("out/pricing.json", "w"), indent=1)
open("out/pricing.txt", "w").write("\n".join(lines) + "\n")
