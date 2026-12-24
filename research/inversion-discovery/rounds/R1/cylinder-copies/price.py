"""Charged budget of cylinder copies against the Links -> Output hole (par_fused, x1 ms, 233 blocks).

All prices are pf/10T ns per unit from map/prices.md (pins there); x1 ms = count x ns / 1e6.
  HOP   1.433  one chase hop = chase stage / m (prices.md s7; holes.py copies() `hop`)
  SROW  1.729  a spelled row avoided, pf (prices.md s7 = (spell_settle - settle) / m)
  WC64  1.02   word_copy_le64_avx2 10T per copy (i9p:4996-5004, M)
  WC16  0.52   word_copy_le16 10T per copy (i9p:4975, H)  -- copying <= 16 B of u16 codes
  BYTE  0.017  word_copy_chunk32_byte 10T per copied byte (i9p:4989, M)
  MISS  3.65   branch_miss 10T (i9p:5146, H)
  SEQ   0.214  wire_row 10T (i9p:5075, H): one sequential per-row pass/store
  GL2   1.33   rand_hop_mlp_open_l2 10T (i9p:4961, H): one MLP random access in L2
  SIMD  0.2815 cmp32_avx2 1T per element (primitive-catalogue.json, c7772c12): cheapest SIMD
               per-element op in the catalogue; used as an OPTIMISTIC price for a line-local extent
               or twin-bitmap check (no 10T figure exists)
  TWIN  2.699  measured per-visit bookkeeping of the twin screen (#283: rank log + scatter + probes,
               71.7 ms projected over m visits; synth-operation-holes README)
Hole: Links -> Output replaced 98.66 ms, bar 8.05, budget 90.61 (prices.md s2).  A body passes iff
its net saving vs Open's chase + spell_settle exceeds the bar.  charged = 98.66 - net.
"""
import json
import sys

HOP, SROW, WC64, WC16, BYTE, MISS, SEQ, GL2, SIMD, TWIN = 1.433, 1.729, 1.02, 0.52, 0.017, 3.65, 0.214, 1.33, 0.2815, 2.699
BAR, REPL, BUDGET = 8.05, 98.66, 90.61
M, N = 26_567_581, 209_697_662


def ms(x):
    return x / 1e6


def load(path):
    return [json.loads(l) for l in open(path)]


def fixed(rs):
    S = lambda f: sum(f(r) for r in rs)
    m = S(lambda r: r["m"])
    assert m == M
    out = []
    for k in [str(k) for k in range(2, 9)]:
        for fam in ("D", "LL", "DI", "II"):
            g = lambda key: S(lambda r: r["fam"][k][fam][key])
            K = int(k)
            A, H, Bh, Hs, Bs = g("aligned"), g("hits"), g("hit_bytes"), g("hits_seg"), g("hit_bytes_seg")
            for tag, h, b in (("all", H, Bh), ("seg", Hs, Bs)):
                F = A - h
                extra_q = h * HOP if fam == "DI" else 0.0            # DI resume needs one Q access
                save_b = K * h * (HOP + SROW)
                save_c = K * h * HOP
                hit_b = h * (HOP + WC64) + b * BYTE + extra_q
                hit_c = h * (HOP + WC16) + extra_q
                ceil_b = ms(save_b - hit_b)
                ceil_c = ms(save_c - hit_c)
                # lazy line-local design (spare bit 31 fused in the link word), byte copies
                lazy = ceil_b - ms(MISS * min(h, A - h) + SIMD * K * F + SEQ * F + SEQ * M)
                # static cylinder ids (composition by L2 gathers), side-table lookup per aligned step
                static = ceil_b - ms(MISS * min(h, A - h) + A * HOP + SEQ * M + (K - 1) * M * GL2 + SEQ * F + SEQ * M)
                out.append(dict(k=K, fam=fam, src=tag, aligned=A, hits=h, copied_visits=K * h, bytes=b,
                                ceil_byte=round(ceil_b, 2), ceil_code=round(ceil_c, 2), lazy_ll=round(lazy, 2),
                                static=round(static, 2)))
    return out


def adaptive(rs):
    S = lambda f: sum(f(r) for r in rs)
    m = S(lambda r: r["m"])
    out = []
    for key in rs[0]["greedy"]:
        g = lambda f: S(lambda r: r["greedy"][key][f])
        D, C, V, Bc, X = g("decisions"), g("copies"), g("copied_visits"), g("copied_bytes"), g("chased")
        save = V * (HOP + SROW)
        percopy = C * (HOP + WC64) + Bc * BYTE
        ceil = ms(save - percopy)
        mp = MISS * min(C, D - C)
        if key.startswith(("ANY", "SEG")):
            # every visit registers as a source: log row + overwrite link word + output offset
            opt = ceil - ms(mp + D * SIMD + X * 3 * SEQ + V * SIMD + M * SEQ)
            meas = ceil - ms(mp + D * SIMD + X * TWIN + V * SIMD + M * SEQ)
        else:
            # decision-point records only: one slot/record lookup per decision, rep extent profile per
            # chased visit, record write per decision, static piece ids, byte-offset bookkeeping
            opt = ceil - ms(mp + D * HOP + X * SIMD + D * SEQ + M * SEQ + M * SEQ)
            meas = None
        out.append(dict(variant=key, decisions=D, copies=C, copied_visits=V, bytes=Bc, chased=X,
                        ceil=round(ceil, 2), net_opt=round(opt, 2), net_meas=None if meas is None else round(meas, 2)))
    return out


if __name__ == "__main__":
    fx = fixed(load(sys.argv[1]))
    print("FIXED k (C233).  ceil_byte: only per-hit record read + memcpy charged, spelled rows saved;"
          " ceil_code: hops only (Open's paged chase copies u16 codes); lazy_ll / static: full charge")
    print("k fam src | aligned hits copied_v bytes | ceil_byte ceil_code lazy_ll static")
    for r in fx:
        print(f"{r['k']} {r['fam']:2s} {r['src']} | {r['aligned']:9d} {r['hits']:8d} {r['copied_visits']:9d} {r['bytes']:10d} |"
              f" {r['ceil_byte']:7.2f} {r['ceil_code']:7.2f} {r['lazy_ll']:8.2f} {r['static']:8.2f}")
    best = max(fx, key=lambda r: r["ceil_byte"])
    print("best fixed ceil_byte", best)
    print("best fixed ceil_byte (seg)", max((r for r in fx if r["src"] == "seg"), key=lambda r: r["ceil_byte"]))
    print("best fixed ceil_code", max(fx, key=lambda r: r["ceil_code"]))
    print("best fixed lazy_ll", max(fx, key=lambda r: r["lazy_ll"]))
    print("best fixed static", max(fx, key=lambda r: r["static"]))
    if len(sys.argv) > 2:
        ad = adaptive(load(sys.argv[2]))
        print("ADAPTIVE.  ceil: per-copy record read + memcpy only; net_opt: optimistic primitive prices;"
              " net_meas: per-visit registration at the twin screen's measured 2.699 ns")
        for r in ad:
            print(f"{r['variant']:15s} D {r['decisions']:9d} C {r['copies']:8d} V {r['copied_visits']:9d} B {r['bytes']:10d} |"
                  f" ceil {r['ceil']:7.2f} net_opt {r['net_opt']:7.2f} net_meas {r['net_meas']}")
        b = max(ad, key=lambda r: r["ceil"])
        print("best adaptive ceil", b)
        print("best adaptive net_opt", max(ad, key=lambda r: r["net_opt"]))
    print(f"bar {BAR}  replaced {REPL}  budget {BUDGET}")
