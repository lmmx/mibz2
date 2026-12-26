"""Convert the E1 counts (out/cg/*.json, out/cg-blocks.jsonl, line-level attribution of the warm 256 KiB runs) into
x1 ms with the formulas of spi-consumer.md s4, and print the consumer, removed ledger, ceilings and budgets.
usage: python3 tools/price.py  (writes out/price.json and prints the tables)"""
import collections
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
CG = "/tmp/claude-0/s/999598212557/scratchpad/spi-consumer/cg"

# ---- MODEL s2 prices (i9, ten workers) and conversion
NS = 1.024 / 5          # ns per cycle
P_L2 = 1.33             # D1 miss served by L2 (random gather with MLP)
P_L3 = 4.45             # 256 KiB-geometry LL miss served by L3 (MLP-inclusive; not divided again)
P_MIS = 3.65            # branch mispredict
ISSUE = 4.0             # Ir per cycle at the 4-wide issue peak
# ---- x1 counts (W1 pooled TRAIN, scaled by the m-ratio 2.0371; waves/W1/interval-maps/out/spi-x1-train.agg.txt)
M_X1 = 26.57e6          # Open retained visits x1 (MODEL s1)
V_X1 = 7.234e6          # SPI(',') visits x1
P_X1 = 1.553e6          # SPI(',') maximal pieces x1
BLK_X1 = 233
# ---- MODEL s1 removed stages (x1 ms) [lo, central, hi]
REMOVED = dict(arena=(9.8, 9.8, 9.8), eliminate=(18.2, 21.4, 24.6), seal=(10.8, 10.8, 10.8),
               wiring=(20.42, 20.42, 20.42), tape_el=(3.0, 4.0, 5.0), chase=(29.2, 29.2, 29.2),
               spelling=(14.8, 31.5, 31.5))
FIXED_CTOR = dict(row_run_index=8.6, final_piece_sort=5.44, piece_seal=20.19)   # W1 B1/B2 fixed terms
BAR = 9.80


def load(tag):
    return json.load(open(f"{ROOT}/out/cg/{tag}.json"))


def per_unit(tag, stage):
    r = load(tag)
    bl = r["blocks"]
    units = sum(b["m"] for b in bl) if r["mode"] == "open" else sum(b["V"] for b in bl)
    s = r["stages"][stage]
    return {k: v / units for k, v in s.items()}, units, len(bl)


def issue_mis(u):
    return u["Ir"] / ISSUE * NS + (u["Bcm"] + u["Bim"]) * P_MIS


def lines(path, fns):
    ev, fn, fl = None, None, None
    acc = collections.defaultdict(collections.Counter)
    for line in open(path):
        if line.startswith("events:"):
            ev = line.split()[1:]
        elif line.startswith("fl="):
            fl = line[3:].strip().rsplit("/", 1)[-1]
        elif line.startswith("fn="):
            fn = line[3:].strip()
        elif line[:1].isdigit() and fn and any(f in fn for f in fns):
            p = line.split()
            for e, v in zip(ev, p[1:]):
                acc[(fl, int(p[0]))][e] += int(v)
    return acc


def emit_random_reads(tag, fns, units):
    """read misses of the emit stage split into the sequential tape stream (the u16 code read, core ptr
    read_unaligned at mod.rs:1755) and everything else (dictionary: random)"""
    acc = lines(f"{CG}/{tag}.out", fns)
    seq = collections.Counter()
    rnd = collections.Counter()
    for (fl, ln), c in acc.items():
        (seq if (fl, ln) == ("mod.rs", 1755) else rnd).update(c)
    return {k: v / units for k, v in seq.items()}, {k: v / units for k, v in rnd.items()}


