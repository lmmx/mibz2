#!/usr/bin/env python3
"""Price co-travel cable bodies in Open's frame (single-offset TBC and multi-offset MOC) in x1 ms, MODEL.md
s2-s4 prices plus the W1 TBC event prices (waves/W1/text-order-reconstruction.md s7), from the exact lane
simulation counts of mo-census (out/<set>.tot.json, code-equality mode "c_").

Every term is (central, favourable, unfavourable); net [lo, hi] = [all unfavourable, all favourable].
Constructor first: K1 twin bitmap (m bits, written in the wiring fill) plus the walked bitmap's zero fill. Bookkeeping margin 1.3x on ALL added work, K1 included (MODEL s3.2 as the
W1 ranker applied it); the W1 convention (K1 outside the margin) is printed alongside.
Removed-visit credit 1.956 ns (wiring kept; MODEL Corrections), lo 1.71 (chase + short spell), hi 2.386
(the optimistic 2.6 less wire_row 0.214).
Usage: python3 price.py out/train.tot.json [x1|dev]
"""
import json
import sys

M_X1 = 26_567_581          # sum of m over the 233 Open blocks (census/out/base-x1-all.tsv)
N_X1 = 209_697_662
CHASE_X1 = 29.2            # MODEL s1 chase stage (12-lane, derived)

T = json.load(open(sys.argv[1]))
regime = sys.argv[2] if len(sys.argv) > 2 else "x1"
M_SET, N_SET = T["m"], T["n"]
SM = M_X1 / M_SET          # visit / event scaling to x1 (by m); DEV blocks: "x1-eq by m"
SN = N_X1 / N_SET          # alternative scaling by n (bytes) for the distinct regime
TH = T["th"]
tot = T["tot"]
BASEQ = T["base_quanta"]

credit_fwd = (1.956, 2.386, 1.71)
credit_rev_chase = (1.04, 1.10, 0.98)
p_tw = (0.05, 0.035, 0.13)          # K1 per m-row (in-band compare in the wiring fill; hi = separate pass)
p_wz = (0.045, 0.045, 0.09)         # walked bitmap zero fill per byte (m/8 B a block; pass1_out_zero_byte 0.045 ns/B)
tau_set = {"tau0": (0.0, 0.0, 0.0), "tau.30": (0.30, 0.12, 0.60)}
p_probe = (4.7, 1.0, 9.1)           # data-dependent probe: 3.65 mispredict + near-line link load + ~8 uops
p_reg = (2.1, 1.8, 5.3)             # 16 B record + flag RMW in the target-start link's spare bit
p_cchase = (6.0, 5.0, 9.0)          # in-loop flag: mispredict + record probe + lane resume latency
p_csent = (5.0, 4.0, 9.0)           # sentinel flag: quantum-end mispredict + record probe (turns via quanta)
p_cemit = (14.6, 10.6, 22.6)        # COPY escape + source offset resolution + wild-copy issue
p_revread = (4.45, 4.45, 4.45)      # reversed copy: remote page read of the walker's codes
p_mark = (1.33, 0.0, 4.45)          # role flip: MARK store into the walker's page
p_off = (0.30, 0.20, 0.50)          # emit offset table, one u32 per 32 codes
LINE = [(0.0, 0.0, 0.0), (0.665, 0.665, 0.665), (1.33, 1.33, 1.33), (4.45, 4.45, 20.0)]  # by source distance
LEXTRA = (1, 0, 2)
MARGIN = 1.3


def ms(count, ns):
    return count * ns / 1e6


