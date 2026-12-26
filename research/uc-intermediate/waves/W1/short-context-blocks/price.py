"""Price the retained-set variants of replay_census.py with MODEL.md (frozen) unit prices, constructor first.
Net = shipped cost removed - cost added (positive = saving), in x1 ms (x1 TRAIN scaled by n to all 233 blocks;
distinct DEV scaled by n to the same 209,697,662-byte volume, "x1-equivalent ms").
Prices (ns, 10T i9; MODEL.md s2 and inputs/pic-vocab_prices.md), as (central, lo, hi):
  v          retained row (visit): removed-visit price 2.17 realistic, 1.93 direct measurement, 2.6 optimistic
             (chase 1.10 + visit work 0.557 + wire_row 0.214 + record ~0.22; vocab corrections 2026-12-24)
  v_add      extra per ADDED row, unfavourable end only: 0 [0, 0.4] (queue u16 write + tape share not in 2.17)
  long       LONG visit surcharge 9.0 [8.6, 13.6] (spelling 9.6 - 0.61; word_copy_long_exit 14.11 - 0.52)
  arena      per strip 11.54 [8.0, 12.4] (elim_construct_strip; lo for the STALE-before-V6b note; hi + the
             front's strip record net of a thin-run push 0.86)
  step       Rauzy right-end step, all in, 8.0 [6.8, 9.2]
  seal       per band 13.0 [9.3, 13.0] (MODEL 13.0; vocab elim_seal_band 9.3); seal_long +18.5 per long band
  wire       per band 6.0 [3.5, 9.22] (3.5-4.0 marginal removable literal band .. 9.22 backend-stalled)
  tape       per byte put on the elimination tape 0.017 [0, 0.095] (put_byte 0.095; may be inside 'step all in')
  front_wide per thin run of width 17..L (second 32 B rank store + 32-rank chunk guard) 0.5 [0, 3.65]; the hi end
             charges one extra branch mispredict per such run (the shipped strip exit already mispredicts there)
  ws         per byte of per-block working-set change 0.0178 [0.0089, 0.036] (write miss + refetch, ~3 cycles a
             line each, MODEL s4; every Open block is over the 2 MiB share, so no credit-rule threshold applies)
  cap refusal: a block whose variant m exceeds Open's cap re-runs the front at LIMIT 16: one front pass,
             0.18 ms x1-block scaled by r_block / r_x1mean (front ~40-44 ms x1 / 233 blocks).
'fav' takes the end of each unit price favourable to the variant given the sign of its count change, 'unf' the
unfavourable end; 'c' the central prices."""
import json, sys
X1_N = 209_697_662
P = dict(v=(2.17, 1.93, 2.6), v_add=(0.0, 0.0, 0.4), long=(9.0, 8.6, 13.6), arena=(11.54, 8.0, 12.4),
         step=(8.0, 6.8, 9.2), seal=(13.0, 9.3, 13.0), seal_long=(18.5, 18.5, 18.5), wire=(6.0, 3.5, 9.22),
         tape=(0.017, 0.0, 0.095), front_wide=(0.5, 0.0, 3.65), ws=(0.0178, 0.0089, 0.036))
FRONT_BLOCK_NS = 0.18e6        # one MTF/front pass of a mean x1 block (40-44 ms x1 / 233)
R_X1_MEAN = 64_985


def ws_bytes(x):
    """per-block working set of the m- and strip-proportional structures (bytes)"""
    return x["m"] * 8 + x["ns"] * 20 + x["N0"] * 16 + x["bands"] * 8 + x["short_bands"] * 17


def cost_terms(x):
    """shipped-route cost of the lane parts that change with the retained set (ns), as a vector of (count, price)"""
    return dict(v=x["m"], v_add=0, long=x["long_visits"], arena=x["ns"], step=x["steps"], seal=x["bands"],
                seal_long=x["long_bands"], wire=x["bands"], tape=x["tape"], front_wide=x.get("wide_thin_runs", 0),
                ws=ws_bytes(x))


def net(base, var, end):
    """saving (ns) of var vs base; end in {'c','fav','unf'}"""
    cb, cv = cost_terms(base), cost_terms(var)
    cv["v_add"] = max(0, var["m"] - base["m"])
    s = 0.0
    for k, (c, lo, hi) in P.items():
        d = cb[k] - cv[k]            # positive = cost removed
        if end == "c":
            p = c
        elif end == "fav":
            p = hi if d > 0 else lo
        else:
            p = lo if d > 0 else hi
        s += d * p
    return s


def main(path, label):
    rows = [json.loads(l) for l in open(path)]
    n = sum(r["n"] for r in rows); scale = X1_N / n
    variants = [k for k in rows[0] if k[:1] in "LTP" and k != "L16"]
    print(f"== {label}: {len(rows)} blocks, n {n}, scale {scale:.4f}")
    base_tot = {k: sum(r["L16"][k] for r in rows) for k in ["m", "ns", "N0", "steps", "bands", "long_visits", "tape"]}
    print("   shipped L16 totals:", base_tot)
    res = {}
    for v in variants:
        tot = {e: 0.0 for e in ("c", "fav", "unf")}
        refused = 0; dsum = {k: 0 for k in ["m", "ns", "N0", "steps", "bands", "long_visits", "tape", "short_bands", "long_bands"]}
        best = 0.0
        for r in rows:
            b, x = r["L16"], r[v]
            over = r["cap_m"] is not None and r["cap_m"] >= 0 and (x["m"] > r["cap_m"] or x["ns"] > 16_384)
            for e in tot:
                s = net(b, x, e)
                if over:
                    s = -FRONT_BLOCK_NS * r["r"] / R_X1_MEAN    # re-run the front with LIMIT 16
                tot[e] += s
            refused += over
            for k in dsum:
                dsum[k] += x[k] - b[k]
        out = {e: round(tot[e] * scale / 1e6, 2) for e in tot}
        res[v] = out
        extra = ""
        if "conv_runs" in rows[0][v]:
            cr = sum(r[v]["conv_runs"] for r in rows); cw = sum(r[v]["conv_rows"] for r in rows)
            extra = f" conv_runs {cr} conv_rows {cw}"
        print(f"   {v:5s} net x1 ms central {out['c']:+7.2f}  [unf {out['unf']:+7.2f}, fav {out['fav']:+7.2f}]  refused {refused}  deltas {dsum}{extra}")
    return res


if __name__ == "__main__":
    main("out/replay-x1-train.jsonl", "x1 TRAIN -> 233 blocks")
    main("out/replay-distinct-dev.jsonl", "distinct DEV -> x1-equivalent volume")
