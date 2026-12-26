"""Price the retained-set frontier (x1 ms, MODEL.md frozen prices + W1 consumer terms; CONSTRUCTOR FIRST).

Input: JSONL from frontier.py (one line per block x family; every block must also carry the 'open' family, which
sets the x1 scale = 26,567,581 Open visits / pooled Open V of the blocks read).

For a family X (full replacement of Open's lane: arena, eliminate, seal, wiring, tape/edited_length, chase,
per-event spelling; removed 127.12 [106.22, 131.32], MODEL s1 + W1 interval-maps s4):

  consumer(X) = wiring + chase + tape + spelling
     wiring  = min( self-iota:  V*0.214 + p_self*8.65            (Q' = id; W1 SPI form)
                    Open-style: V*0.501 + p_G*KB*8.65 )          (per-row store 0.214 + cold-link stall 7.63/26.57
                                                                   M = 0.287 a row; KB = Open bands / Open p_G)
     chase   = V * hop(links KiB/blk)   0.85 [0.65,1.10] <= 256 KiB; 1.10 [0.98,1.20] <= 512; 1.20 [1.10,1.40] above
     tape    = 4.0 [3, 5] * V/m
     spell   = visits <=16 B *0.61, 17-32 *0.79, 33-64 *1.03, >64 *9.6   (lo .48/.66/.90/8.6, hi .61/1.29/1.53/14.11)
  fixed(X) = row->run index 8.6 [5,12] + piece sort P*3.5 [2.85,4.1] + piece seal P*13.0 [8.65,13.0]
             (P = p_self for the self-iota form, p_G*KB for the Open-style form)
  budget B(X) = removed - consumer - fixed - 9.80 (the bar)
  chargeable events E_ch = E_fwd - E_fwd_lit (literal finals at step 0 come from the front's queue order and the
             literal-band merge, as in Open; their bands are charged in P)
  c*_allin  = B / E_ch               all-in price per event (cells + trie + dictionary) at which net = 9.80
  c*_dictW1 = (B - nodes*1.0 - Lam*1.1) / E_ch      (W1 B1 trie-append and trie-walk dictionary prices)
  c*_lb     = B / max(r, nodes_fwd)  an ideal forward constructor at the I2/trie floor
  consumer +-30%: c*_allin with B -/+ 0.3*consumer
  net(c) = B + 9.80 - E_ch*c   (central), for c in the angle grid

Composition (comp:<chars>): keeps Open's arena+eliminate+seal; removed = wiring 20.42 + tape 4 + chase 29.2 +
  per-event spelling 31.5 = 85.12 [67.42, 86.12]; fixed = sort + seal of X pieces (no index); E = E_comp (forward
  induction cells at R' level); c*_allin and c*_dictW1 as above (the X dictionary is still needed).

usage: python3 price.py out/X.jsonl [more.jsonl ...]     (prints the table; writes <first>.price.json)
"""
import json
import sys
from collections import defaultdict

M_X1 = 26_567_581
OPEN_BANDS_X1 = 827_858
REMOVED = (127.12, 106.22, 131.32)
REMOVED_COMP = (85.12, 67.42, 86.12)
BAR = 9.80
GRID = (0.5, 1.0, 1.5, 2.0, 2.85, 3.5)


def hop(kib):
    if kib <= 256:
        return (0.85, 0.65, 1.10)
    if kib <= 512:
        return (1.10, 0.98, 1.20)
    return (1.20, 1.10, 1.40)


def load(paths):
    rows = [json.loads(l) for p in paths for l in open(p) if l.strip()]
    fam = defaultdict(lambda: defaultdict(float))
    blocks = defaultdict(set)
    for r in rows:
        f = fam[r["fam"]]
        for k, v in r.items():
            if isinstance(v, (int, float)) and k not in ("id", "sec"):
                f[k] += v
        blocks[r["fam"]].add(r["id"])
    return fam, blocks


