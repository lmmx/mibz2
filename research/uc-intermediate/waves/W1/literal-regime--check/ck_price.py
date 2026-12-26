"""Checker re-price of B2 and B1 (MODEL.md frozen prices; counts from ck_counts.py output).

Scale: counts x (26,567,581 / m_split) -> x1 ms (MODEL s0; the inventor's TRAIN factor is 2.03706).
Three readings per body:
  INV  : the inventor's line items and unit prices, recomputed from my counts (should reproduce the file);
  C1   : rule corrections only, inventor unit prices kept:
         (i) removed visit 2.17 -> 1.956 (= 2.17 - wire_row 0.214: pic-vocab_prices.md lists the 2.17 as
             chase + visit work 0.557 + wire_row 0.214 + record ~0.22; B2 keeps all m links wired, so
             wire_row is not saved; hi 2.6 -> 2.386; lo 1.52 unchanged, it has no wire_row term);
         (ii) the 1.3x bookkeeping margin (MODEL s3 rule 2) on ALL added work, constructor and consumer delta
             (the inventor applied it only to pair codes, transitions and the covered count);
         (iii) dictionary Vec growth past the 2,048 reserved inline16 entries [0, 0.1, 0.3].
  C2   : C1 plus the per-candidate sweep price from E1 instruction counts (checker kernels, Cachegrind):
         compiled scalar kernels retire 34.1-34.5 (lean) / 40.4-40.7 (tight) Ir per candidate all-in (the
         inventor's own kernel: 37.4). At the 4-wide fused-uop peak (about 28 uops a candidate after macro-fusion)
         that is >= 7.0 cycles = 1.43 ns at 4.9 GHz: used as CENTRAL (a floor, generous to the body).
         lo = the inventor's unbuilt AVX2 corner (0.50 + 0.10 x non-candidate rows); hi = 2.0 ns (the VM's
         observed 8.8-9.0 cycles a candidate at 2.8 GHz, transferred in cycles; E2 used here only on the hi side).
Usage: python3 ck_price.py FILE.jsonl [label]
"""
import json
import sys

X1_M = 26_567_581
NS = 1e-6  # ns x count -> ms


def load(f):
    rows = [json.loads(l) for l in open(f) if l.strip()]
    S = {k: sum(r[k] for r in rows) for k in rows[0] if k != "id"}
    S["blocks"] = len(rows)
    return S


