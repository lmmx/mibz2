"""spi--check ledger: checked conversion of the reproduced E1 counts, composition with the checked consumer, and the
SPI(',') verdict arithmetic (MODEL s0-s4 + Corrections). TRAIN only unless --held is given (after the freeze).

Inputs (all produced by this checker):
  out/e1/{unc,chk}.{262144,2097152}.trainA.json   per-function Cachegrind totals, pristine fk0 build (= inventor's code)
  out/e1/split.{262144,2097152}.dfs2-lines.json    line split of dfs2 (fk build; identical totals), line 41 = the
                                                   chain fast path's record load (macro atc!), the dependent chase
  out/e1/unc.*.trainB.json, unc.*.dev.json         block-choice and DEV checks
  out/e1/cell-kiii-steady.json                     reproduced spi-cell-kernel K-iii (steady state, 4 TRAIN blocks)
  out/exact/fk0-x1-train-chk.jsonl                 E0 counts on all 117 TRAIN blocks (kernel counters, exact 117/117)
Conversion (per unit), ns:
  issue      = (Ir - stats) / 4 x 0.2048            4-wide peak at the MODEL cycle (s0/s2: 2.98 cycles = 0.61 ns)
  mispredict = Bcm x 3.65
  chain-load misses (dependent chase, MLP 1):  L2 hit 2.87 (14 cycles), L3 hit 14.0 (= MODEL 4.45 x 3.15 lanes, the
               Correction), DRAM 87.8 (MODEL dependent DRAM hop)
  other read misses (independent within a node; MODEL MLP-inclusive): L2 hit 1.33, L3 hit 4.45, DRAM 27.9 (87.8/3.15)
  stream read misses (merge3: prefetchable): L2 hit 1.33 x 0 [0, 1], L3 hit 0.61 (3 cycles, MODEL s4 line value)
               [0, 4.45], DRAM 18.9 (64 B at 3.39 GB/s a worker) [0, 39.7]
  LL write misses: 0.61 CPU (MODEL s4: ~3 cycles a line) [0, 4.45]; their traffic is s4's, reported separately
lo/hi per term are stated in PRICES below. lo is a corner projection, not a measurement.
usage: python3 tools/price_check.py [--held]
"""
import json
import sys

C = "/home/user/mibz2/research/uc-intermediate/waves/W2/spi--check"
NS = 0.2048
MP = 3.65
X1_M = 26_567_581            # MODEL: Open retained visits x1 (233 blocks)
TR_M = 13_042_101            # census: TRAIN m (117 blocks)
SCALE = X1_M / TR_M          # 2.0371


def J(p):
    return json.load(open(f"{C}/{p}"))


def units(tag):
    r = ev = 0
    for l in open(f"{C}/out/e1/{tag}.stdout"):
        d = json.loads(l)
        r += d["r"]
        ev += d["events"]
    return r, ev


# ---------------------------------------------------------------- E0 counts (TRAIN, 117 blocks, this checker's run)
rows = [json.loads(l) for l in open(f"{C}/out/exact/fk0-x1-train-chk.jsonl")]
assert len(rows) == 117 and all(d["exact"] for d in rows) and all(d["id"] < 117 for d in rows)
TR = {k: sum(d[k] for d in rows) for k in ("r", "events", "V", "pieces", "words", "dict", "chain_steps", "frames")}
X1_R = TR["r"] * SCALE
X1_EV = TR["events"] * SCALE
X1_PIECES = TR["pieces"] * SCALE
X1_WORDS = TR["words"] * SCALE
EV_R = TR["events"] / TR["r"]

# ---------------------------------------------------------------- per-unit E1
# primary sample: 24 TRAIN blocks (ord 0,5,...,115; mean r 66.5K vs TRAIN 65.2K), line-split build fk/ (same measured
# functions as fk0: identical Ir on the inventor's 4 blocks), unchecked at both LL sizes, checked at LL = L2 for hi.
# The inventor's 4 blocks (0 37 73 90, mean r 76.7K) are reproduced from the pristine fk0 build and printed below.
PRIMARY = ("split24.262144", "split24.2097152", "split24chk.262144")
r_a, ev_a = units(PRIMARY[0])
U2 = J(f"out/e1/{PRIMARY[0]}.json")
U3 = J(f"out/e1/{PRIMARY[1]}.json")
K2 = J(f"out/e1/{PRIMARY[2]}.json")
L2l = J(f"out/e1/{PRIMARY[0]}.dfs2-lines.json")
L3l = J(f"out/e1/{PRIMARY[1]}.dfs2-lines.json")