def price_family(name, F, scale, nb, kb, m_tr):
    x = lambda k: F.get(k, 0.0) * scale / 1e6          # millions x1
    V = x("V")
    links = F["V"] / nb * 4 / 1024
    w_self = (V * 0.214 + x("p_self") * 8.65, V * 0.185 + x("p_self") * 7.5, V * 0.214 + x("p_self") * 9.22)
    PG = x("p_G") * kb
    w_G = (V * 0.501 + PG * 8.65, V * 0.40 + PG * 7.5, V * 0.60 + PG * 9.22)
    if w_self[0] <= w_G[0]:
        wiring, P, form = w_self, x("p_self"), "self"
    else:
        wiring, P, form = w_G, PG, "G"
    h = hop(links)
    chase = (V * h[0], V * h[1], V * h[2])
    vm = F["V"] / m_tr
    tape = (4.0 * vm, 3.0 * vm, 5.0 * vm)
    a, b_, c_, d = x("vis_le16"), x("vis_le32"), x("vis_le64"), x("vis_gt64")
    spell = (a * .61 + b_ * .79 + c_ * 1.03 + d * 9.6, a * .48 + b_ * .66 + c_ * .90 + d * 8.6,
             a * .61 + b_ * 1.29 + c_ * 1.53 + d * 14.11)
    cons = tuple(wiring[i] + chase[i] + tape[i] + spell[i] for i in range(3))
    comp = name.startswith("comp:")
    idx = (0.0, 0.0, 0.0) if comp else (8.6, 5.0, 12.0)
    sort = (P * 3.5, P * 2.85, P * 4.1)
    seal = (P * 13.0, P * 8.65, P * 13.0)
    fixed = tuple(idx[i] + sort[i] + seal[i] for i in range(3))
    rem = REMOVED_COMP if comp else REMOVED
    Bc = rem[0] - cons[0] - fixed[0] - BAR
    B_lo = rem[1] - cons[2] - fixed[2] - BAR
    B_hi = rem[2] - cons[1] - fixed[1] - BAR
    E = x("E_comp") if comp else x("E_fwd") - x("E_fwd_lit")
    dictW1 = x("nodes_fwd") * 1.0 + x("Lam") * 1.1
    elb = max(x("r"), x("nodes_fwd"))
    out = dict(
        fam=name, blocks=nb, form=form,
        V_m=F["V"] / m_tr, V_x1=V, p_self_m=F["p_self"] / m_tr, p_G_blk=F["p_G"] / nb, p_Q_blk=F["p_Q"] / nb,
        P_x1=P, D_blk=F["D"] / nb, Lam_KiB=F["Lam"] / nb / 1024, long_share=(F["vis_le32"] + F["vis_le64"] + F["vis_gt64"]) / F["V"],
        links_KiB=links, E_fwd_r=F["E_fwd"] / F["r"], E_lit_r=F.get("E_fwd_lit", 0) / F["r"], E_ch_x1=E,
        E_bwd_r=F.get("E_bwd", float("nan")) / F["r"], N_frag_r=F.get("N_frag", float("nan")) / F["r"],
        nodes_r=F["nodes_fwd"] / F["r"], E_comp_thin=F.get("E_comp", float("nan")) / max(F.get("thin_runs", 1), 1),
        consumer=cons, wiring=wiring, chase=chase, tape=tape, spell=spell, fixed=fixed, removed=rem,
        B=(Bc, B_lo, B_hi), dictW1=dictW1,
        c_allin=Bc / E, c_allin_lo=B_lo / E, c_allin_hi=B_hi / E,
        c_cons_p30=(Bc - 0.3 * cons[0]) / E, c_cons_m30=(Bc + 0.3 * cons[0]) / E,
        c_dictW1=(Bc - dictW1) / E, c_lb=Bc / elb,
        net_grid={str(c): Bc + BAR - E * c for c in GRID},
        thin_share_ev=F.get("E_fwd_thinland", 0) / F["E_fwd"], X_thick_share=F["X_thick_rows"] / F["V"],
    )
    return out


def main(paths):
    fam, blocks = load(paths)
    op = fam["open"]
    nb = len(blocks["open"])
    m_tr = op["V"]
    scale = M_X1 / m_tr
    kb = OPEN_BANDS_X1 / (op["p_G"] * scale)
    res = []
    for name, F in fam.items():
        if len(blocks[name]) != nb:
            print(f"# skip {name}: {len(blocks[name])} blocks of {nb}", file=sys.stderr)
            continue
        res.append(price_family(name, F, scale, nb, kb, m_tr))
    res.sort(key=lambda r: -r["c_allin"])
    print(f"blocks {nb}  scale {scale:.4f}  KB (Open bands / Open p_G) {kb:.3f}  bar {BAR}")
    hdr = ("family", "V/m", "p_self/m", "p_G/blk", "D/blk", "LamKiB", "long", "linksKiB", "Efwd/r", "Elit/r",
           "Ech M", "nodes/r", "form", "cons", "fixed", "B", "c*all", "[lo,hi]", "c*cons+30%", "c*cons-30%", "c*dictW1",
           "c*lb", "net@2.0", "net@3.5")
    print(" ".join(f"{h:>9s}" for h in hdr))
    for r in res:
        print(f"{r['fam'][:22]:>22s} {r['V_m']:9.4f} {r['p_self_m']:9.4f} {r['p_G_blk']:9.0f} {r['D_blk']:9.0f} "
              f"{r['Lam_KiB']:9.1f} {r['long_share']:9.3f} {r['links_KiB']:9.0f} {r['E_fwd_r']:9.3f} {r['E_lit_r']:9.3f} "
              f"{r['E_ch_x1']:9.2f} {r['nodes_r']:9.3f} {r['form']:>9s} {r['consumer'][0]:9.2f} {r['fixed'][0]:9.2f} "
              f"{r['B'][0]:9.2f} {r['c_allin']:9.3f} [{r['c_allin_lo']:.2f},{r['c_allin_hi']:.2f}] "
              f"{r['c_cons_p30']:9.3f} {r['c_cons_m30']:9.3f} {r['c_dictW1']:9.3f} {r['c_lb']:9.3f} "
              f"{r['net_grid']['2.0']:9.2f} {r['net_grid']['3.5']:9.2f}")
    json.dump(dict(blocks=nb, scale=scale, kb=kb, families=res), open(paths[0] + ".price.json", "w"), indent=1)


if __name__ == "__main__":
    main(sys.argv[1:])