def body(key, ti, tau, rev_design="R1", sentinel=False, probe_free=False):
    a = tot[key][ti]
    ev = a["events"] * SM
    sk = a["skip"] * SM
    rev_ev = a["rev_events"] * SM
    rev_sk = a["rev_skip"] * SM
    fwd_ev, fwd_sk = ev - rev_ev, sk - rev_sk
    probes = (a["probes_ok"] + a["probes_fail"]) * SM
    regs = a["regs"] * SM
    walked = a["walked"] * SM
    rev_b = a["rev_bytes"] / max(a["bytes"], 1)
    out = {}
    for k in range(3):
        # removed
        if sentinel:
            q = a["quanta"] / BASEQ
            chase_saved = (1 - q) * CHASE_X1
            spell = credit_fwd[k] - 1.10
            val = chase_saved + ms(fwd_sk, spell) + (ms(rev_sk, spell) if rev_design == "R2" else 0.0)
        else:
            vr = credit_fwd[k] if rev_design == "R2" else credit_rev_chase[k]
            val = ms(fwd_sk, credit_fwd[k]) + ms(rev_sk, vr)
        # constructor
        k1 = ms(M_X1, p_tw[k]) + ms(M_X1 / 8, p_wz[k])
        # consumer delta
        trk = ms(walked, tau[k])
        prb = 0.0 if probe_free else ms(probes, p_probe[k])
        reg = ms(regs, p_reg[k])
        cch = ms(ev, (p_csent if sentinel else p_cchase)[k])
        lines = sum((a["dist_bytes"][c] / 64 + a["dist_ev"][c] * LEXTRA[k]) * LINE[c][k] for c in range(4)) * SM
        n_memcpy_ev = ev if rev_design == "R2" else fwd_ev
        src = ms(lines * (1.0 if rev_design == "R2" else 1 - rev_b), 1.0)
        cem = ms(n_memcpy_ev, p_cemit[k]) + src
        rvr = ms(rev_ev, p_revread[k] + (p_mark[k] if rev_design == "R2" else 0.0))
        off = ms(M_X1 / 32, p_off[k])
        book = trk + prb + reg + cch + cem + rvr + off
        out[k] = dict(val=val, k1=k1, trk=trk, prb=prb, reg=reg, cch=cch, cem=cem, rvr=rvr, off=off, book=book,
                      net=val - MARGIN * (k1 + book), net_w1=val - k1 - MARGIN * book, net_1x=val - k1 - book)
    return dict(ev=ev, sk=sk, rev=rev_ev / max(ev, 1), probes=probes, regs=regs, walked=walked, p=out)


def fmt(r, f="net"):
    return f"{r['p'][0][f]:7.2f} [{r['p'][2][f]:7.2f}, {r['p'][1][f]:6.2f}]"


print(f"regime {regime}: blocks {T['blocks']}, m {M_SET:,}, n {N_SET:,}; scaled to x1 by m (x{SM:.4f})"
      + ("" if regime == "x1" else f"; by n the factor is x{SN:.4f} (multiply nets by {SN / SM:.3f})"))
print("units: ms x1 (x1-eq by m for DEV). net = removed - 1.3 x (K1 + bookkeeping); [lo, hi]\n")

families = [("c_lanes_so", "TBC single offset (lanes)")] + \
    [(f"c_lanes_mo{h}", f"MOC multi-offset, probe at h >= {h} (lanes)") for h in (1, 2, 4, 8, 16, 32)]
best = {}
for tname, tau in tau_set.items():
    for rd in ("R1", "R2"):
        print(f"=== {tname}, reversed design {rd} ({'chase-only credit' if rd == 'R1' else 'role flip: later region memcpy'}) ===")
        for key, nm in families:
            if key not in tot:
                continue
            print(f" {nm}")
            for ti, th in enumerate(TH):
                if th == 1:
                    continue
                r = body(key, ti, tau, rd)
                c = r["p"][0]
                print(f"  th {th:>2}: skip {r['sk'] / M_X1:.4f} m ev {r['ev'] / 1e3:7.1f}K rev {r['rev']:.3f} "
                      f"probes {r['probes'] / 1e3:7.1f}K | removed {c['val']:6.2f} K1 {c['k1']:.2f} trk {c['trk']:5.2f} "
                      f"prb {c['prb']:5.2f} reg {c['reg']:.2f} chase {c['cch']:.2f} emit {c['cem']:5.2f} rev {c['rvr']:.2f} "
                      f"off {c['off']:.2f} | NET {fmt(r)}  (W1 conv {c['net_w1']:6.2f}; 1.0x {c['net_1x']:6.2f})")
                kb = (tname, key)
                if kb not in best or c["net"] > best[kb][1]["p"][0]["net"]:
                    best[kb] = ((th, rd), r)
        print()

