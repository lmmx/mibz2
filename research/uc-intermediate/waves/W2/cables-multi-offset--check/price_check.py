#!/usr/bin/env python3
"""Checker's re-pricing of the cable bodies (waves/W2/cables-multi-offset.md s4) from the checker's own counts
(cmo-check -> agg_check.py tot.json), MODEL.md frozen prices, the W1 TBC event prices the inventor reused, and the
checker's additions U1-U4 (uncharged costs found in the check). Units: x1 ms (DEV/HELD-distinct: x1-eq by m).

Each price is (central, favourable-to-the-body, unfavourable). Net [lo, hi] = [all unfavourable, all favourable].
  net = removed - U3 - 1.3 x (constructor + bookkeeping incl. U1, U2) - U4          (tau = 0 unless stated)
  inventor convention ("inv") = the same counts without U1-U4 (reproduces the inventor's sheet).
Usage: python3 price_check.py TOT.json [label]
"""
import json
import sys

M_X1 = 26_567_581
CHASE_X1 = 29.2
NS_PER_CYC = 0.205        # MODEL s2: 2.98 cycles = 0.61 ns, 46.8 cycles = 9.6 ns
MARGIN = 1.3

T = json.load(open(sys.argv[1]))
label = sys.argv[2] if len(sys.argv) > 2 else "x1"
SM = M_X1 / T["m"]
V = T["var"]
BASE = T["base_rounds"]

P = dict(
    credit=(1.956, 2.386, 1.71),          # removed visit, wiring kept (MODEL Corrections)
    credit_rev_r1=(1.04, 1.32, 0.98),     # R1 reversed visit: chase (+ tape record share in the favourable end)
    k1=(0.05, 0.035, 0.13),               # twin bits in the wiring fill, per m-row (W1 K1)
    zf=(0.045, 0.045, 0.09),              # walked-bitmap zero fill per byte (m/8 B)
    off=(0.30, 0.20, 0.50),               # emit offset table, per 32 codes
    probe=(4.7, 1.0, 9.1),
    reg=(2.1, 1.8, 5.3),                  # record + flag RMW (W1)
    u1=(3.65, 0.0, 3.65),                 # U1: walker-side registration branch (rare, data-dependent)
    cch=(6.0, 5.0, 9.0),                  # copier: flag mispredict + record probe + lane resume (W1)
    cem=(14.6, 10.6, 22.6),               # emitter: escape + source offset resolution + wild-copy issue (W1)
    rev=(4.45, 4.45, 4.45),               # reversed: remote tape page read
    mark=(1.33, 0.0, 4.45),               # R2 MARK
    u2=(3.65, 1.8, 5.0),                  # U2: second emitter escape on a reversed event (R1 and R2)
    lextra=(1, 0, 2),                     # partial source line per event
)
LINE = [(0.0, 0.0, 0.0), (0.665, 0.0, 0.665), (1.33, 0.665, 1.33), (4.45, 1.33, 20.0)]   # by source distance class


def ms(c, ns):
    return c * ns / 1e6


def body(key, design="R2", tau=0.0, probe_free=False, extras=True):
    a = V[key]
    ev, sk = a["events"] * SM, a["skip"] * SM
    rev_ev, rev_sk = a["rev_ev"] * SM, a["rev_skip"] * SM
    regs = a["regs"] * SM
    probes = (a["probes_ok"] + a["probes_fail"]) * SM
    walked = a["walked"] * SM
    q = a["rounds"] / BASE
    rev_b = a["rev_bytes"] / max(a["bytes"], 1)
    out = []
    for k in range(3):
        if design == "R2":
            val = ms(sk, P["credit"][k])
        else:
            val = ms(sk - rev_sk, P["credit"][k]) + ms(rev_sk, P["credit_rev_r1"][k])
        cons = ms(M_X1, P["k1"][k]) + ms(M_X1 / 8, P["zf"][k])
        off = ms(M_X1 / 32, P["off"][k])
        prb = 0.0 if probe_free else ms(probes, P["probe"][k])
        reg = ms(regs, P["reg"][k])
        cch = ms(ev, P["cch"][k])
        lines = sum((a["dist_bytes"][c] / 64 + a["dist_ev"][c] * P["lextra"][k]) * LINE[c][k] for c in range(4)) * SM
        if design == "R2":
            cem = ms(ev, P["cem"][k]) + lines / 1e6
            rvr = ms(rev_ev, P["rev"][k] + P["mark"][k])
        else:
            cem = ms(ev - rev_ev, P["cem"][k]) + lines * (1 - rev_b) / 1e6
            rvr = ms(rev_ev, P["rev"][k])
        trk = ms(walked, tau)
        book = off + prb + reg + cch + cem + rvr + trk
        inv = val - MARGIN * (cons + book)
        u1 = ms(regs, P["u1"][k])
        u2 = ms(rev_ev, P["u2"][k])
        # U3: chase credit at 1.10 ns a copied visit against the measured round (tick) saving; the copy tick's own
        # turn is allowed in the central (it is the copier's 'lane resume' inside cch), not in the unfavourable end
        turn = (1 - q) * CHASE_X1
        u3_c = max(0.0, ms(sk - ev, 1.10) - turn)
        u3_u = max(0.0, ms(sk, 1.10) - turn)
        u3 = (u3_c, 0.0, u3_u)[k]
        # U4: added structures beside a working set already over the 2 MiB share: lines x 2 traversals x 3 cycles
        lines_ws = (3 * M_X1 / 8 + regs * 16) / 64
        u4 = (1.0, 0.0, 2.0)[k] * lines_ws * 2 * 3 * NS_PER_CYC / 1e6
        net = val - u3 - MARGIN * (cons + book + u1 + u2) - u4 if extras else inv
        out.append(dict(val=val, cons=cons, off=off, prb=prb, reg=reg, cch=cch, cem=cem, rvr=rvr, trk=trk, u1=u1,
                        u2=u2, u3=u3, u4=u4, inv=inv, net=net, book=book))
    return dict(ev=ev, sk=sk, rev=rev_ev / max(ev, 1), q=q, regs=regs, probes=probes, p=out)