def main():
    out = {}
    # ------------------------------------------------------------ chase
    uo, mo, _ = per_unit("open-warm-L2-train", "chase")
    us, vs, nb = per_unit("spi-b-warm-L2-train", "chase")
    add_o = uo["Ir"] / ISSUE * NS + (uo["D1mr"] - uo["DLmr"]) * P_L2 + uo["DLmr"] * P_L3 + uo["Bcm"] * P_MIS
    add_s = us["Ir"] / ISSUE * NS + (us["D1mr"] - us["DLmr"]) * P_L2 + us["DLmr"] * P_L3 + us["Bcm"] * P_MIS
    hop_a = issue_mis(us)
    hop_b = add_s / add_o * 1.10
    hop = dict(lo=0.53, c=max(hop_a, hop_b, 0.60), hi=0.86)
    out["chase"] = dict(open_additive_ns=add_o, spi_additive_ns=add_s, spi_issue_mis_ns=hop_a, spi_open_ratio_ns=hop_b,
                        hop=hop, ms={k: v * V_X1 / 1e6 for k, v in hop.items()})
    # ------------------------------------------------------------ wiring
    uo, _, _ = per_unit("open-warm-L2-train", "wire")
    us, _, _ = per_unit("spi-b-warm-L2-train", "wire")

    def wire_add(u, reads=True):
        x = u["Ir"] / ISSUE * NS + u["Bcm"] * P_MIS + u["DLmw"] * P_L3
        if reads:
            x += (u["D1mr"] - u["DLmr"]) * P_L2 + u["DLmr"] * P_L3
        return x
    k_w = 20.42 / (wire_add(uo) * M_X1 / 1e6)
    w = dict(lo=wire_add(us, reads=False) * k_w, c=wire_add(us) * k_w, hi=wire_add(us) * 1.2)
    out["wire"] = dict(open_additive_ms=wire_add(uo) * M_X1 / 1e6, k_wire=k_w, ns_per_row=w,
                       ms={k: v * V_X1 / 1e6 for k, v in w.items()}, ir_per_piece=us["Ir"] * vs / sum(
                           b["pieces"] for b in load("spi-b-warm-L2-train")["blocks"]))
    # ------------------------------------------------------------ RLE1 scan + edit
    us, _, _ = per_unit("spi-b-warm-L2-train", "rle1")
    base = issue_mis(us)
    seq_lines = us["DLmr"]
    r = dict(lo=base, c=base + 0.5 * seq_lines * P_L3, hi=base + seq_lines * P_L3)   # half-exposed sequential arena lines (E2 VM split: 28-30 us a block)
    out["rle1"] = dict(ns_per_visit=r, ms={k: v * V_X1 / 1e6 for k, v in r.items()})
    # ------------------------------------------------------------ tape (memset + cliff), scaled by page count
    bl_o = load("open-warm-L2-train")["blocks"]
    bl_s = load("spi-b-warm-L2-train")["blocks"]
    pages_o = sum(b["m"] / 256 + 98 for b in bl_o)
    pages_s = sum(b["V"] / 256 + 98 for b in bl_s)
    ratio = pages_s / pages_o
    out["tape"] = dict(page_ratio=ratio, ms=dict(lo=ratio * 3.0, c=ratio * 4.0, hi=ratio * 5.0))
    # ------------------------------------------------------------ spelling
    uo, mo, _ = per_unit("open-warm-L2-train", "emit")
    us, vs, _ = per_unit("spi-b-warm-L2-train", "emit")
    im_o = issue_mis(uo) * M_X1 / 1e6
    im_s = issue_mis(us) * V_X1 / 1e6
    seq_o, rnd_o = emit_random_reads("open-warm-L2-train", ["spell_shipped_avx2", "emit_shipped", "copy_small_cold"], mo)
    seq_s, rnd_s = emit_random_reads("spi-b-warm-L2-train", ["spell_b_avx2", "emit_b", "spell_page_b"], vs)
    mem_o = ((rnd_o["D1mr"] - rnd_o["DLmr"]) * P_L2 + rnd_o["DLmr"] * P_L3) * M_X1 / 1e6
    mem_s = ((rnd_s["D1mr"] - rnd_s["DLmr"]) * P_L2 + rnd_s["DLmr"] * P_L3) * V_X1 / 1e6
    dmem = mem_s - mem_o
    # cold finish (the Buffer is planned early and spelled at its in-order finish, possibly on another worker):
    # extra random dictionary lines that miss the 2 MiB share, priced at DRAM 87.83 ns over ~10 independent visits
    # in flight (spelling visits carry no dependent chain), i.e. 8.78 ns a line
    _, rnd_oc = emit_random_reads("open-cold-L3-train", ["spell_shipped_avx2", "emit_shipped", "copy_small_cold"], mo)
    _, rnd_sc = emit_random_reads("spi-b-cold-L3-train", ["spell_b_avx2", "emit_b", "spell_page_b"], vs)
    cold_lines_x1 = rnd_sc["DLmr"] * V_X1 - rnd_oc["DLmr"] * M_X1
    dmem_cold = cold_lines_x1 * 8.78 / 1e6
    dmem_band = dict(lo=0.5 * dmem, c=dmem, hi=max(1.5 * dmem, dmem_cold))
    k_cost = 31.5 / im_o          # cost-map basis (MODEL s1 31.5)
    k_pmu = 14.8 / im_o           # PMU / rule-4 basis (0.557 ns a visit)
    out["spell"] = dict(open_issue_mis_ms=im_o, spi_issue_mis_ms=im_s, k_cost=k_cost, k_pmu=k_pmu,
                        open_random_lines_per_blk=dict(D1=rnd_o["D1mr"] * mo / 24, LL=rnd_o["DLmr"] * mo / 24),
                        spi_random_lines_per_blk=dict(D1=rnd_s["D1mr"] * vs / 24, LL=rnd_s["DLmr"] * vs / 24),
                        open_tape_lines_per_blk=dict(D1=seq_o["D1mr"] * mo / 24, LL=seq_o["DLmr"] * mo / 24),
                        spi_tape_lines_per_blk=dict(D1=seq_s["D1mr"] * vs / 24, LL=seq_s["DLmr"] * vs / 24),
                        mem_open_ms=mem_o, mem_spi_ms=mem_s, dmem_ms=dmem, cold_extra_random_lines_x1=cold_lines_x1,
                        dmem_cold_ms=dmem_cold, dmem_band=dmem_band,
                        spi_cost_basis=im_s * k_cost, spi_pmu_basis=im_s * k_pmu)
    # ------------------------------------------------------------ totals, two removal bases
    res = {}
    for basis in ("cost", "pmu"):
        k = k_cost if basis == "cost" else k_pmu
        sp = im_s * k
        cons = dict(
            lo=out["wire"]["ms"]["lo"] + out["rle1"]["ms"]["lo"] + out["tape"]["ms"]["lo"] + out["chase"]["ms"]["lo"] + sp + dmem_band["lo"],
            c=out["wire"]["ms"]["c"] + out["rle1"]["ms"]["c"] + out["tape"]["ms"]["c"] + out["chase"]["ms"]["c"] + sp + dmem_band["c"],
            hi=out["wire"]["ms"]["hi"] + out["rle1"]["ms"]["hi"] + out["tape"]["ms"]["hi"] + out["chase"]["ms"]["hi"] + sp + dmem_band["hi"])
        spell_removed = 31.5 if basis == "cost" else 14.8
        rem_c = sum(v[1] for kk, v in REMOVED.items() if kk != "spelling") + spell_removed
        rem_lo = sum(v[0] for kk, v in REMOVED.items() if kk != "spelling") + spell_removed
        rem_hi = sum(v[2] for kk, v in REMOVED.items() if kk != "spelling") + spell_removed
        comp_c = REMOVED["wiring"][1] + REMOVED["tape_el"][1] + REMOVED["chase"][1] + spell_removed
        comp_lo = REMOVED["wiring"][0] + REMOVED["tape_el"][0] + REMOVED["chase"][0] + spell_removed
        comp_hi = REMOVED["wiring"][2] + REMOVED["tape_el"][2] + REMOVED["chase"][2] + spell_removed
        fixed = sum(FIXED_CTOR.values())
        res[basis] = dict(
            spelling_ms=sp, consumer=cons, removed=dict(lo=rem_lo, c=rem_c, hi=rem_hi),
            ceiling=dict(c=rem_c - cons["c"] - fixed, lo=rem_lo - cons["hi"] - fixed, hi=rem_hi - cons["lo"] - fixed),
            budget_all_in=dict(c=rem_c - cons["c"] - BAR, lo=rem_lo - cons["hi"] - BAR, hi=rem_hi - cons["lo"] - BAR),
            budget_cells_trie_dict=dict(c=rem_c - cons["c"] - BAR - fixed, lo=rem_lo - cons["hi"] - BAR - fixed,
                                        hi=rem_hi - cons["lo"] - BAR - fixed),
            composition_removed=dict(lo=comp_lo, c=comp_c, hi=comp_hi),
            composition_induction_budget=dict(c=comp_c - cons["c"] - BAR, lo=comp_lo - cons["hi"] - BAR,
                                              hi=comp_hi - cons["lo"] - BAR))
    out["totals"] = res
    # ------------------------------------------------------------ DEV (distinct) regime, per Open visit
    dev = {}
    for st in ("wire", "chase", "emit", "rle1"):
        u_o, m_d, nb_d = per_unit("open-warm-L2-dev", st) if st != "rle1" else (None, None, None)
        u_s, v_d, _ = per_unit("spi-b-warm-L2-dev", st)
        dev[st] = dict(spi=u_s, open=u_o)
    bl_od = load("open-warm-L2-dev")["blocks"]
    bl_sd = load("spi-b-warm-L2-dev")["blocks"]
    m_d = sum(b["m"] for b in bl_od)
    v_d = sum(b["V"] for b in bl_sd)
    vm = v_d / m_d
    # per Open visit ns: SPI consumer at the same conversions as TRAIN central (cost basis), Open removed per visit
    us = dev["wire"]["spi"]
    wire_d = wire_add(us) * k_w * vm
    rle_d = (issue_mis(dev["rle1"]["spi"]) + 0.5 * dev["rle1"]["spi"]["DLmr"] * P_L3) * vm
    hop_d = 0.60 * vm
    pages_od = sum(b["m"] / 256 + 98 for b in bl_od)
    pages_sd = sum(b["V"] / 256 + 98 for b in bl_sd)
    tape_d = (pages_sd / pages_od) * 4.0 / (M_X1 / 1e6)
    seq_od, rnd_od = emit_random_reads("open-warm-L2-dev", ["spell_shipped_avx2", "emit_shipped", "copy_small_cold"], m_d)
    seq_sd, rnd_sd = emit_random_reads("spi-b-warm-L2-dev", ["spell_b_avx2", "emit_b", "spell_page_b"], v_d)
    mem_od = (rnd_od["D1mr"] - rnd_od["DLmr"]) * P_L2 + rnd_od["DLmr"] * P_L3
    mem_sd = ((rnd_sd["D1mr"] - rnd_sd["DLmr"]) * P_L2 + rnd_sd["DLmr"] * P_L3) * vm
    im_od = issue_mis(dev["emit"]["open"])
    im_sd = issue_mis(dev["emit"]["spi"]) * vm
    dev_out = {}
    for basis, k in (("cost", k_cost), ("pmu", k_pmu)):
        sp_open = (31.5 if basis == "cost" else 14.8) / (M_X1 / 1e6)
        cons = wire_d + rle_d + hop_d + tape_d + im_sd * k + (mem_sd - mem_od)
        rem_cons = (20.42 + 4.0 + 29.2) / (M_X1 / 1e6) + sp_open
        dev_out[basis] = dict(spi_consumer_ns_per_open_visit=cons, open_consumer_removed_ns_per_open_visit=rem_cons,
                              consumer_net_ns_per_open_visit=rem_cons - cons,
                              parts=dict(wire=wire_d, rle1=rle_d, chase=hop_d, tape=tape_d, spell=im_sd * k,
                                         dmem=mem_sd - mem_od, open_issue_mis_ns=im_od))
    out["dev"] = dict(V_over_m=vm, blocks=len(bl_sd), m=m_d, V=v_d, per_basis=dev_out,
                      pieces_over_V=sum(b["pieces"] for b in bl_sd) / v_d)
    # ------------------------------------------------------------ per-block spread (warm 256 KiB, cost basis)
    rows = [json.loads(x) for x in open(f"{ROOT}/out/cg-blocks.jsonl")]
    by = collections.defaultdict(dict)
    for r in rows:
        by[(r["sset"], r["id"])][r["mode"]] = r
    spread = []
    for key, d in sorted(by.items()):
        o, s = d["open"], d["spi-b"]
        m, v = o["block"]["m"], s["block"]["V"]
        def u(rr, st, units):
            return {kk: vv / units for kk, vv in rr["stages"][st].items()}
        so = u(o, "emit", m)
        ss = u(s, "emit", v)
        cons_s = (wire_add(u(s, "wire", v)) * k_w + issue_mis(u(s, "rle1", v)) + 0.60 + issue_mis(ss) * k_cost) * v
        cons_o = (20.42 + 4.0 + 29.2 + 31.5) / (M_X1 / 1e6) * m
        spread.append(dict(sset=key[0], id=key[1], m=m, V=v, V_over_m=v / m, spi_over_open_consumer=cons_s / cons_o))
    out["spread"] = spread
    json.dump(out, open(f"{ROOT}/out/price.json", "w"), indent=1)

    # ------------------------------------------------------------ print
    c = out["chase"]
    print(f"chase: Open additive {c['open_additive_ns']:.3f} ns/hop (MODEL 1.10 -> additive over-prices x{c['open_additive_ns']/1.10:.2f});"
          f" SPI additive {c['spi_additive_ns']:.3f}; SPI issue+mis {c['spi_issue_mis_ns']:.3f}; SPI Open-ratio {c['spi_open_ratio_ns']:.3f};"
          f" used {c['hop']} ns -> {fmt(c['ms'])}")
    w = out["wire"]
    print(f"wire: Open additive {w['open_additive_ms']:.2f} ms x1 vs measured 20.42 (k {w['k_wire']:.3f}); SPI ns/row {fmtn(w['ns_per_row'])}"
          f" -> {fmt(w['ms'])}; Ir/piece {w['ir_per_piece']:.1f}")
    print(f"rle1 scan+edit: ns/visit {fmtn(out['rle1']['ns_per_visit'])} -> {fmt(out['rle1']['ms'])}")
    print(f"tape: page ratio {out['tape']['page_ratio']:.3f} -> {fmt(out['tape']['ms'])}")
    s = out["spell"]
    print(f"spell: Open issue+mis {s['open_issue_mis_ms']:.2f} ms x1 (cost map 31.5, k {s['k_cost']:.3f}; PMU 14.8, k {s['k_pmu']:.3f});"
          f" SPI issue+mis {s['spi_issue_mis_ms']:.2f} -> cost {s['spi_cost_basis']:.2f} / pmu {s['spi_pmu_basis']:.2f}")
    print(f"  random dictionary lines/blk Open D1 {s['open_random_lines_per_blk']['D1']:.0f} LL {s['open_random_lines_per_blk']['LL']:.0f};"
          f" SPI D1 {s['spi_random_lines_per_blk']['D1']:.0f} LL {s['spi_random_lines_per_blk']['LL']:.0f};"
          f" tape lines/blk Open D1 {s['open_tape_lines_per_blk']['D1']:.0f} LL {s['open_tape_lines_per_blk']['LL']:.0f}"
          f" SPI D1 {s['spi_tape_lines_per_blk']['D1']:.0f} LL {s['spi_tape_lines_per_blk']['LL']:.0f}")
    print(f"  random-miss term Open {s['mem_open_ms']:.2f} SPI {s['mem_spi_ms']:.2f} delta {s['dmem_ms']:+.2f} ms x1;"
          f" cold finish extra random lines x1 {s['cold_extra_random_lines_x1']/1e6:.3f} M -> {s['dmem_cold_ms']:.2f} ms; band {fmt(s['dmem_band'])}")
    for basis, r in out["totals"].items():
        print(f"[{basis}] spelling {r['spelling_ms']:.2f}; consumer {fmt(r['consumer'])}; removed {fmt(r['removed'])};"
              f" ceiling {fmt(r['ceiling'])}; budget all-in {fmt(r['budget_all_in'])}; cells+trie+dict {fmt(r['budget_cells_trie_dict'])};"
              f" composition removed {fmt(r['composition_removed'])} induction budget {fmt(r['composition_induction_budget'])}")
    d = out["dev"]
    for basis, r in d["per_basis"].items():
        print(f"DEV [{basis}] V/m {d['V_over_m']:.4f} pieces/V {d['pieces_over_V']:.4f}: SPI consumer {r['spi_consumer_ns_per_open_visit']:.3f} ns/Open visit"
              f" vs Open removed consumer {r['open_consumer_removed_ns_per_open_visit']:.3f} -> net {r['consumer_net_ns_per_open_visit']:.3f};"
              f" parts {json.dumps({k: round(v, 3) for k, v in r['parts'].items()})}")
    xs = [x["spi_over_open_consumer"] for x in spread if x["sset"] == "x1"]
    ds = [x["spi_over_open_consumer"] for x in spread if x["sset"] == "distinct"]
    print(f"spread SPI/Open consumer (cost basis, issue-level) x1 min {min(xs):.3f} median {sorted(xs)[len(xs)//2]:.3f} max {max(xs):.3f};"
          f" distinct {[round(x, 3) for x in ds]}")


