"""Charge the S-adic Rauzy(-Zorich) SLP mechanism with the map's pricer (map/prices/price_body.py:
CostPlanner 0.5.35 atlas primitives at 10T = i9-prices.json atlas_primitives ns_10t; budgets holes.json).

Counts: spread-{pir,pii,psi}.jsonl (12 blocks), scaled to x1 (233 Open blocks) by m (pir, pii) or r (psi).
Two price sets per operation (both cited):
  LB   optimistic floor: L2-resident step kernel, L2-hit rule opens, hot copies, no extra miss charge.
  REAL cache-class prices that apply to the measured working sets (arena 24 B/piece, rule table 12 B/rule,
       output reads by source distance).
usage: python3 price.py > price.txt
"""
import contextlib
import io
import json
import sys

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/prices")
with contextlib.redirect_stdout(io.StringIO()):
    import price_body as PB  # noqa: E402

X1 = dict(n=209_697_662, m=26_567_581, r=15_141_602)
L2_BYTES = 256 << 10          # i9 L2 per core (map/prices.md s6)
LONG_VISIT_NS = {"par_fused": 9.43, "direct": 9.43}   # release-prices.json:43 (10T clock-scaled, #3877)
CHASE_NS = {"par_fused": 1.433, "direct": 1.605}       # chase_or_walk stage per hop (stage_table.out)
SETTLE = {"par_fused": {"settle_rle1_crc_fused (0.24 x spell_settle 60.427)": 0.24 * 60.427},
          "direct": {"settle rle1 3.628 + crc 12.752 (direct stages)": 3.628 + 12.752}}
PASS1_STAGE_MS = {"par_fused": 33.41, "direct": 34.53}  # pass1 stage x1 (stage_table.out)


def load(mode):
    return [json.loads(l) for l in open(f"spread-{mode}.jsonl")]


def totals(rows, k):
    cps = [d["checkpoints"][k] for d in rows]
    t = {key: sum(c[key] for c in cps) for key in ("W", "pieces", "steps", "zorich", "equal", "rules", "opens",
                                                    "term_leaves", "term_long", "term_bytes")}
    t["P0"] = sum(d["P0"] for d in rows)
    t["blocks"] = len(rows)
    lc = {}
    dc = {}
    for c in cps:
        r = c["rep"]
        if not r.get("n"):
            continue
        for kk, (cn, by) in r["len_classes"].items():
            a = lc.setdefault(kk, [0, 0]); a[0] += cn; a[1] += by
        for kk, cn in r["dist_classes"].items():
            dc[kk] = dc.get(kk, 0) + cn
    t["rep_len"] = lc
    t["rep_dist"] = dc
    t["reps"] = sum(v[0] for v in lc.values())
    t["rep_bytes"] = sum(v[1] for v in lc.values())
    return t


def ops_for(t, scale, mode, prices, route):
    """atlas-primitive op counts x1 and custom ms for one checkpoint"""
    s = scale
    ops = {}
    cm = {}

    def add(k, v):
        ops[k] = ops.get(k, 0) + v

    per_block_pieces = t["P0"] / t["blocks"]
    per_block_rules = t["rules"] / t["blocks"]
    arena_l2 = per_block_pieces * 24 <= L2_BYTES
    rules_l2 = per_block_rules * 12 <= L2_BYTES
    # 1. Rauzy steps (incl. the O(1) mark compare)
    if prices == "LB" or arena_l2:
        add("elim_step_l2_v6", t["steps"] * s)
    else:
        add("elim_step_l3_v4d", t["steps"] * s)
    # 2. rule creation: one 12 B record (left u32, right u32, len u32) appended per non-self step
    if prices == "LB":
        add("word_copy_chunk32_byte", 12 * t["rules"] * s)
    else:
        add("word_copy_le16", t["rules"] * s)
    # 3. expansion opens (every rule opened once)
    add("rand_hop_mlp_open_l2" if (prices == "LB" or rules_l2) else "rand_hop_mlp_open_l3", t["opens"] * s)
    # 4. terminal leaves: dictionary copies (Open's spelling unit prices)
    inline = t["term_leaves"] - t["term_long"]
    add("word_copy_le16", inline * s)
    cm["terminal long leaves x long visit 9.43 ns (release-prices.json:43)"] = t["term_long"] * s * LONG_VISIT_NS[route] / 1e6
    # 5. repeat memcpys from out, by length class (+ source miss by distance in REAL)
    lc = t["rep_len"]
    add("word_copy_le16", lc.get("1-16", [0, 0])[0] * s)
    add("word_copy_le32_avx2", lc.get("17-32", [0, 0])[0] * s)
    add("word_copy_le64_avx2", lc.get("33-64", [0, 0])[0] * s)
    big_n = sum(lc.get(k, [0, 0])[0] for k in ("65-256", "257-4096", "4097-inf"))
    big_b = sum(lc.get(k, [0, 0])[1] for k in ("65-256", "257-4096", "4097-inf"))
    add("word_copy_le64_avx2", big_n * s)
    add("word_copy_chunk32_byte", max(0, big_b - 64 * big_n) * s)
    if prices == "REAL":
        add("rand_hop_mlp_open_l2", t["rep_dist"].get("32K-256K", 0) * s)
        add("rand_hop_mlp_open_l3", t["rep_dist"].get("256K-infK", 0) * s)
    # 6. residual tour: W hops (Open's chase price per hop) + residual map/symbol arrays (8 B per point)
    cm["residual chase W x chase_or_walk/hop"] = t["W"] * s * CHASE_NS[route] / 1e6
    add("word_copy_chunk32_byte", 8 * t["W"] * s)
    # 7. acquisition of the labelled self-IET
    if mode in ("pir", "pii"):
        add("seq_read_l1l2_byte", 4 * X1["m"])                  # scan m links
        add("word_copy_chunk32_byte", 24 * t["P0"] * s)          # piece records
        # image (bottom) order: scatter each piece start into an m-entry array (456 KB/block > L2)
        add("rand_hop_mlp_open_l2" if prices == "LB" else "rand_hop_mlp_open_l3", t["P0"] * s)
    else:
        if prices == "LB":
            add("pass1_thin_run", t["P0"] * s)                   # per run LF base + per-byte order
        else:
            cm["acquisition = pass1 stage (per-run class + per-byte order)"] = PASS1_STAGE_MS[route]
    # 8. settle (RLE1 + CRC, fused on par_fused); direct first touch added by verdict()
    cm.update(SETTLE[route])
    return ops, cm, dict(arena_l2=arena_l2, rules_l2=rules_l2, per_block_pieces=round(per_block_pieces),
                         per_block_rules=round(per_block_rules))