def lsum(L, pred, k):
    return sum(x[k] for x in L if pred(x))


is_chain = lambda x: x["file"] == "main.rs" and x["line"] == 41          # atc! expansion line
chain = dict(D1=lsum(L2l, is_chain, "D1mr") / ev_a, L2=lsum(L2l, is_chain, "DLmr") / ev_a, L3=lsum(L3l, is_chain, "DLmr") / ev_a,
             loads=lsum(L2l, is_chain, "Ir") / ev_a)
dfs = {k: U2["dfs2"][k] / ev_a for k in U2["dfs2"]}
dfs3 = {k: U3["dfs2"][k] / ev_a for k in U3["dfs2"]}
dfsk = {k: K2["dfs2"][k] / units(PRIMARY[2])[1] for k in K2["dfs2"]}
mg = {k: U2["merge3"][k] / r_a for k in U2["merge3"]}
mg3 = {k: U3["merge3"][k] / r_a for k in U3["merge3"]}
mgk = {k: K2["merge3"][k] / units(PRIMARY[2])[0] for k in K2["merge3"]}
STATS_IR = 3 * TR["chain_steps"] / TR["events"] + 2 * (1 - TR["chain_steps"] / TR["events"]) + TR["frames"] / TR["events"]

other = dict(D1=dfs["D1mr"] - chain["D1"], L2=dfs["DLmr"] - chain["L2"], L3=dfs3["DLmr"] - chain["L3"])


def dfs_price(ir, bcm, which):
    """which in lo/central/hi"""
    ch_l2h, ch_l3h, ch_dr = chain["D1"] - chain["L2"], chain["L2"] - chain["L3"], chain["L3"]
    ot_l2h, ot_l3h, ot_dr = other["D1"] - other["L2"], other["L2"] - other["L3"], other["L3"]
    if which == "central":
        p_ch = (2.87, 14.0, 87.8); p_ot = (1.33, 4.45, 27.9); wr = 0.61; fuse = 1.0; bm = 1.0
    elif which == "lo":          # every corner favourable at once: macro-fusion, better predictor, MLP everywhere
        p_ch = (1.33, 4.45, 27.9); p_ot = (0.0, 1.10, 8.0); wr = 0.0; fuse = 0.85; bm = 0.6
    else:                        # hi: dependent latency for every load
        p_ch = (2.87, 14.0, 87.8); p_ot = (2.87, 14.0, 87.8); wr = 4.45; fuse = 1.0; bm = 1.0
    t = dict(issue=ir * fuse / 4 * NS, mispredict=bcm * bm * MP,
             chain_mem=ch_l2h * p_ch[0] + ch_l3h * p_ch[1] + ch_dr * p_ch[2],
             other_mem=ot_l2h * p_ot[0] + ot_l3h * p_ot[1] + ot_dr * p_ot[2],
             writes=dfs3["DLmw"] * wr)
    return t, sum(t.values())


def merge_price(ir, bcm, which):
    l2h, l3h, dr = mg["D1mr"] - mg["DLmr"], mg["DLmr"] - mg3["DLmr"], mg3["DLmr"]
    if which == "central":
        p = (0.0, 0.61, 18.9); wr = 0.61; fuse = 1.0; bm = 1.0
    elif which == "lo":
        p = (0.0, 0.0, 0.0); wr = 0.0; fuse = 0.85; bm = 0.6
    else:
        p = (1.33, 4.45, 39.7); wr = 4.45; fuse = 1.0; bm = 1.0
    t = dict(issue=ir * fuse / 4 * NS, mispredict=bcm * bm * MP, stream_mem=l2h * p[0] + l3h * p[1] + dr * p[2],
             writes=mg3["DLmw"] * wr)
    return t, sum(t.values())