def fmt(d):
    return f"{d['c']:.2f} [{d['lo']:.2f}, {d['hi']:.2f}]"


def fmtn(d):
    return f"{d['c']:.3f} [{d['lo']:.3f}, {d['hi']:.3f}]"


if __name__ == "__main__" and "--composition" not in sys.argv:
    sys.exit(main())


def composition():
    """COMPOSITION variant floor from out/compose-x1.txt (tools/compose_census.py): the induction walks one
    representative per SPI piece through Open's words (Psi_R). Floor prices: Open's own wired chase hop 1.10 ns
    (requires Open's links, i.e. wiring kept) or the K-T16 gather-free lookup floor 2.0 ns (no links), plus two
    rank conversions per piece at the K-T16 floor (start and end X rows lie inside Open words for 97% of X)."""
    tot = None
    for line in open(f"{ROOT}/out/compose-x1.txt"):
        if line.startswith("TOTAL"):
            tot = eval(line.split(" ", 1)[1])
    walk_per_piece = tot["piece_walk"] / tot["pieces"]
    steps_x1 = walk_per_piece * P_X1
    rank = P_X1 * 2 * 2.0 / 1e6
    p = json.load(open(f"{ROOT}/out/price.json"))
    res = {}
    for basis in ("pmu", "cost"):
        t = p["totals"][basis]
        spell = 14.8 if basis == "pmu" else 31.5
        cons = t["consumer"]["c"]
        keep_wiring = dict(removed=4.0 + 29.2 + spell, induction_floor=steps_x1 * 1.10 / 1e6 + rank)
        keep_wiring["net_ceiling"] = keep_wiring["removed"] - cons - keep_wiring["induction_floor"]
        no_links = dict(removed=20.42 + 4.0 + 29.2 + spell, induction_floor=steps_x1 * 2.0 / 1e6 + rank)
        no_links["net_ceiling"] = no_links["removed"] - cons - no_links["induction_floor"]
        res[basis] = dict(keep_wiring=keep_wiring, no_links=no_links)
    out = dict(XinR=tot["XinR"] / tot["V"], walk_per_piece=walk_per_piece, steps_x1=steps_x1, steps_over_m=steps_x1 / M_X1,
               rank_ms=rank, bases=res)
    p["composition"] = out
    json.dump(p, open(f"{ROOT}/out/price.json", "w"), indent=1)
    print(f"composition: X in R {out['XinR']:.4f}; Open steps per piece walk {walk_per_piece:.2f}; steps x1 {steps_x1/1e6:.2f} M"
          f" ({out['steps_over_m']:.3f} m); rank conversions {rank:.2f} ms")
    for basis, r in res.items():
        for k, v in r.items():
            print(f"  [{basis}] {k}: removed {v['removed']:.2f}, induction floor {v['induction_floor']:.2f}, net ceiling {v['net_ceiling']:+.2f}")


if __name__ == "__main__" and "--composition" in sys.argv:
    composition()
