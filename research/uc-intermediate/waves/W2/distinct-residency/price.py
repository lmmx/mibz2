"""Price the LRU replay's miss deltas (distinct vs x1) at MODEL primitives and attribute the distinct residual.

Inputs: out/replay-{x1,x1dense,distinct}-{imm,lag}.tsv and out/events-*.jsonl (run.py), out/residual-fix.txt numbers
(restated below), W1 replay jsonl (m of every TRAIN and DEV block for the full-split extrapolation).

The W1 count model prices every stage per event at x1-calibrated unit prices (chase 1.10 ns per retained row,
wiring 0.45 per row + 9.0 per band, front per run, spelling per code, Huffman per symbol, ...). Those prices embed
x1's own per-event miss rates. The part of the distinct penalty a residency mechanism can explain is therefore
  excess = sum over streams and levels of (misses_d / events_d - misses_x1 / events_x1) * events_d * price,
the per-event miss rate change times the distinct event count times the MLP-inclusive price of that miss, with the
event basis the count model uses for that stage.

Prices (ns, i9-10900K at ten workers; model/MODEL.md s2, model/inputs/pic-vocab_prices.md atlas rows):
  chase (12 lanes, dependent 4 B loads, no branch): an L2 hit is hidden under 12 lanes (rand_hop_l2_128k 10T 3.91 ns
    / 12 = 0.33 ns, not above the 5-instruction issue 1.25 cycles = 0.255 ns a turn). An L3 hit costs
    DL3 = 21.27 / 10 - 0.255 = 1.87 [lo 0.82, hi 3.12] more than a hit turn: rand_hop_l3_1m 10T 21.27 ns over the
    10 L1D fill buffers. lo = MODEL's L3 4.45 and L2 1.33 (8-lane Open hop, ~3.15 effective lanes) re-spread over
    12 lanes: (4.45 - 1.33) * 3.15 / 12. hi = MODEL's 8-lane primitives taken literally, 4.45 - 1.33 (no re-spread;
    over-prices the x1 chase about 2x, an upper bound). DRAM turn rand_hop_dram_64m 87.83 / 10 - 0.255 = 8.53.
    Calibration check printed below: the x1 sample's chase at these prices against MODEL s1's 1.10 ns a visit.
  stores (link wiring, queue pushes, page and seal stores): per L2-missing line, L3 hit 2.13 (21.27/10), DRAM 8.78
    (87.83/10) [lo: 0.61 both, MODEL s4 "CPU value of a removed line ~3 cycles"; hi: as central]. Calibration check
    below against MODEL s1's 7.63 ms x1 wiring backend stall on the cold links tail.
  prefetchable sequential reads (queue reads, page reads, SymBuf, bitmaps, input, tape appends): L3 hit 0 [0, 0.61],
    DRAM 0.61 [0.31, 2.13].
  emit dictionary reads (slots, widths, long): L2 hit 0 [0, 1.33], L3 hit 2.13 [0.61, 4.45], DRAM 8.78 [2.13, 8.78].
  elimination arena and tape-word reads (dependent): L2 hit 1.02 [1.02, 3.91], L3 hit 4.45 [2.13, 21.27],
    DRAM 8.78 [8.78, 87.83] (the arena stream is an approximation: uniform node touches).
Units: ns per output byte (ns/B) of the distinct DEV split; x1-equivalent ms = ns/B x 209,697,662 B / 1e6.
Usage: python3 price.py [GEOM] [ORDER]   (default L3_2M imm)
"""
import csv, json, sys
from collections import defaultdict
import numpy as np

GEOM = sys.argv[1] if len(sys.argv) > 1 else "L3_2M"
ORDER = sys.argv[2] if len(sys.argv) > 2 else "imm"
X1_N = 209_697_662
ISSUE = 0.255
CLS = {"chase": "chase", "wire_e": "store", "q_push": "store", "page_w": "store", "seal_w": "store",
       "seal_slot": "store", "seal_long": "store", "strip": "store", "build": "store", "anchor": "store",
       "q_read": "seq", "page_r": "seq", "sym": "seq", "bmp": "seq", "in": "seq", "wire_band": "seq", "crc": "seq",
       "out": "out", "slots": "dict", "widths": "dict", "long_r": "dict", "arena": "dep", "tape": "dep"}
# (L2 hit, L3 hit, DRAM) price per miss, for (central, lo, hi)
PRICE = {"chase": [(0, 1.87, 8.53), (0, 0.82, 8.53), (0, 3.12, 8.53)],
         "store": [(0, 2.13, 8.78), (0, 0.61, 0.61), (0, 2.13, 8.78)],
         "seq": [(0, 0, 0.61), (0, 0, 0.31), (0, 0.61, 2.13)],
         "dict": [(0, 2.13, 8.78), (0, 0.61, 2.13), (1.33, 4.45, 8.78)],
         "dep": [(1.02, 4.45, 8.78), (1.02, 2.13, 8.78), (3.91, 21.27, 87.83)],
         "out": [(0, 0, 0), (0, 0, 0), (0, 0, 0)]}   # output: identical per byte in both regimes (byte-proportional)
