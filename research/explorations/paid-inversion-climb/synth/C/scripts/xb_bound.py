#!/usr/bin/env python3
"""xb_bound.py (INV1 cross-block): build-free counts and the charged bound for cross-block reuse on the
shipped direct route (decoder origin/master 10ffe9de12b6), on the 16 shared captures.

    python3 xb_bound.py            # prints per-block counts, cross-capture reuse, the bound table

What it measures (Python + numpy on the captures only; nothing compiled):

1. Joins of the shipped BM8 elimination (replayed by ind_elimsim.py, which matches block-costs.tsv
   exactly on the 8 x1 blocks): every nonempty join, inline (both operands <= 32 B, out_scratch_flat.rs
   :2101) or cold (put_cold_bm8). Each join's result gets a structural id by hash-consing ordered child
   ids across ALL blocks (atoms = strip bytes), which is XB-SLP's key (L13), and a string id (its bytes).
2. Cross-capture reuse (same tag, the 7 other captures of the block's population): the share of a block's
   joins whose structural / string id also occurs among another capture's joins, and the share of its
   distinct dictionary words (2..16 B inline, > 16 B LONG; return words from the captures) whose bytes occur
   in another capture. The captures are 25-50 blocks apart, so these are descriptive, not bounds; the bound
   below assumes 100% reuse.
3. Coordinate coincidence: the share of a block's strips (from, to, w, byte), and of (w, byte, to - from),
   found exactly in another capture. Positional inputs are what cross-block reuse would have to match.
4. The bound: every coordinate-free (content-keyed) unit of work of the shipped route priced at its measured
   or recorded price, free and charged identification, x1 order and held out.
"""
import sys
from collections import Counter
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from ind_elimsim import arena, eliminate, final_pieces  # noqa: E402  shipped BM8 replay

INV = HERE.parents[2]
sys.path.insert(0, str(INV / "captures"))
from load import blocks, load  # noqa: E402

SID = {}          # (sid_x, sid_y) -> sid, global across blocks (XB-SLP structural key)


class W(tuple):
    """A word: a tuple of bytes with a structural id. W + W is a join (only called on nonempty words)."""
    __slots__ = ()
    log = None
    sids = {}

    def __add__(self, other):
        r = W(tuple.__add__(self, other))
        sx, sy = W.sids[id(self)] if id(self) in W.sids else None, W.sids[id(other)] if id(other) in W.sids else None
        key = (sx, sy)
        s = SID.get(key)
        if s is None:
            s = SID[key] = 256 + len(SID)
        W.sids[id(r)] = s
        W.keep.append(r)              # keep r alive so id(r) stays unique
        W.log.append((len(self), len(other), s, bytes(r)))
        return r


def replay(B):
    prev, nxt, width, word, kind, ns = arena(B)
    W.log, W.sids, W.keep = [], {}, []
    ww = []
    for w in word:
        x = W(w)
        W.keep.append(x)
        if len(w) == 1:
            W.sids[id(x)] = int(w[0])          # atom: the strip byte
        ww.append(x)
    steps, puts, put_bytes = eliminate(prev, nxt, width, ww, B.n)
    fin = final_pieces(prev, nxt, width, ww)
    assert sum(w for _i, w, _wd in fin) == int(B.meta["m"])
    log = W.log
    assert len(log) == puts and sum(a + b for a, b, _s, _t in log) == put_bytes
    W.log, W.sids, W.keep = None, {}, []
    return dict(steps=steps, joins=log, ns=ns, init=len(width) - 1)


def words(B):
    """Distinct dictionary words of the block, by bytes: (inline 2..16 B, LONG > 16 B) with visit counts.
    The seal's word is the node word followed by the next thin row's byte, i.e. the capture's return word
    shifted by one byte (text[off+1 : off+1+wlen]); checked: on x1-b1 the shifted LONG words number 273,
    each a final node word plus one byte, against 933 unshifted (more than the block's 485 LONG bands)."""
    text = np.asarray(B.text)
    off = np.asarray(B.off)
    wl = np.asarray(B.wlen)
    inline, long_ = Counter(), Counter()
    tb = text.tobytes()
    n = len(tb)
    for o, w in zip(off.tolist(), wl.tolist()):
        if w == 1:
            continue
        o = (o + 1) % n
        s = tb[o:o + w] if o + w <= n else tb[o:] + tb[:o + w - n]
        (long_ if w > 16 else inline)[s] += 1
    return inline, long_


