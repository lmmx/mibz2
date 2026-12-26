"""Build-free pricing of bodies B1 (phase-partitioned chase) and B2 (band splice) with the frozen
model (model/MODEL.md s1-s4) and the TRAIN census outputs in out/. Prints central, optimistic (hi)
and pessimistic (lo) nets in x1 ms. Every unit price is named below with its source.

Usage: python3 price.py
"""
import numpy as np

OUT = "/home/user/mibz2/research/uc-intermediate/waves/W1/alternate-factorizations/out"
X1_M = 26_567_581           # Open retained rows (visits) on x1 (MODEL s1, map s10)
X1_BANDS = 827_858          # shipped bands on x1 (map s10)
CHASE = 29.2                # chase stage, x1 ms (MODEL s1)

# ---- unit prices (ns, i9 ten workers) ----------------------------------------------------------
HOP_L1 = dict(c=0.67, hi=0.40, lo=0.67)      # 8-lane L1-hit hop, measured 10T primitive (dead-ends row 241);
                                             # hi = instruction-bound 12-lane floor (5 instr + 1.32 turns)
HOP_L2PART = dict(c=0.95, hi=0.67, lo=1.10)  # hop into a <= 256 KiB part: unmeasured; bounded by L1 and shipped
CMP = dict(c=0.10, hi=0.05, lo=0.20)         # per-hop part-bound compare in the chase inner loop
PARK = dict(c=2.0, hi=1.0, lo=5.7)           # per crossing: exit + state write/read + partial page burst;
                                             # lo adds a full mispredict (3.65) to the 2.0
VISIT = dict(c=2.17, hi=2.6, lo=1.71)        # removed visit, chase + spelling share (MODEL s2); lo = chase 1.10 + spell 0.61
WIRE_ROW = dict(c=0.49, hi=0.49, lo=0.0)     # B2 only: wiring store skipped for a dead row. Wiring 20.42 ms x1 less
                                             # 827,858 bands x 8.65-9.22 ns = 12.8-13.3 ms over 26.57 M rows; lo = 0
                                             # (post-wiring variant, or no per-row share)
EP = dict(c=1.0, hi=0.5, lo=2.0)             # B2: per band, two queue endpoint reads in seal order
DIR = dict(c=3.0, hi=1.5, lo=5.0)            # B2: per band, source directory (bitmap + rank + index scatter)
EV = dict(c=6.0, hi=3.0, lo=12.0)            # B2: per chain step: 2 L1 rank lookups, target band record,
                                             # 2 random queue reads (L2/L3 1.33-4.45), tests, RLE1 junction test
MAT_BASE = dict(c=4.0, hi=2.0, lo=8.0)       # B2: per contracted band, new dictionary word
MAT_BYTE = dict(c=0.10, hi=0.05, lo=0.20)    #     plus per materialised byte
SPLIT_BAND = dict(c=3.75, hi=3.5, lo=4.0)    # B2: wiring marginal per extra band (MODEL s2: 3.5-4.0); a split
                                             #     turns B, B' into B'_pre, B, B'_post: at most +1 band
LIST = dict(c=2.0, hi=1.0, lo=4.0)           # B2: per band, per-byte band list rebuild after surgery
LONG_PEN = 9.6 - 0.61                        # LONG visit spell minus short-code spell (MODEL s2)


def tsv(name):
    return np.genfromtxt(f"{OUT}/{name}", names=True, delimiter="\t")


def b1():
    d = tsv("phase_cross_train.tsv")
    m = d["m"].sum()
    rows = []
    for cap, hop in ((8192, HOP_L1), (65536, HOP_L2PART)):
        c = d[f"dp{cap}"].sum() / m
        res = {}
        for k in ("c", "hi", "lo"):
            cc = c - (0.022 if (k == "hi" and cap == 8192) else 0.0)   # grid correction (<= 128 edges per cut), favourable side
            new = X1_M * (hop[k] + CMP[k] + cc * PARK[k]) * 1e-6
            res[k] = CHASE - 0.05 - new          # 0.05 ms x1: slice directory and park slots
        free = CHASE - X1_M * hop["c"] * 1e-6
        free_hi = CHASE - X1_M * hop["hi"] * 1e-6
        rows.append((cap, c, res, free, free_hi))
    return rows


def b2():
    d = tsv("band_edges_train.tsv")
    scale = X1_M / d["m"].sum()
    rows = []
    for tag in ("c16", "c64", "c256"):
        removed = d[f"fix_{tag}_removed"].sum() * scale
        events = d[f"fix_{tag}_events"].sum() * scale
        splits = d[f"fix_{tag}_splits"].sum() * scale
        cb = d[f"fix_{tag}_cbands"].sum() * scale
        cbytes = d[f"fix_{tag}_cbytes"].sum() * scale
        dlong = (d[f"fix_{tag}_long_visits"].sum() - d["long_visits_open"].sum()) * scale
        res = {}
        for k in ("c", "hi", "lo"):
            gain = removed * (VISIT[k] + WIRE_ROW[k])
            cost = (X1_BANDS * (EP[k] + DIR[k] + LIST[k]) + events * EV[k]
                    + cb * MAT_BASE[k] + cbytes * MAT_BYTE[k] + splits * SPLIT_BAND[k]
                    + dlong * LONG_PEN)
            res[k] = (gain - cost) * 1e-6
        free = (removed * (VISIT["c"] + WIRE_ROW["c"]) - dlong * LONG_PEN) * 1e-6
        free_hi = (removed * (VISIT["hi"] + WIRE_ROW["hi"]) - dlong * LONG_PEN) * 1e-6
        terms = dict(removed_ms=removed * (VISIT["c"] + WIRE_ROW["c"]) * 1e-6,
                     constructor_ms=(X1_BANDS * (EP["c"] + DIR["c"] + LIST["c"]) + events * EV["c"]
                                     + cb * MAT_BASE["c"] + cbytes * MAT_BYTE["c"]) * 1e-6,
                     consumer_delta_ms=(splits * SPLIT_BAND["c"] + dlong * LONG_PEN) * 1e-6)
        rows.append((tag, removed, events, splits, cb, cbytes, dlong, res, free, free_hi, terms))
    return rows


if __name__ == "__main__":
    print("B1 phase-partitioned chase (x1 ms; replaces the chase stage, 29.2)")
    for cap, c, res, free, free_hi in b1():
        print(f"  parts <= {cap} links ({cap*4//1024} KiB): crossing floor {c:.4f}; net central {res['c']:+.1f}, "
              f"range [{res['lo']:+.1f}, {res['hi']:+.1f}]; free ceiling (no crossings) {free:.1f} ({free_hi:.1f} at hi price)")
    print("B2 band splice (x1 ms; removes wiring stores, chase hops and spell codes of contracted rows)")
    for tag, removed, events, splits, cb, cbytes, dlong, res, free, free_hi, terms in b2():
        print(f"  cap {tag}: removed {removed/1e6:.3f} M rows ({removed/X1_M:.4f} of m), events {events/1e6:.3f} M "
              f"({removed/events:.2f} rows/event), splits {splits/1e6:.3f} M, contracted bands {cb/1e3:.0f} K, "
              f"bytes {cbytes/1e6:.2f} M, dLONG {dlong/1e3:+.0f} K; net central {res['c']:+.1f}, "
              f"range [{res['lo']:+.1f}, {res['hi']:+.1f}]; free ceiling {free:.1f} ({free_hi:.1f} optimistic)")
        print("     central terms: " + ", ".join(f"{a} {b:.2f}" for a, b in terms.items()))