# event basis of the count model for each stream
BASIS = {"chase": "m", "wire_e": "m", "q_read": "m", "wire_band": "bands_open", "q_push": "r", "strip": "r",
         "page_w": "m", "page_r": "m", "widths": "m", "slots": "m", "long_r": "long_visits", "out": "n", "crc": "n",
         "arena": "steps", "tape": "steps", "seal_w": "bands_open", "seal_slot": "bands_open",
         "seal_long": "bands_open", "build": "ns", "anchor": "n", "sym": "S", "bmp": "S", "in": "S"}


def load(tag, order=ORDER, geom=GEOM):
    ev = {e["slot"]: e for e in map(json.loads, open(f"out/events-{tag}.jsonl"))}
    per = defaultdict(lambda: np.zeros(3))      # (slot, stream) -> (L2 hit, L3 hit, DRAM) counts
    for r in csv.DictReader(open(f"out/replay-{tag}-{order}.tsv"), delimiter="\t"):
        if r["geom"] != geom:
            continue
        l1, l2, l3 = int(r["l1m"]), int(r["l2m"]), int(r["l3m"])
        per[(int(r["slot"]), r["stream"])] += (l1 - l2, l2 - l3, l3)
    return ev, per


def cost(per, ev, slots, stream, end):
    """priced residency cost (ns) of a stream over the given blocks; also its event count"""
    p = np.array(PRICE[CLS[stream]][end])
    c = sum(float(per[(s, stream)] @ p) for s in slots)
    e = sum(ev[s][BASIS[stream]] for s in slots)
    if stream == "chase":                       # the turn's issue cost: wasted turns are not in the per-row price
        c += ISSUE * sum(ev[s]["turns"] for s in slots)
    return c, e


if __name__ == "__main__":
    import os
    data = {t: load(t) for t in ("x1", "x1dense", "distinct") if os.path.exists(f"out/replay-{t}-{ORDER}.tsv")}
    if "x1dense" not in data:
        data["x1dense"] = load("x1dense", "imm")     # no lag replay of the dense control; its imm column is shown
    streams = sorted({s for _, per in data.values() for (_, s) in per})
    print(f"geometry {GEOM}, order {ORDER}")
    # calibration checks on the x1 spread sample
    ev, per = data["x1"]
    sl = sorted(ev)
    c, e = cost(per, ev, sl, "chase", 0)
    print(f"calibration: x1 sample chase at central prices {c / e:.3f} ns a retained row (MODEL s1: 1.10 derived;"
          f" lo {cost(per, ev, sl, 'chase', 1)[0] / e:.3f}, hi {cost(per, ev, sl, 'chase', 2)[0] / e:.3f})")
    w, _ = cost(per, ev, sl, "wire_e", 0)
    nx = sum(ev[s]["n"] for s in sl)
    print(f"calibration: x1 sample wiring store misses {w / nx * X1_N / 1e6:.2f} ms x1 at central (MODEL s1: 7.63 ms"
          f" backend stall on the cold links tail of 20.42)")
    print(f"\n{'stream':10s} {'class':6s} {'basis':11s} " + "  ".join(f"{t + ' ns/event':>17s}" for t in data)
          + f"  {'excess dist ns/B c [lo, hi]':>30s}  {'dense ns/B c':>12s}")
    tot = np.zeros(3); totd = 0.0
    rows = []
    for s in streams:
        vals = {}
        for t, (ev, per) in data.items():
            sl = sorted(ev)
            vals[t] = [cost(per, ev, sl, s, k) for k in range(3)]
        ex = []
        evd, _ = data["distinct"]; nd = sum(evd[q]["n"] for q in evd)
        for k in range(3):
            (cx, exx), (cd, exd) = vals["x1"][k], vals["distinct"][k]
            rate_x = cx / exx if exx else 0.0
            ex.append((cd - rate_x * exd) / nd)
        evn, _ = data["x1dense"]; nn = sum(evn[q]["n"] for q in evn)
        (cx, exx), (cn, exn) = vals["x1"][0], vals["x1dense"][0]
        exn_ = (cn - (cx / exx if exx else 0) * exn) / nn
        tot += ex; totd += exn_
        print(f"{s:10s} {CLS[s]:6s} {BASIS[s]:11s} " + "  ".join(
            f"{(vals[t][0][0] / vals[t][0][1] if vals[t][0][1] else 0):17.4f}" for t in data)
            + f"  {ex[0]:+9.4f} [{min(ex[1], ex[2]):+.4f}, {max(ex[1], ex[2]):+.4f}]  {exn_:+12.4f}")
    lo, hi = min(tot[1], tot[2]), max(tot[1], tot[2])
    print(f"\nTOTAL residency excess, distinct DEV sample vs x1 sample: {tot[0]:+.4f} ns/B [{lo:+.4f}, {hi:+.4f}]"
          f" = {tot[0] * X1_N / 1e6:+.2f} x1-eq ms; x1-dense sample vs x1: {totd:+.4f} ns/B")
    # residual references (out/residual-fix.txt)
    refs = {"W1 residual (user ratio x user+sys model)": (0.48, 0.54),
            "corrected like-for-like residual (user+sys)": (0.278, 0.345),
            "corrected, minus kernel excess and the RlePlan composition term": (0.278 - 0.049 - 0.111, 0.345 - 0.016 - 0.038)}
    for k, (a, b) in refs.items():
        print(f"  share of {k} [{a:.3f}, {b:.3f}] ns/B: central {tot[0] / b:.0%}-{tot[0] / a:.0%};"
              f" range {lo / b:.0%}-{hi / a:.0%}")