def price(S, body):
    k = X1_M / S["m"]
    if body == "B2":
        cand = S["desc_cand"] * k
        nonc = (S["desc_touched"] - S["desc_cand"]) * k
        pairs = S["desc_pairs"] * k
        trans = S["desc_trans"] * k
        bytes_ = S["desc_bytes"] * k
        dead = S["desc_dead"] * k
        quanta = 1.32 * (S["m"] - S["desc_dead"]) * k / 32
        cons = (0.3, 0.6, 2.3)
    else:
        cand = S["par_cand"] * k
        nonc = 0.0
        pairs = S["par_pairs"] * k
        trans = 0.0
        bytes_ = 0.0
        dead = S["par_dead"] * k
        quanta = 1.32 * (S["m"] - S["par_dead"]) * k / 32
        cons = (0.4, 1.0, 3.0)
    # base (unmargined) line items at lo / central / hi unit prices (the inventor's unit prices)
    base = {
        "compose": [cand * u * NS for u in (0.50, 0.80, 1.40)],
        "noncand": [nonc * u * NS for u in (0.10, 0.25, 0.37)],
        "pairs": [pairs * u * NS for u in (4.65, 9.20, 10.725)],
        "trans": [(trans * 3.65 + bytes_ * 5.0) * NS] * 3,
        "covered": [quanta * u * NS for u in (0.3, 0.5, 1.0)],
        "consumer": list(cons),
    }
    if body == "B1":  # literal band iteration (459k x1 bands at 2.5-4.65 ns, the inventor's item)
        base["bands"] = [459_000 * u * NS for u in (2.5, 3.73, 4.65)]
    out = {}
    # INV: the inventor's margins (pairs x[1,1.3,1.6]/..., transitions x[1,1.3,1.6], covered x1.3 at all three)
    inv_m = {"compose": (1, 1, 1), "noncand": (1, 1, 1), "pairs": (1, 1.3, 1.6), "trans": (1, 1.3, 1.6),
             "covered": (1.3, 1.3, 1.3), "consumer": (1, 1, 1), "bands": (1, 1.3, 1.3)}
    added = [sum(base[i][j] * inv_m[i][j] for i in base) for j in range(3)]
    rem = [dead * u * NS for u in (1.52, 2.17, 2.6)]
    out["INV"] = dict(added=added, removed=rem, net=[rem[0] - added[2], rem[1] - added[1], rem[2] - added[0]])
    # C1
    grow = (0.0, 0.1, 0.3)
    addc1 = [sum(base[i][j] for i in base) + grow[j] for j in range(3)]
    addc1 = [addc1[0], addc1[1] * 1.3, addc1[2] * 1.3]
    rem1 = [dead * u * NS for u in (1.52, 1.956, 2.386)]
    out["C1"] = dict(added=addc1, removed=rem1, net=[rem1[0] - addc1[2], rem1[1] - addc1[1], rem1[2] - addc1[0]])
    # C2: sweep price per candidate all-in (compose + scan rows) from E1
    b2 = dict(base)
    sweep_all = [cand * 0.50 * NS + nonc * 0.10 * NS, cand * 1.43 * NS, cand * 2.0 * NS]
    b2["compose"] = sweep_all
    b2["noncand"] = [0.0, 0.0, 0.0]
    addc2 = [sum(b2[i][j] for i in b2) + grow[j] for j in range(3)]
    addc2 = [addc2[0], addc2[1] * 1.3, addc2[2] * 1.3]
    out["C2"] = dict(added=addc2, removed=rem1, net=[rem1[0] - addc2[2], rem1[1] - addc2[1], rem1[2] - addc2[0]])
    out["counts_x1"] = dict(cand=cand, noncand=nonc, pairs=pairs, trans=trans, dead=dead, quanta=quanta,
                            dead_share=S[("desc" if body == "B2" else "par") + "_dead"] / S["m"])
    out["base"] = base
    # allowances: per-candidate all-in sweep price for net >= 0 and net >= 9.80 under C1 rules
    fixed = sum(base[i][1] for i in base if i not in ("compose", "noncand")) + grow[1]
    out["allow0"] = (rem1[1] / 1.3 - fixed) / cand / NS
    out["allow_bar"] = ((rem1[1] - 9.80) / 1.3 - fixed) / cand / NS
    return out


if __name__ == "__main__":
    S = load(sys.argv[1])
    lab = sys.argv[2] if len(sys.argv) > 2 else sys.argv[1]
    print(f"== {lab}: {S['blocks']} blocks, m {S['m']:,}")
    for body in ("B2", "B1"):
        P = price(S, body)
        c = P["counts_x1"]
        print(f"{body}: x1 counts cand {c['cand']:,.0f} noncand {c['noncand']:,.0f} pairs {c['pairs']:,.0f} "
              f"dead {c['dead']:,.0f} ({c['dead_share']:.4f} of m) quanta {c['quanta']:,.0f}")
        for key in ("INV", "C1", "C2"):
            r = P[key]
            print(f"   {key:3s} added [{r['added'][0]:.2f}, {r['added'][1]:.2f}, {r['added'][2]:.2f}]  removed "
                  f"[{r['removed'][0]:.2f}, {r['removed'][1]:.2f}, {r['removed'][2]:.2f}]  NET central "
                  f"{r['net'][1]:+.2f}  [lo {r['net'][0]:+.2f}, hi {r['net'][2]:+.2f}]")
        print(f"   allowance (C1 rules): all-in sweep price per candidate for net>=0: {P['allow0']:.3f} ns; "
              f"for the 9.80 bar: {P['allow_bar']:.3f} ns")
