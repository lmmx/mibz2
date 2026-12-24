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
import json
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
    X1 = dict(joins=1_647_746, steps=2_668_970, m=26_567_581, bands=827_858, bands_short=262_001,
              bands_long=106_866, tables=1_398, blocks=233)
    P = dict(rand_hop_mlp_open_l2=1.33, rand_hop_mlp_open_l3=4.45, branch_miss=3.65,
             word_copy_le32_avx2=0.72, word_copy_chunk32_byte=0.017, store_cycle=0.205,
             seq_read_dram_byte_10t=0.3035, seq_read_l1l2_byte=0.006,
             first_touch_page_us=0.75)   # 0.58-0.60 us kernel + 890-915 user cycles a 4 KiB page (PMU readback)
    dev = pooled["dev"]
    HO_JOINS = dev["joins"] * 233 / 8          # held-out regime (distinct-dev captures), joins scaled to 233 blocks
    G_COPY = (7.44, 7.18)        # BM8 copy-only join work, x1 / held out (b-seed-dyn-rope-elim-fused-sealwire.md)
    SEAL_COPY = 0.24             # seal's LONG copies into `spelling` (same file): bytes x 0.017 + bands x 0.72
    SEAL_INLINE = X1["bands_short"] * P["word_copy_le32_avx2"] * 1e-6     # inline slot copies, generous
    SEAL_IDENT = (X1["bands_short"] + X1["bands_long"]) * P["rand_hop_mlp_open_l2"] * 1e-6  # one probe a word
    TABLES = 3.06                # 1,398 Open Huffman table builds (INV1/huffman.md)
    PHANTOM = TABLES * 3 / 4     # x4 only: copies 2-4 of every vector hit a call-wide cache (never credited)
    RESET = X1["blocks"] * 8192 * P["word_copy_chunk32_byte"] * 1e-6   # per-block constant resets (<= 8 KiB)
    OTHER = 352.677 - 345.693    # whole call minus the nine stage prices: tiny blocks + call overhead
    TINY_REP = 190               # xb_tables.py: tiny-block tables equal to an earlier table of the call (of 398)
    TINY_TABLES = TINY_REP * TABLES / X1["tables"]   # at the Open per-table build price (generous)
    rho = 0.9116                 # L13 consecutive-block structural repeat rate (the most favourable recorded)
    WORKERS = 10
    out = {}
    for col, joins, g in (("x1", X1["joins"], G_COPY[0]), ("held-out", HO_JOINS, G_COPY[1])):
        idf = joins * P["rand_hop_mlp_open_l2"] * 1e-6
        idr = joins * P["rand_hop_mlp_open_l3"] * 1e-6
        ids = joins * P["store_cycle"] * 1e-6                      # a 4 B structural id stored per join
        ft = [WORKERS * kib / 4 * P["first_touch_page_us"] / 4 * 1e-3 for kib in (564, 896)]  # x4 call / 4
        miss = (1 - rho) * joins * (P["branch_miss"] + 2 * P["store_cycle"]) * 1e-6
        book = ids + ft[1]
        xb100 = g - idf - book
        xbrho = rho * g - idf - book - miss
        xbreal = rho * g - idr - book - miss
        rho_far = pooled["x1" if col == "x1" else "dev"]
        rho_far = rho_far["js"] / rho_far["joins"]                  # union of 7 captures 25-50 blocks apart
        miss_far = (1 - rho_far) * joins * (P["branch_miss"] + 2 * P["store_cycle"]) * 1e-6
        xbfar = rho_far * g - idf - book - miss_far
        seal_net = SEAL_COPY + SEAL_INLINE - SEAL_IDENT
        out[col] = dict(G=g, idf=idf, idr=idr, ids=ids, ft=ft, miss=miss, xb100=xb100, xbrho=xbrho, xbreal=xbreal,
                        rho_far=rho_far, xbfar=xbfar,
                        seal_net=seal_net,
                        free=g + SEAL_COPY + SEAL_INLINE + RESET + TINY_TABLES,
                        charged=max(0.0, xb100) + max(0.0, seal_net) + RESET + TINY_TABLES,
                        real=max(0.0, xbreal) + max(0.0, seal_net) + RESET + TINY_TABLES)
    a, h = out["x1"], out["held-out"]
    print("\n# bound (x1 ms; positive = saving)                                              x1  held-out")
    rows = [
        ("J  join copy work, free identification, 100% reuse (G_copy)", a["G"], h["G"]),
        ("   identification floor: one L2-MLP probe a join, on ALL joins", -a["idf"], -h["idf"]),
        ("   structural id stored per join (4 B, one store)", -a["ids"], -h["ids"]),
        ("   persistent table first touch, 10 workers x 896 KiB a fresh call (564 KiB: see below)", -a["ft"][1], -h["ft"][1]),
        ("   -> XB-SLP charged ceiling at 100% reuse", a["xb100"], h["xb100"]),
        ("   -> at rho 0.9116 (L13, consecutive blocks) with mispredicted miss inserts", a["xbrho"], h["xbrho"]),
        ("   -> at the pooled reuse of blocks 25-50 apart (x1 0.7961 / dev 0.8351; a pool worker sees every ~10th)",
         a["xbfar"], h["xbfar"]),
        ("   -> realistic: probes at L3 MLP (the +564-896 KiB table is not L2-resident)", a["xbreal"], h["xbreal"]),
        ("D  seal dictionary copies (LONG 0.24 + inline slots), free identification", SEAL_COPY + SEAL_INLINE,
         SEAL_COPY + SEAL_INLINE),
        ("   less one L2-MLP probe a non-literal band word (identification)", -SEAL_IDENT, -SEAL_IDENT),
        ("   -> XDict charged ceiling", a["seal_net"], h["seal_net"]),
        ("T  Open Huffman table builds, free, 100% reuse", TABLES, TABLES),
        ("   credited on x1 order / held out (0 of 1,398 / 0 of 1,962 repeat)", 0.0, 0.0),
        ("   phantom on x4 only (3/4 of the builds; never credited)", PHANTOM, 0.0),
        ("t  tiny-block tables equal to an earlier one (190 of 398), free, Open price", TINY_TABLES, TINY_TABLES),
        ("R  per-block constant resets (<= 8 KiB a block)", RESET, RESET),
        ("CONTENT-KEYED TOTAL, free identification, 100% reuse (J+D+R+t)", a["free"], h["free"]),
        ("CONTENT-KEYED TOTAL, charged at floors, each body applied only if positive", a["charged"], h["charged"]),
        ("CONTENT-KEYED TOTAL, realistic (XB-SLP not applied: negative)", a["real"], h["real"]),
        ("   + the x4 phantom (what an x4 timing would wrongly show)", a["free"] + PHANTOM, h["free"]),
        ("non-stage residue of the call (tiny blocks + overhead), whole; tiny contents repeat 0 of 198",
         OTHER, OTHER),
    ]
    for name, u, v in rows:
        print(f"{name:88s} {u:7.2f} {v:7.2f}")
    print(f"identification realistic (L3 MLP) x1 {a['idr']:.2f}; miss inserts x1 {a['miss']:.2f}; table first touch "
          f"x1 {a['ft'][0]:.2f}-{a['ft'][1]:.2f}; held-out joins scaled {HO_JOINS:,.0f}")

    # ---- the placement family: Plan -> Finish hand-off residency (values unchanged; idle bound is a record) ----
    x1 = pooled["x1"]
    dict_blk = 256 * 16 + X1["bands_short"] / 233 * 16 + x1["lngb"] / 8 + (256 + X1["bands_short"] / 233 + x1["lng"] / 8)
    hand = 2 * X1["m"] + dict_blk * 233                    # tape codes (2 B a code) + dictionary, x1 bytes
    absolute = hand * (P["seq_read_dram_byte_10t"] - P["seq_read_l1l2_byte"]) * 1e-6
    print("\n# placement family (Plan -> Finish hand-off), x1")
    print(f"hand-off bytes x1: tape 2m {2 * X1['m'] / 1e6:.1f} MB + dictionary {dict_blk * 233 / 1e6:.2f} MB "
          f"(~{dict_blk / 1024:.1f} KiB a block) = {hand / 1e6:.1f} MB")
    print(f"  absolute ceiling (every hand-off byte DRAM-resident today at the 10-thread stream price, L1/L2 after): "
          f"{absolute:.2f}")
    sim = json.loads((HERE / "out" / "l3evict_check_sim.json").read_text())
    for r in sim["runs"]:
        if r["policy"] == "QLRU-A" and not r["evict"] and r["workers"] == 10 and r["out"] == "fresh":
            t = r["by_kind_KB_block"]["tape"][0]
            print(f"  E1-checker L3 model, QLRU-A, lag {r['lag']}, W {r['W_KB']:.0f} KB: tape refetch {t:6.1f} KB/block, "
                  f"live tapes {r['live_tapes_mean']:.1f} -> at most {t * 1e3 * 233 * P['seq_read_dram_byte_10t'] * 1e-6:5.2f} ms x1")
    print("  the shipped pool holds 4.5-4.9 live programs at ten workers (epoch-edge-scratch-ownership VM replay, cited by "
          "l3evict_check_sim.py), i.e. the lag-0 end; lag 1 (about 14.6 live) is the inventor's E1 setting")
    print("bar 10.58")


if __name__ == "__main__":
    main()