lines = []
P = lines.append
P(f"E0 TRAIN (117 blocks, this checker's run, exact 117/117): r {TR['r']:,} events {TR['events']:,} = {EV_R:.4f} r; "
  f"chain steps {TR['chain_steps']/TR['r']:.4f} r; V/blk {TR['V']/117:.1f}; raw pieces/blk {TR['pieces']/117:.1f}; "
  f"words/blk {TR['words']/117:.1f}; Lambda KiB/blk {TR['dict']/117/1024:.2f}")
P(f"x1 scale {SCALE:.4f}: runs {X1_R/1e6:.3f} M, events {X1_EV/1e6:.3f} M, raw pieces {X1_PIECES/1e6:.3f} M, words {X1_WORDS/1e6:.3f} M")
P("")
P(f"E1 primary sample (24 TRAIN blocks, {r_a} runs, {ev_a} events, {ev_a/r_a:.4f} events/run):")
P(f"  merge3/run: Ir {mg['Ir']:.2f} [chk {mgk['Ir']:.2f}] Bcm {mg['Bcm']:.4f} D1mr {mg['D1mr']:.4f} L2mr {mg['DLmr']:.4f} "
  f"L3mr {mg3['DLmr']:.4f} D1mw {mg['D1mw']:.4f} L3mw {mg3['DLmw']:.4f}")
P(f"  dfs2/event: Ir {dfs['Ir']:.2f} [chk {dfsk['Ir']:.2f}] Bcm {dfs['Bcm']:.4f} D1mr {dfs['D1mr']:.4f} L2mr {dfs['DLmr']:.4f} "
  f"L3mr {dfs3['DLmr']:.4f} D1mw {dfs['D1mw']:.4f} L3mw {dfs3['DLmw']:.4f}")
P(f"  dfs2 split: chain-path record loads {chain['loads']:.3f}/event with D1mr {chain['D1']:.4f} L2mr {chain['L2']:.4f} "
  f"L3mr {chain['L3']:.4f}; other loads D1mr {other['D1']:.4f} L2mr {other['L2']:.4f} L3mr {other['L3']:.4f}")
P(f"  statistics counters inside dfs2 (covered/events/chain/frames): {STATS_IR:.2f} Ir/event, removed from the issue term")

res = {}
for name, fn, base, chk in (("merge3/run", merge_price, mg, mgk), ("dfs2/event", dfs_price, dfs, dfsk)):
    ir_c = base["Ir"] - (STATS_IR if name.startswith("dfs") else 0)
    tc, c = fn(ir_c, base["Bcm"], "central")
    tl, lo = fn(ir_c, base["Bcm"], "lo")
    th, hi = fn(chk["Ir"], chk["Bcm"], "hi")
    res[name] = (c, lo, hi, tc)
    P(f"  {name} ns: central {c:.2f} [{lo:.2f}, {hi:.2f}]  central terms " + ", ".join(f"{k} {v:.3f}" for k, v in tc.items()))
# inventor's 4 blocks from the pristine fk0 build, inventor's conversion (reproduction record)
ra4, eva4 = units("unc.262144.trainA")
A4 = J("out/e1/unc.262144.trainA.json"); B4 = J("out/e1/unc.2097152.trainA.json")
d4 = {k: A4["dfs2"][k] / eva4 for k in A4["dfs2"]}; d43 = B4["dfs2"]["DLmr"] / eva4
m4 = {k: A4["merge3"][k] / ra4 for k in A4["merge3"]}; m43 = B4["merge3"]["DLmr"] / ra4
inv_dfs = d4["Ir"] / 4 * 0.205 + d4["Bcm"] * MP + (d4["D1mr"] - d4["DLmr"]) * 1.33 + (d4["DLmr"] - d43) * 4.45 + d43 * 27.9
inv_mg = m4["Ir"] / 4 * 0.205 + m4["Bcm"] * MP + (m4["D1mr"] - m4["DLmr"]) * 1.33 + (m4["DLmr"] - m43) * 4.45 + m43 * 18.9
P(f"  inventor blocks 0 37 73 90 (pristine fk0): dfs2 Ir {d4['Ir']:.2f} Bcm {d4['Bcm']:.4f} D1mr {d4['D1mr']:.4f} L2mr {d4['DLmr']:.4f} "
  f"L3mr {d43:.4f}; merge3 Ir {m4['Ir']:.2f}; inventor conversion reproduced: dfs2 {inv_dfs:.2f} ns/event (inventor 9.52), "
  f"merge3 {inv_mg:.2f} ns/run (inventor 5.06)")
