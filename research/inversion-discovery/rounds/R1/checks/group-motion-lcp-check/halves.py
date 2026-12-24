"""fit / held-out halves of the corrected ledger (price.py rules), projected to x1 by m."""
import json, sys
rows = [json.loads(s) for s in open(sys.argv[1])]
fit = set(map(int, open("fit.ids").read().split())); held = set(map(int, open("held.ids").read().split()))
M_X1 = 26_567_581
PR = {"pf": dict(h=1.4331, sm=0.4935 * 60.43e6 / M_X1, lg=0.2665 * 60.43e6 / 1_708_133, bar=8.05, rle=0.0),
      "direct": dict(h=1.6051, sm=0.4846 * 111.45e6 / M_X1, lg=0.1445 * 111.45e6 / 1_708_133, bar=10.58, rle=1.0)}
for name, ids in (("fit", fit), ("held", held)):
    R = [r for r in rows if r["id"] in ids]
    S, P = {}, {}
    for r in R:
        for k, v in r["mech"].items():
            if not isinstance(v, bool): S[k] = S.get(k, 0) + v
        for k, v in r["parse"].items(): P[k] = P.get(k, 0) + v
    m = sum(r["m"] for r in R); sv = M_X1 / m
    phr = P["kept_nl"] + P["leaders"]
    for mode, p in PR.items():
        h, sm, lg = p["h"], p["sm"], p["lg"]
        model = (P["chase_sv"] * h + P["spell_sv"] * sm + P["long_sv"] * lg - phr * (2 * h + 6.52) - P["ps_multi"] * (h + 0.67)
                 - P["splits"] * (3.65 + 2 * h) - (P["nonleader_bytes"] + 2 * P["leader_bytes"]) * 0.017) * sv / 1e6 - 0.5547
        rs = m - (S["main_reads"] + S["entries"] + S["pre_reads"])
        sim = (rs * h + P["spell_sv"] * sm + P["long_sv"] * lg - phr * 6.52 - (S["split_band"] + S["split_diff"]) * 3.65
               - S["piece_steps"] * 0.67 - (P["nonleader_bytes"] + 2 * S["dict_bytes"]) * 0.017) * sv / 1e6 - 0.5547
        add = (S["nl_head_steps"] * 0.67 + S["piece_ends"] * 3.65 + S["located"] * 3.65 + p["rle"] * S["dict_bytes"] * 0.0496) * sv / 1e6
        print(f"{name:5s} {len(R)} blocks {mode:6s}: MODEL margin {model - p['bar']:+.2f}  SIM margin {sim - p['bar']:+.2f}  NET margin {sim - add - p['bar']:+.2f} ms x1")