print("=== best per family (central net, 1.3x margin incl. K1) ===")
for (tname, key), ((th, rd), r) in sorted(best.items()):
    print(f" {tname:6s} {key:14s} th {th:>2} {rd}: NET {fmt(r)}  removed {r['p'][0]['val']:.2f}  "
          f"skip {r['sk'] / M_X1:.4f} m  events {r['ev'] / 1e3:.1f}K x1")

print("\n=== sentinel flag design (no per-hop flag test; chase saving from measured quanta) ===")
for key in ("c_lanes_so_sent", "c_lanes_mo4_sent"):
    if key not in tot:
        continue
    for ti, th in enumerate(TH):
        if th in (1, 2):
            continue
        r = body(key, ti, tau_set["tau0"], "R1", sentinel=True)
        a = tot[key][ti]
        ins = tot[key.replace("_sent", "")][ti]
        print(f" {key:16s} th {th:>2}: quanta {a['quanta'] / BASEQ:.4f} of baseline (in-loop {ins['quanta'] / BASEQ:.4f}); "
              f"wait turns/event {a['wasted_wait'] / max(a['events'], 1):.1f}; NET tau0 {fmt(r)}")

print("\n=== MO's marginal value over SO at equal theta, tau = 0, R1 (probes priced / free) ===")
for h in (2, 4, 8, 16):
    key = f"c_lanes_mo{h}"
    if key not in tot:
        continue
    for ti, th in enumerate(TH):
        if th not in (4, 8, 16):
            continue
        so = body("c_lanes_so", ti, tau_set["tau0"])
        mo = body(key, ti, tau_set["tau0"])
        mof = body(key, ti, tau_set["tau0"], probe_free=True)
        dv = mo["p"][0]["val"] - so["p"][0]["val"]
        print(f" hp {h:>2} th {th:>2}: d skip {(mo['sk'] - so['sk']) / M_X1:+.4f} m, d events {(mo['ev'] - so['ev']) / 1e3:+.1f}K, "
              f"d removed {dv:+.2f}; d net {mo['p'][0]['net'] - so['p'][0]['net']:+.2f} (probes free: "
              f"{mof['p'][0]['net'] - so['p'][0]['net']:+.2f})")

print("\n=== ceilings (text-order oracle counts, zero bookkeeping, all forward) ===")
for key in ("c_text_so", "c_text_mo", "c_text_mof"):
    if key not in tot:
        continue
    a = tot[key][0]
    sk = a["skip"] * SM
    print(f" {key:11s} theta 1: skip {a['skip'] / M_SET:.4f} m -> x 2.6 ns {ms(sk, 2.6):.1f} ms; x 1.956 {ms(sk, 1.956):.1f}; "
          f"= {ms(sk, 2.6) / 130.1:.1%}-{ms(sk, 2.6) / 108.8:.1%} of the gap at 2.6")
    for ti, th in enumerate(TH):
        if th == 8:
            b8 = tot[key][ti]
            print(f"   theta 8: skip {b8['skip'] / M_SET:.4f} m, events {b8['events'] * SM / 1e3:.1f}K x1")

print("\n=== break-even all-in event price for the 9.80 bar at tau = 0 (TBC, lanes counts, central credit) ===")
print(" event price = registrations + chase-side flag/record/resume + emit escape/offset/memcpy + source lines + reversed")
for rd in ("R1", "R2"):
    for ti, th in enumerate(TH):
        if th == 1 or "c_lanes_so" not in tot:
            continue
        r = body("c_lanes_so", ti, tau_set["tau0"], rd)
        c = r["p"][0]
        fixed = MARGIN * (c["k1"] + c["off"])
        ev_ms = c["book"] - c["off"] - c["trk"] - c["prb"]
        allin = ev_ms * 1e6 / r["ev"]
        be = (c["val"] - 9.80 - fixed) / MARGIN * 1e6 / r["ev"]
        print(f" {rd} th {th:>3}: removed {c['val']:6.2f}, events {r['ev'] / 1e3:7.1f}K x1, priced all-in {allin:5.1f} ns/event; "
              f"break-even {be:6.1f} ns/event (zero-event ceiling {c['val'] - fixed:6.2f})")