P(f"  the checker's central differs from the inventor's by: the 24-block sample (L3 misses {dfs3['DLmr']:.4f} vs {d43:.4f}), the "
  f"chain-path loads at MLP 1, merge streams at prefetched prices, and the {STATS_IR:.1f} Ir statistics removal")

# reproduced cell kernel K-iii
ck = J("out/e1/cell-kiii-steady.json")
cells, cruns = 411279, 226063
cs, cs3 = ck["262144"]["cells"], ck["2097152"]["cells"]
ps, ps3 = ck["262144"]["pre"], ck["2097152"]["pre"]
kiii_inv = (cs["Ir"] / 4 * 0.2049 + (cs["D1mr"] + cs["D1mw"]) * 1.33 + (cs["DLmr"] + cs["DLmw"]) * 4.45 + (cs3["DLmr"] + cs3["DLmw"]) * 46.55 + cs["Bcm"] * MP) / cells
kiii_iss = cs["Ir"] / 4 * NS / cells
pre_iss = ps["Ir"] / 4 * NS / cruns
P(f"  K-iii reproduced: cells Ir {cs['Ir']/cells:.2f} D1m {(cs['D1mr']+cs['D1mw'])/cells:.3f} L2m {(cs['DLmr']+cs['DLmw'])/cells:.3f} "
  f"L3m {(cs3['DLmr']+cs3['DLmw'])/cells:.4f} Bcm {cs['Bcm']/cells:.3f} -> inventor conversion {kiii_inv:.2f} ns/cell (inventor 13.37); "
  f"issue alone {kiii_iss:.2f} ns/cell; prepass Ir {ps['Ir']/cruns:.1f}/run, issue alone {pre_iss:.2f} ns/run")

# ---------------------------------------------------------------- constructor ledger (x1 ms), B1 composed
mc, ml, mh, _ = res["merge3/run"]
dc, dl, dh, _ = res["dfs2/event"]
CON = {
    "front: row-order run list + per-byte run records replacing the OutQ16 push (inventor estimate, accepted)": (3.10, 0.0, 7.10),
    "merge3 run graph": (X1_R * mc / 1e6, X1_R * ml / 1e6, X1_R * mh / 1e6),
    "roots + chunk copy (E1 Ir/4)": (0.42, 0.42, 0.84),
    "dfs2 forward trie walk": (X1_EV * dc / 1e6, X1_EV * dl / 1e6, X1_EV * dh / 1e6),
    "dictionary copies 12.8 Ir/word + arena write lines (0.571 M x1 at 0.61 [0, 4.45])": (0.57 + 0.35, 0.35, 1.13 + 2.54),
    "word meta (u64 off|len) + raw lengths for the consumer, 1 [0.5, 2] ns/word": (X1_WORDS * 1.0 / 1e6, X1_WORDS * 0.5 / 1e6, X1_WORDS * 2.0 / 1e6),
    "composition: order-free wiring (pieces in walk order; random-start iota, range + sum guards)": (X1_PIECES * 0.665 / 1e6, 0.0, X1_PIECES * 1.33 / 1e6),
}
cc = sum(v[0] for v in CON.values()); cl = sum(v[1] for v in CON.values()); chh = sum(v[2] for v in CON.values())
REM = (110.42, 106.22, 131.32)      # spi-consumer s6 (rule-4 central; cost-map 127.12 as hi basis 131.32)
CONS = (23.57, 18.29, 35.55)        # checked consumer (spi-consumer s8.1)
BAR = 9.80
P("")
P("constructor ledger, B1 (merge3 + dfs2) composed with the checked consumer, x1 ms central [lo, hi]:")
for k, v in CON.items():
    P(f"  {k:100s} {v[0]:8.2f} [{v[1]:.2f}, {v[2]:.2f}]")
