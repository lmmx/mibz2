"""compare v5d.py parse counts with greedy4 per block; summarise mechanism counts."""
import json, sys
G4 = {}
for fn in ("g4_fit.jsonl", "g4_held.jsonl"):
    for s in open("/home/user/mibz2/research/inversion-discovery/rounds/R1/group-motion-lcp/" + fn):
        r = json.loads(s); G4[r["id"]] = r
rows = [json.loads(s) for s in open(sys.argv[1])]
L0 = rows[0]["L0"]
keys = ["kept_nl", "V", "rigid_visits", "chase_sv", "spell_sv", "long_sv", "nonleader_bytes", "ps_multi", "splits",
        "leaders", "leader_bytes", "leader_visits", "leader_f0_sum"]
mism = 0
for r in rows:
    g = G4[r["id"]][f"L{L0}"]
    d = {k: (r["parse"][k], g[k]) for k in keys if r["parse"][k] != g[k]}
    if d:
        mism += 1; print("MISMATCH", r["id"], d)
print("blocks", len(rows), "parse mismatches vs greedy4:", mism)
S = {}
for r in rows:
    for k, v in r["mech"].items():
        if isinstance(v, bool): S[k] = S.get(k, True) and v
        else: S[k] = S.get(k, 0) + v
    for k in keys: S["p_" + k] = S.get("p_" + k, 0) + r["parse"][k]
S["m"] = sum(r["m"] for r in rows); S["n"] = sum(r["n"] for r in rows)
print(json.dumps(S))
# link-read accounting: Open reads m; V5-D reads main + entries + pre
phr = S["p_kept_nl"] + S["p_leaders"]
v5d_reads = S["main_reads"] + S["entries"] + S["pre_reads"]
saved_sim = S["m"] - v5d_reads
saved_model = S["p_chase_sv"] - 2 * phr - S["p_ps_multi"] - 2 * S["p_splits"]
print(f"link reads saved: simulation {saved_sim:,}  candidate model {saved_model:,}  (ratio {saved_sim/saved_model:.4f})")
spells_v5d = (S["main_reads"] - S["copies"]) + S["copies"] + S["leader_reads"]
print(f"spells saved: simulation {S['m'] - spells_v5d:,}  candidate spell_sv {S['p_spell_sv']:,}")
print(f"piece-steps sim {S['piece_steps']:,} vs model {S['p_ps_multi']:,}; split events band {S['split_band']:,} diff {S['split_diff']:,};"
      f" pair splits {S['pair_splits']:,} (spurious {S['pair_splits_spurious']:,}, real {S['pair_splits_real']:,}) vs model {S['p_splits']:,};"
      f" split reads {S['split_reads']:,} vs model {2*S['p_splits']:,}")
print("out_ok all:", S["out_ok"], " track_mismatch:", S["track_mismatch"])
