"""Re-price V5-D from the executable D-space simulation (v5d.py output, 233 blocks) against the candidate's model.

  python3 price.py c233_64.jsonl

Prices are the candidate's (map/prices.md section 4, 10T; Open stage splits from stage_table.out):
  h chase hop 1.4331 pf / 1.6051 direct; spell m-part 0.4935*60.43/m pf, 0.4846*111.45/m direct; long 9.428;
  branch_miss 3.65 (i9p:5146); word_copy_le64 1.02 (i9p:4996-5004); chunk32 0.017/B (i9p:4989);
  rand_hop_mlp_open_l1 0.67 (i9p:4954); rand_hop_mlp_open_l2 1.33 (i9p:4961); word_copy_le16 0.52 (i9p:4975);
  count0_avx2 0.0496/B (primitive-catalogue, prices.md section 5) for a byte screen.
Lines:
  MODEL  = the candidate's ledger recomputed from the (identical) parse counts;
  SIM    = the same prices applied to the simulated D-space work: every pre-pass and main-pass link read at h
           (COPY read + entry read included), split EVENTS x mispredict, per taken phrase mispredict + le64 copy
           start + L2 link rewrite + entry write, piece-step bitmap tests, bytes (members + 2 x leader dictionary
           incl. the y_last overhang, which removes the leader's partial spell), band bitmap;
  ADDED  = uncharged items: (a) word-length lookup per non-leader head step, (b) one mispredict per piece end
           (data-dependent loop exit), (c) one mispredict per location event, (d) direct only: RLE1 screen of
           the leader dictionary bytes (count0_avx2 0.0496/B) so that copies are exact on the edited-dictionary
           direct route.
"""
import json
import sys

rows = [json.loads(s) for s in open(sys.argv[1])]
assert len(rows) == 233, len(rows)
S, P = {}, {}
for r in rows:
    for k, v in r["mech"].items():
        if not isinstance(v, bool):
            S[k] = S.get(k, 0) + v
    for k, v in r["parse"].items():
        P[k] = P.get(k, 0) + v
m = sum(r["m"] for r in rows)
M_X1 = 26_567_581
assert m == M_X1
L0 = rows[0]["L0"]
PR = {"pf": dict(h=1.4331, sm=0.4935 * 60.43e6 / M_X1, lg=0.2665 * 60.43e6 / 1_708_133, bar=8.05, rle=0.0),
      "direct": dict(h=1.6051, sm=0.4846 * 111.45e6 / M_X1, lg=0.1445 * 111.45e6 / 1_708_133, bar=10.58, rle=1.0)}
BITMAP = 827_858 * 0.67
phr = P["kept_nl"] + P["leaders"]
out = {}
print(f">= {L0} B, 233 blocks: kept phrases {phr:,} (non-leaders {P['kept_nl']:,}, leaders {P['leaders']:,})")
for mode, p in PR.items():
    h, sm, lg = p["h"], p["sm"], p["lg"]
    # MODEL (candidate)
    val = P["chase_sv"] * h + P["spell_sv"] * sm + P["long_sv"] * lg
    c_phr = phr * (2 * h + 3.65 + 1.02 + 1.33 + 0.52)
    c_ps = P["ps_multi"] * (h + 0.67)
    c_spl = P["splits"] * (3.65 + 2 * h)
    c_b = (P["nonleader_bytes"] + 2 * P["leader_bytes"]) * 0.017
    model = (val - c_phr - c_ps - c_spl - c_b - BITMAP) / 1e6
    # SIM
    reads_saved = m - (S["main_reads"] + S["entries"] + S["pre_reads"])
    spells_saved = P["spell_sv"]  # == m - main non-copy spells - leader dictionary spells, with the overhang copy
    v_sim = reads_saved * h + spells_saved * sm + P["long_sv"] * lg
    c_sim = (phr * (3.65 + 1.02 + 1.33 + 0.52) + (S["split_band"] + S["split_diff"]) * 3.65
             + S["piece_steps"] * 0.67 + (P["nonleader_bytes"] + 2 * S["dict_bytes"]) * 0.017 + BITMAP)
    sim = (v_sim - c_sim) / 1e6
    # ADDED
    a = S["nl_head_steps"] * 0.67
    bb = S["piece_ends"] * 3.65
    c = S["located"] * 3.65
    d = p["rle"] * S["dict_bytes"] * 0.0496
    added = (a + bb + c + d) / 1e6
    net = sim - added
    steps = S["pre_reads"]
    out[mode] = dict(model=model, sim=sim, added=added, net=net, margin=net - p["bar"])
    print(f"  {mode:6s}: MODEL {model:+6.2f} ms (margin {model - p['bar']:+.2f}) | SIM value {v_sim/1e6:6.2f} - cost {c_sim/1e6:5.2f}"
          f" = {sim:+6.2f} (margin {sim - p['bar']:+.2f}) | ADDED (a) {a/1e6:.2f} (b) {bb/1e6:.2f} (c) {c/1e6:.2f} (d) {d/1e6:.2f}"
          f" = {added:.2f} | NET {net:+6.2f} ms, margin over bar {p['bar']}: {net - p['bar']:+.2f}")
    print(f"          A1 residual: {(net - p['bar'])*1e6/S['groups']:+.1f} ns per used group ({S['groups']:,}),"
          f" {(net - p['bar'])*1e6/phr:+.2f} ns per kept phrase; break-even overhead per pre-pass link step"
          f" ({steps:,} steps): {(net - p['bar'])*1e6/steps:+.3f} ns; per piece-step ({S['piece_steps']:,}):"
          f" {(net - p['bar'])*1e6/S['piece_steps']:+.3f} ns")
    print(f"          ledger SIM: reads saved {reads_saved:,} x h = {reads_saved*h/1e6:.2f}; spells {spells_saved:,} x sm = {spells_saved*sm/1e6:.2f};"
          f" long {P['long_sv']:,} x lg = {P['long_sv']*lg/1e6:.2f}; phrases {phr*6.52/1e6:.2f}; split events"
          f" {(S['split_band']+S['split_diff'])*3.65/1e6:.2f}; piece-step bit tests {S['piece_steps']*0.67/1e6:.2f};"
          f" bytes {(P['nonleader_bytes'] + 2*S['dict_bytes'])*0.017/1e6:.2f}; band bitmap {BITMAP/1e6:.2f}")
json.dump(out, open(sys.argv[1].replace(".jsonl", ".price.json"), "w"), indent=1)