print(" floor of one event: copier flag mispredict 3.65 + emitter COPY escape 3.65 + record write and read 0.6 (L1)"
      " .. 2.66 (L2) = 7.9-10.0 ns, plus source lines (central, by distance class):")
for ti, th in enumerate(TH):
    if th == 1 or "c_lanes_so" not in tot:
        continue
    a = tot["c_lanes_so"][ti]
    l0 = sum(a["dist_bytes"][c] / 64 * LINE[c][0] for c in range(4)) / max(a["events"], 1)
    print(f"   th {th:>3}: source lines {l0:4.2f} ns/event (no partial-line extra) -> floor {7.9 + l0:5.2f}-{10.0 + l0:5.2f} ns/event")

print("\n=== floor-event sensitivity, tau = 0, R2 (every event at its floor 7.9 ns + source lines; MARK 1.33 on reversed;"
      " K1 + zero fill + offset table at central; 1.3x margin) ===")
for key in ("c_lanes_so", "c_lanes_mo16", "c_lanes_mo32"):
    if key not in tot:
        continue
    for ti, th in enumerate(TH):
        if th == 1:
            continue
        a = tot[key][ti]
        r = body(key, ti, tau_set["tau0"], "R2")
        c = r["p"][0]
        l0 = sum(a["dist_bytes"][q] / 64 * LINE[q][0] for q in range(4)) / max(a["events"], 1)
        rev = a["rev_events"] / max(a["events"], 1)
        ev_ns = 7.9 + l0 + 1.33 * rev
        prb = c["prb"]
        add = c["k1"] + c["off"] + ms(r["ev"], ev_ns) + prb
        net = c["val"] - MARGIN * add
        need = (9.80 + MARGIN * add) / (r["sk"] / 1e6)
        print(f" {key:13s} th {th:>3}: floor event {ev_ns:5.2f} ns, probes {prb:5.2f} ms -> NET {net:6.2f}; "
              f"credit needed for 9.80: {need:5.3f} ns a removed visit (central 1.956, hi 2.386)")

print("\n=== probe price sensitivity, tau = 0 (SO's break handling is inside tau, so at tau = 0 a probe's incremental"
      " price is its near-line load + compare + 5% failure mispredicts, ~1.0 ns; also probes free) ===")
for pp_name, pp in (("probe 4.7 (frozen central)", None), ("probe 1.0 (incremental)", 1.0), ("probes free", 0.0)):
    bb = None
    for key, nm in families:
        if key not in tot:
            continue
        for ti, th in enumerate(TH):
            if th == 1:
                continue
            for rd in ("R1", "R2"):
                r = body(key, ti, tau_set["tau0"], rd)
                c = r["p"][0]
                net = c["net"] if pp is None else c["net"] + MARGIN * (c["prb"] - ms(r["probes"], pp))
                if bb is None or net > bb[0]:
                    bb = (net, key, th, rd)
    print(f" {pp_name:28s}: best central NET {bb[0]:6.2f} ({bb[1]}, th {bb[2]}, {bb[3]})")

print("\n=== removed-visit credit needed for the 9.80 bar at the frozen event prices, tau = 0, central (vs 1.956) ===")
for key, nm in families:
    if key not in tot:
        continue
    bb = None
    for ti, th in enumerate(TH):
        if th == 1:
            continue
        for rd in ("R1", "R2"):
            r = body(key, ti, tau_set["tau0"], rd)
            c = r["p"][0]
            cost = MARGIN * (c["k1"] + c["book"])
            # R2 credits every skipped visit at the forward credit; R1 credits reversed visits at the chase share only
            fwd = r["sk"] if rd == "R2" else r["sk"] * (1 - tot[key][ti]["rev_skip"] / max(tot[key][ti]["skip"], 1))
            rest = c["val"] - ms(fwd, credit_fwd[0])
            need = (9.80 + cost - rest) / (fwd / 1e6)
            if bb is None or need < bb[0]:
                bb = (need, th, rd, c["net"])
    print(f" {nm:44s}: {bb[0]:.3f} ns a removed visit (th {bb[1]}, {bb[2]}; net at 1.956 {bb[3]:.2f})")