def f3(r, f="net"):
    return f"{r['p'][0][f]:6.2f} [{r['p'][2][f]:7.2f}, {r['p'][1][f]:6.2f}]"


print(f"{label}: {T['blocks']} blocks, m {T['m']:,}, n {T['n']:,}; x1 scale by m x{SM:.4f}; base rounds {BASE}")
print("net = removed - U3 - 1.3 x (constructor + bookkeeping + U1 + U2) - U4; inv = inventor convention (no U1-U4)\n")
keys = [k for k in V if k.startswith("lanes_")]


def thkey(k):
    p = k.split("_")
    return (p[1], int(p[2]))


keys.sort(key=lambda k: (k.split("_")[1][:2], thkey(k)[0], thkey(k)[1]))
best = {}
for tau in (0.0, 0.30):
    for design in ("R2", "R1"):
        print(f"=== tau {tau:.2f}, design {design} ===")
        for k in keys:
            r = body(k, design, tau)
            c = r["p"][0]
            print(f" {k:15s} skip {r['sk'] / M_X1:.4f} m ev {r['ev'] / 1e3:6.1f}K rev {r['rev']:.3f} q {r['q']:.4f} | removed {c['val']:5.2f} "
                  f"cons {c['cons']:.2f} prb {c['prb']:5.2f} reg {c['reg']:.2f} chase {c['cch']:.2f} emit {c['cem']:.2f} rev {c['rvr']:.2f} "
                  f"off {c['off']:.2f} trk {c['trk']:.2f} | U1 {c['u1']:.2f} U2 {c['u2']:.2f} U3 {c['u3']:.2f} U4 {c['u4']:.2f} | "
                  f"inv {c['inv']:6.2f} NET {f3(r)}")
            kb = (tau, k)
            if kb not in best or c["net"] > best[kb][0]:
                best[kb] = (c["net"], design, r)
        print()

print("=== best design per variant (central NET, tau 0) ===")
for (tau, k), (n, d, r) in sorted(best.items()):
    if tau == 0.0:
        print(f" {k:15s} {d}: NET {f3(r)}  inv {r['p'][0]['inv']:6.2f}  probes-free NET {body(k, d, 0.0, True)['p'][0]['net']:6.2f}")

print("\n=== break-even all-in event price at tau 0, R2, SO lanes (central credit, 1.3x margin, U3/U4 central) ===")
print(" E* = (removed - U3 - U4 - 9.80 - 1.3 x (K1 + zero fill + offset table)) / (1.3 x events)")
for k in keys:
    if not k.startswith("lanes_so"):
        continue
    r = body(k, "R2", 0.0)
    c = r["p"][0]
    fixed = MARGIN * (c["cons"] + c["off"])
    be = (c["val"] - c["u3"] - c["u4"] - 9.80 - fixed) / MARGIN * 1e6 / r["ev"]
    a = V[k]
    l0 = sum(a["dist_bytes"][q] / 64 * LINE[q][0] for q in range(4)) / max(a["events"], 1)
    regs_ev = a["regs"] / max(a["events"], 1)
    floor3 = 3.65 * (1 + regs_ev) + 3.65 + 3.65 * r["rev"]      # copier flag + walker registration(s) + escape + R2 second escape
    floor = floor3 + 0.6 + l0
    print(f" {k:15s} E* {be:5.2f} ns/event | branch floor {floor3:5.2f} (+ record 0.6 + source lines {l0:4.2f} = {floor:5.2f}) "
          f"-> margin {be - floor:+6.2f}")

print("\n=== decomposition for the inventor's three bodies (central, tau 0) ===")
for k, d, name in (("lanes_so_32", "R2", "TBC-L32"), ("lanes_mo32_28", "R2", "MOC-32"), ("lanes_mo16_16", "R2", "MOC-16"),
                   ("lanes_mo4_8", "R1", "MOC-4"), ("lanes_so_8", "R1", "TBC-L8")):
    if k not in V:
        continue
    r = body(k, d, 0.0)
    c = r["p"][0]
    print(f" {name:8s} ({k}, {d}): removed {c['val']:.2f}; constructor {c['cons']:.2f}; consumer delta (inv) {c['book']:.2f}; "
          f"U1 {c['u1']:.2f} U2 {c['u2']:.2f} U3 {c['u3']:.2f} U4 {c['u4']:.2f}; inv {c['inv']:.2f}; NET {f3(r)}")