def step_ms(ops):
    tot = 0.0
    for k in ("elim_step_l2_v6", "elim_step_l3_v4d"):
        if k in ops:
            tot += PB.P.price_ops_ms_x1({k: ops[k]}, "10t_par_fused")[0]
    return tot


def main():
    holes = {"pir": [(("Links",), ("Output",)), (("ThinQ", "Bands"), ("Output",))],
             "pii": [(("Links",), ("Output",))],
             "psi": [(("Runs",), ("Output",))]}
    summary = []
    for mode in ("pir", "pii", "psi"):
        rows = load(mode)
        M12 = 1_245_663  # m of the same 12 blocks (spread-agg.txt)
        m12 = sum(d["W0"] for d in rows) if mode != "psi" else None
        ncp = len(rows[0]["checkpoints"])
        for k in range(ncp):
            t = totals(rows, k)
            if mode == "psi":
                r12 = t["P0"]
                scale = X1["r"] / r12
            else:
                scale = X1["m"] / m12
            for prices in ("LB", "REAL"):
                for rd, wr in holes[mode]:
                    res = {}
                    for route in ("par_fused", "direct"):
                        ops, cm, info = ops_for(t, scale, mode, prices, route)
                        b, parts = PB.body_ms(ops, route, {route: cm}, writes_output=True)
                        h = PB.hole(rd, wr)
                        budget = h["budget_pf"] if route == "par_fused" else h["budget_direct"]
                        sm = step_ms(ops) if route == "par_fused" else step_ms(ops)
                        steps_x1 = t["steps"] * scale
                        nonstep = b - sm
                        be = (budget - nonstep) * 1e6 / steps_x1 if steps_x1 else float("nan")
                        res[route] = dict(body=round(b, 1), budget=budget, margin=round(budget - b, 1),
                                          step_ms=round(sm, 1), nonstep_ms=round(nonstep, 1),
                                          breakeven_step_ns=round(be, 2),
                                          parts={kk: round(vv, 1) for kk, vv in parts.items()})
                    row = dict(mode=mode, cp=k, W_over_m=round(t["W"] / M12, 4),
                               W_x1=round(t["W"] * scale), steps_x1=round(t["steps"] * scale), prices=prices,
                               hole=f"{'+'.join(rd)}->{'+'.join(wr)}", info=info, **res)
                    summary.append(row)
                    pf, di = res["par_fused"], res["direct"]
                    print(f"{mode} cp{k} W/m={row['W_over_m']:<7} steps_x1={row['steps_x1']:>11,} {prices:4} {row['hole']:20} "
                          f"pf body {pf['body']:7.1f} vs {pf['budget']:7.2f} (margin {pf['margin']:7.1f}; steps {pf['step_ms']:6.1f}, "
                          f"non-step {pf['nonstep_ms']:6.1f}, break-even step {pf['breakeven_step_ns']:6.2f} ns) | "
                          f"direct {di['body']:7.1f} vs {di['budget']:7.2f} (break-even {di['breakeven_step_ns']:6.2f})")
    json.dump(summary, open("price.json", "w"), indent=1)
    # detailed parts for the best (largest-margin) checkpoint of each mode/hole/price set
    print()
    best = {}
    for row in summary:
        key = (row["mode"], row["hole"], row["prices"])
        if key not in best or row["par_fused"]["margin"] > best[key]["par_fused"]["margin"]:
            best[key] = row
    for key, row in best.items():
        print("BEST", key, "cp", row["cp"], "W/m", row["W_over_m"], "pf margin", row["par_fused"]["margin"],
              "direct margin", row["direct"]["margin"], row["info"])
        print("   pf parts:", row["par_fused"]["parts"])


if __name__ == "__main__":
    main()