P(f"  {'TOTAL constructor + composition':100s} {cc:8.2f} [{cl:.2f}, {chh:.2f}]")
net1 = REM[0] - CONS[0] - cc
net13 = REM[0] - 1.3 * (CONS[0] + cc)
net_lo = REM[1] - 1.3 * (CONS[2] + chh)
net_hi = REM[2] - CONS[1] - cl
net_comp = 0.88 * REM[0] - CONS[0] - cc
P(f"removed {REM[0]} [{REM[1]}, {REM[2]}]; checked consumer {CONS[0]} [{CONS[1]}, {CONS[2]}]; bar {BAR}")
P(f"NET B1 at 1.0x: {net1:.2f};  checked central (1.3x on added work): {net13:.2f} [lo {net_lo:.2f}, hi {net_hi:.2f}];  "
  f"0.88 on removed (if stacked): {net_comp:.2f}")
budget = REM[0] - CONS[0] - BAR
other_terms = cc - CON["merge3 run graph"][0] - CON["dfs2 forward trie walk"][0]
P(f"constructor all-in budget at the checked consumer: {budget:.2f} ms x1 (1.3x form: {(REM[0]-BAR)/1.3-CONS[0]:.2f}); "
  f"after the non-walk terms ({other_terms:.2f}) and the measured merge ({CON['merge3 run graph'][0]:.2f}): walk budget "
  f"{budget-other_terms-CON['merge3 run graph'][0]:.2f} ms = {(budget-other_terms-CON['merge3 run graph'][0])*1e6/X1_EV:.2f} ns/event; "
  f"with the merge at a 22-Ir floor ({X1_R*22/4*NS/1e6:.2f}): {(budget-other_terms-X1_R*22/4*NS/1e6)*1e6/X1_EV:.2f} ns/event")
# conversion-independent bounds
iss_only = (X1_R * mg["Ir"] + X1_EV * (dfs["Ir"] - STATS_IR)) / 4 * NS / 1e6
mem_mlp = X1_EV * ((dfs["D1mr"] - dfs["DLmr"]) * 1.33 + (dfs["DLmr"] - dfs3["DLmr"]) * 4.45 + dfs3["DLmr"] * 27.9) / 1e6
chain_lat_lo = X1_EV * ((chain["L2"] - chain["L3"]) * 8.8 + chain["L3"] * 87.8) / 1e6
P(f"bounds: issue alone (measured Ir, 4-wide, no stalls) = {iss_only:.1f} ms; walk memory alone at MLP-inclusive prices "
  f"for every miss = {mem_mlp:.1f} ms; chain-path L3/DRAM misses alone at idle dependent latency (8.8 / 87.8 ns) = "
  f"{chain_lat_lo:.1f} ms; budget {budget:.2f}")
# idealised floors (not measured): inventor zero-mispredict floor, re-priced with the chain path at MLP 1
zf_inv = X1_R * (22 / 4 * 0.205 + 0.12 * MP) / 1e6 + X1_EV * (25 / 4 * 0.205 + (dfs["DLmr"] - dfs3["DLmr"]) * 1.10 + dfs3["DLmr"] * 8.0) / 1e6 + 3.10 + 0.42 + 0.57
zf_chk = X1_R * (22 / 4 * NS) / 1e6 + X1_EV * (25 / 4 * NS + (other["L2"] - other["L3"]) * 1.10 + other["L3"] * 8.0
                                                 + (chain["L2"] - chain["L3"]) * 8.8 + chain["L3"] * 87.8) / 1e6 + other_terms
P(f"idealised floors: inventor zero-mispredict floor {zf_inv:.1f} ms (inventor 85.7); same floor with the chain path at idle "
  f"dependent latency and 0 merge mispredicts: {zf_chk:.1f} ms; budget {budget:.2f}")