def main():
    per = {}
    for b in blocks():
        B = load(b)
        r = replay(B)
        inl, lng = words(B)
        st = np.asarray(B.strips)
        per[b] = dict(
            n=B.n, m=int(B.meta["m"]), steps=r["steps"], ns=r["ns"], init=r["init"],
            joins=len(r["joins"]),
            cold=sum(1 for a, c, _s, _t in r["joins"] if a > 32 or c > 32),
            join_bytes=sum(a + c for a, c, _s, _t in r["joins"]),
            cold_bytes=sum(a + c for a, c, _s, _t in r["joins"] if a > 32 or c > 32),
            jsid=Counter(s for _a, _c, s, _t in r["joins"]),
            jstr=Counter(t for _a, _c, _s, t in r["joins"]),
            jcold_sid=Counter(s for a, c, s, _t in r["joins"] if a > 32 or c > 32),
            inl=inl, lng=lng,
            strips=set(map(tuple, st.tolist())),
            shifts=set((w, c, t - f) for f, t, w, c in st.tolist()),
        )
        p = per[b]
        print(f"{b[0]}-b{b[1]}: n {p['n']} m {p['m']} strips {p['ns']} steps {p['steps']} joins {p['joins']} "
              f"(cold {p['cold']}, {p['cold'] / max(1, p['joins']):.3f}) join_bytes {p['join_bytes']} "
              f"distinct inline words {len(inl)} LONG {len(lng)} LONG bytes {sum(len(k) for k in lng)}",
              flush=True)

    print("\n# cross-capture reuse (same tag; each block against the union of the other 7 captures)")
    print("block | joins: struct / string / cold-struct | inline words: count / bytes | LONG words: count / "
          "bytes / visits | strips exact | strip shifts")
    pooled = {}
    for tag in ("x1", "dev"):
        bs = [b for b in per if b[0] == tag]
        acc = Counter()
        for b in bs:
            others = [per[o] for o in bs if o != b]
            osid = set().union(*[set(o["jsid"]) for o in others])
            ostr = set().union(*[set(o["jstr"]) for o in others])
            oinl = set().union(*[set(o["inl"]) for o in others])
            olng = set().union(*[set(o["lng"]) for o in others])
            ostrips = set().union(*[o["strips"] for o in others])
            oshift = set().union(*[o["shifts"] for o in others])
            p = per[b]
            js = sum(c for s, c in p["jsid"].items() if s in osid)
            jt = sum(c for t, c in p["jstr"].items() if t in ostr)
            jc = sum(c for s, c in p["jcold_sid"].items() if s in osid)
            ic = sum(1 for w in p["inl"] if w in oinl)
            ib = sum(len(w) for w in p["inl"] if w in oinl)
            lc = sum(1 for w in p["lng"] if w in olng)
            lb = sum(len(w) for w in p["lng"] if w in olng)
            lv = sum(c for w, c in p["lng"].items() if w in olng)
            se = sum(1 for s in p["strips"] if s in ostrips)
            ss = sum(1 for s in p["shifts"] if s in oshift)
            row = dict(joins=p["joins"], js=js, jt=jt, cold=p["cold"], jc=jc,
                       inl=len(p["inl"]), ic=ic, inlb=sum(len(w) for w in p["inl"]), ib=ib,
                       lng=len(p["lng"]), lc=lc, lngb=sum(len(w) for w in p["lng"]), lb=lb,
                       lngv=sum(p["lng"].values()), lv=lv, ns=len(p["strips"]), se=se,
                       nsh=len(p["shifts"]), ss=ss)
            acc.update(row)
            print(f"{tag}-b{b[1]} | {js / p['joins']:.4f} / {jt / p['joins']:.4f} / "
                  f"{jc / max(1, p['cold']):.4f} | {ic / max(1, len(p['inl'])):.4f} / "
                  f"{ib / max(1, row['inlb']):.4f} | {lc / max(1, row['lng']):.4f} / "
                  f"{lb / max(1, row['lngb']):.4f} / {lv / max(1, row['lngv']):.4f} | "
                  f"{se / max(1, row['ns']):.5f} | {ss / max(1, row['nsh']):.5f}")
        pooled[tag] = acc
        a = acc
        print(f"POOL {tag} | {a['js'] / a['joins']:.4f} / {a['jt'] / a['joins']:.4f} / "
              f"{a['jc'] / a['cold']:.4f} | {a['ic'] / a['inl']:.4f} / {a['ib'] / a['inlb']:.4f} | "
              f"{a['lc'] / a['lng']:.4f} / {a['lb'] / a['lngb']:.4f} / {a['lv'] / a['lngv']:.4f} | "
              f"{a['se'] / a['ns']:.5f} | {a['ss'] / a['nsh']:.5f}")
        print(f"     {tag} pooled joins {a['joins']} cold {a['cold']} ({a['cold'] / a['joins']:.4f}); "
              f"distinct LONG words {a['lng']} bytes {a['lngb']}; inline {a['inl']} bytes {a['inlb']}")

    # ---- the bound (x1 CPU ms over the 233 Open blocks, 10t_direct, 0.5.35) ----
    X1 = dict(joins=1_647_746, steps=2_668_970, bands=827_858, bands_short=262_001, bands_long=106_866,
              tables=1_398, blocks=233, pages=115_382)
    P = dict(rand_hop_mlp_open_l2=1.33, rand_hop_mlp_open_l3=4.45, branch_miss=3.65,
             word_copy_le32_avx2=0.72, word_copy_chunk32_byte=0.017, store_cycle=0.205,
             rand_hop_l2_128k=3.91, rand_hop_l3_4m=33.5, rand_hop_dram_64m=87.83)
    dev = pooled["dev"]
    HO_JOINS = dev["joins"] * 233 / 8          # held-out joins scaled from the 8 dev captures
    G_COPY = (7.44, 7.18)        # BM8 copy-only join work, x1 / held out (b-seed-dyn-rope-elim-fused-sealwire.md §3)
    SEAL_COPY = 0.24             # seal's tape-to-spelling LONG copies (same file §3): bytes x 0.017 + bands x 0.72
    SEAL_INLINE = X1["bands_short"] * P["word_copy_le32_avx2"] * 1e-6     # inline slot copies, generous
    TABLES = 3.06                # 1,398 Huffman table builds (INV1/huffman.md:108)
    PHANTOM = TABLES * 3 / 4     # x4: copies 2-4 of every table vector hit a cache that spans 431 blocks
    RESET = X1["blocks"] * 8192 * P["word_copy_chunk32_byte"] * 1e-6   # per-block constant resets (<= 8 KiB)
    OTHER = 352.677 - 345.693    # whole call minus the nine stage prices: tiny blocks + call overhead
    TINY_TABLES = 198 * 2 * TABLES / X1["tables"]   # 198 tiny x1 blocks x 2 tables at the per-table build price
    rho = 0.9116                 # L13 consecutive-block structural repeat rate (the most favourable recorded)
    out = {}
    for col, joins, g in (("x1", X1["joins"], G_COPY[0]), ("held-out", HO_JOINS, G_COPY[1])):
        idf = joins * P["rand_hop_mlp_open_l2"] * 1e-6
        idr = joins * P["rand_hop_mlp_open_l3"] * 1e-6
        miss = (1 - rho) * joins * (P["branch_miss"] + 2 * P["store_cycle"]) * 1e-6
        out[col] = dict(G=g, idf=idf, idr=idr, miss=miss,
                        xb100=g - idf, xbrho=rho * g - idf - miss, xbreal=rho * g - idr - miss,
                        free=g + SEAL_COPY + SEAL_INLINE + RESET + TINY_TABLES,
                        charged=g - idf + SEAL_COPY + SEAL_INLINE + RESET + TINY_TABLES)
    a, h = out["x1"], out["held-out"]
    print("\n# bound (x1 ms; positive = saving)                                              x1  held-out")
    rows = [
        ("join copy work, free identification, 100% reuse (G_copy)", a["G"], h["G"]),
        ("  identification floor: one L2-MLP probe a join (all joins)", -a["idf"], -h["idf"]),
        ("  -> XB-SLP charged ceiling at 100% reuse", a["xb100"], h["xb100"]),
        ("  -> at rho 0.9116 (L13, consecutive) with mispredicted miss inserts", a["xbrho"], h["xbrho"]),
        ("  -> realistic: probes at L3 MLP (persistent table +564-896 KiB a worker)", a["xbreal"], h["xbreal"]),
        ("seal dictionary copies (LONG 0.24 + inline slots), free", SEAL_COPY + SEAL_INLINE, SEAL_COPY + SEAL_INLINE),
        ("Huffman table builds, free, 100% reuse", TABLES, TABLES),
        ("  credited on x1 order / held out (0 of 1,398 / 0 of 1,962 repeat)", 0.0, 0.0),
        ("  phantom on x4 only (3/4 of the builds; never credited)", PHANTOM, 0.0),
        ("per-block constant resets (<= 8 KiB a block)", RESET, RESET),
        ("tiny blocks' table builds (198 x 2 tables), free, 100% reuse", TINY_TABLES, TINY_TABLES),
        ("CONTENT-KEYED TOTAL, free identification, 100% reuse", a["free"], h["free"]),
        ("CONTENT-KEYED TOTAL, identification at the L2-MLP floor", a["charged"], h["charged"]),
        ("  + the x4 phantom (what an x4 timing would wrongly show)", a["free"] + PHANTOM, h["free"]),
        ("non-stage residue of the call (tiny blocks + overhead), whole", OTHER, OTHER),
    ]
    for name, u, v in rows:
        print(f"{name:82s} {u:7.2f} {v:7.2f}")
    print(f"identification realistic (L3 MLP) x1 {a['idr']:.2f}; miss inserts x1 {a['miss']:.2f}; "
          f"held-out joins scaled {HO_JOINS:,.0f}")

    # ---- the placement family: what the Finish reads that the Plan wrote (x1 lines) ----
    x1 = pooled["x1"]
    dict_bytes_blk = (256 * 16 + X1["bands_short"] / 233 * 16 + X1["bands"] / 233 * 0 +
                      x1["lngb"] / 8 + (256 + X1["bands_short"] / 233 + x1["lng"] / 8))
    dict_lines = dict_bytes_blk / 64 * 233
    pages = X1["pages"]
    print("\n# placement family (Plan -> Finish hand-off), x1")
    print(f"dictionary per block ~{dict_bytes_blk / 1024:.1f} KiB (256 literal + {X1['bands_short'] / 233:.0f} "
          f"inline slots of 16 B, {x1['lngb'] / 8 / 1024:.1f} KiB LONG bytes, widths): {dict_lines:,.0f} lines x1; "
          f"tape page heads {pages:,}")
    for name, lat in (("L2", P["rand_hop_l2_128k"]), ("L3", P["rand_hop_l3_4m"]), ("DRAM", P["rand_hop_dram_64m"])):
        print(f"  every hand-off line a fully exposed {name:4s} miss: {(dict_lines + pages) * lat * 1e-6:6.2f} ms x1")
    best = (dict_lines + pages) * (P["rand_hop_dram_64m"] - P["rand_hop_l2_128k"]) * 1e-6
    l3 = (dict_lines + pages) * (P["rand_hop_l3_4m"] - P["rand_hop_l2_128k"]) * 1e-6
    print(f"  ceiling of any placement (DRAM-resident baseline -> planner-L2): {best:.2f}; "
          f"(L3 baseline -> L2): {l3:.2f}; the chase (links 445 KiB + tape 248 KiB) evicts the dictionary "
          f"from the planner's L2 before any Finish, so the reachable target is L3, not L2")
    # MLP-aware: the speller's widths/slots loads depend only on the code (sequential tape), not on the
    # output offset chain d += widths[c], so ~22 codes in a 224-entry ROB overlap their dictionary misses
    # (12 fill buffers: MLP ~10); a tape page head is issued ~22 codes (~33 ns) before use.
    MLP, LEAD = 10, 33.0
    dram_mlp = dict_lines * P["rand_hop_dram_64m"] / MLP * 1e-6 + pages * max(0.0, P["rand_hop_dram_64m"] - LEAD) * 1e-6
    l3_mlp = dict_lines * P["rand_hop_l3_4m"] / MLP * 1e-6 + pages * max(0.0, P["rand_hop_l3_4m"] - LEAD) * 1e-6
    noml = (dict_lines + pages) * (P["rand_hop_dram_64m"] - P["rand_hop_l3_4m"]) * 1e-6
    print(f"  with MLP {MLP} on dictionary loads and a {LEAD:.0f} ns tape-head lead: all-DRAM {dram_mlp:.2f}, "
          f"all-L3 {l3_mlp:.2f}; placement ceiling (DRAM -> L3) {dram_mlp - l3_mlp:.2f} at a cross-worker share of 1")
    for share in (0.311, 0.5, 1.0):
        print(f"  cross-worker share {share:.3f} (0.311 = 290/932, VM, 4 workers): no-MLP {share * noml:6.2f}, "
              f"MLP {share * (dram_mlp - l3_mlp):5.2f} ms x1")
    print("bar 10.58")


if __name__ == "__main__":
    main()