# DEV regime (distinct 0 700 1500, own line split): constructor ns per Open visit vs the consumer net per Open visit
# (spi-consumer s9: 1.794 ns rule-4 basis, 2.327 cost-map basis)
rd_, evd = units("splitdev.262144")
DA = J("out/e1/splitdev.262144.json"); DB = J("out/e1/splitdev.2097152.json")
LdA = J("out/e1/splitdev.262144.dfs2-lines.json"); LdB = J("out/e1/splitdev.2097152.dfs2-lines.json")
dd = {k: DA["dfs2"][k] / evd for k in DA["dfs2"]}; dd3 = {k: DB["dfs2"][k] / evd for k in DB["dfs2"]}
md = {k: DA["merge3"][k] / rd_ for k in DA["merge3"]}; md3 = {k: DB["merge3"][k] / rd_ for k in DB["merge3"]}
chd = dict(D1=lsum(LdA, is_chain, "D1mr") / evd, L2=lsum(LdA, is_chain, "DLmr") / evd, L3=lsum(LdB, is_chain, "DLmr") / evd)
otd = dict(D1=dd["D1mr"] - chd["D1"], L2=dd["DLmr"] - chd["L2"], L3=dd3["DLmr"] - chd["L3"])
dev_ev = ((dd["Ir"] - STATS_IR) / 4 * NS + dd["Bcm"] * MP + (chd["D1"] - chd["L2"]) * 2.87 + (chd["L2"] - chd["L3"]) * 14.0 + chd["L3"] * 87.8
          + (otd["D1"] - otd["L2"]) * 1.33 + (otd["L2"] - otd["L3"]) * 4.45 + otd["L3"] * 27.9 + dd3["DLmw"] * 0.61)
dev_mg = (md["Ir"] / 4 * NS + md["Bcm"] * MP + (md["DLmr"] - md3["DLmr"]) * 0.61 + md3["DLmr"] * 18.9 + md3["DLmw"] * 0.61)
m_dev = {0: None, 700: 194506, 1500: None}
import csv
cen = {int(r["id"]): r for r in csv.DictReader(open("/home/user/mibz2/research/uc-intermediate/census/out/base-distinct-all.tsv"), delimiter="\t")}
mdev = sum(int(cen[i]["m"]) for i in (0, 700, 1500))
dev_ns_visit = (rd_ * dev_mg + evd * dev_ev) / mdev
P(f"DEV distinct 0 700 1500: events/r {evd/rd_:.3f}; dfs2 Ir {dd['Ir']:.1f} Bcm {dd['Bcm']:.3f} D1mr {dd['D1mr']:.3f} L2mr {dd['DLmr']:.3f} "
  f"L3mr {dd3['DLmr']:.4f} (chain L2 {chd['L2']:.4f} L3 {chd['L3']:.4f}) -> {dev_ev:.2f} ns/event; merge3 {dev_mg:.2f} ns/run; "
  f"constructor {dev_ns_visit:.2f} ns per Open visit vs the consumer net 1.794 (2.327 cost map) ns per Open visit")
dev_blk_us = dev_ns_visit

out = dict(x1_runs=X1_R, x1_events=X1_EV, ev_r=EV_R, chain=chain, other=other, merge=res["merge3/run"][:3], dfs=res["dfs2/event"][:3],
           constructor=CON, total=(cc, cl, chh), net_1x=net1, net_checked=(net13, net_lo, net_hi), net_comp088=net_comp,
           budget=budget, stats_ir=STATS_IR, issue_only=iss_only, mem_mlp=mem_mlp, chain_lat_lo=chain_lat_lo, floor_inv=zf_inv,
           floor_chk=zf_chk, dev_ns_per_open_visit=dev_ns_visit, dev_dfs_ns=dev_ev, dev_merge_ns=dev_mg, kiii_ns=kiii_inv, kiii_issue=kiii_iss)
json.dump(out, open(f"{C}/out/price-train.json", "w"), indent=1)
open(f"{C}/out/price-train.txt", "w").write("\n".join(lines) + "\n")
print("\n".join(lines))
