#!/usr/bin/env python3
"""R4 construction-lower-bound: identity checks and the per-block table from the raw jsonl outputs.
Reads fresh8.jsonl, edge4.jsonl, private8.jsonl, edge4-private.jsonl, simtrie8.jsonl and R2 all233.?.jsonl."""
import glob
import json

H = "/home/user/mibz2/research/inversion-discovery/rounds/R4/construction-lower-bound/"
ld = lambda fn: {json.loads(l)["id"]: json.loads(l) for l in open(H + fn)}
f, e = ld("fresh8.jsonl"), ld("edge4.jsonl")
pv = {**ld("private8.jsonl"), **ld("edge4-private.jsonl")}
sm = ld("simtrie8.jsonl")
r2 = {}
for fn in glob.glob("/home/user/mibz2/research/inversion-discovery/rounds/R2/cut-orbit-bands/all233.?.jsonl"):
    for l in open(fn):
        q = json.loads(l)
        r2[q["id"]] = q
ok = True
for i, a in {**f, **e}.items():
    p, q = pv[i], r2[i]
    c = dict(
        r2E_eq_d2=a["r2E_formula"] == a["d_open"][0],
        d2_eq_open_distinct_junctions=a["d_open"][0] == a["open_junctions_distinct"],
        steps_eq_d2_plus_dup=a["open_steps"] == a["open_junctions_distinct"] + a["open_dup_eq"] + a["open_dup_bw"]
        + a["open_dup_tw"],
        replay_eq_block_costs=a["replay_vs_costs_diff"] == {},
        final_nodes_eq=p["final_nodes"] == a["open_final_nodes"],
        bands_both_directions=a["T_LF_bands"] == a["bands_costs"] == a["T_psi_bands"],
        floors_eq_R2=a["T_LF_floors"] == q["floors"],
        P8_eq_R2=a["P8_steps"] == q["band_word_bytes"] - q["bands"],
        crossings_eq_R2=p["crossings"] == q["crossings"],
        d2r2_eq_R2_overlay=a["d_r2"][0] == q["strip_span_sum"] + q["root_overlaps"],
        delta_argmax_2=a["delta_argmax_open"] == 2 and a["delta_argmax_r2"] == 2,
        LB_priv_le_steps=p["LB_private"] <= a["open_steps"])
    if i in sm:
        c["strip_trie_eq_rowlcp"] = sm[i]["trie_eq_rowlcp"]
        c["strip_trie_le_old_Tpsi"] = sm[i]["trie_strip_nodes"] <= a["T_psi_steps"]
    bad = [k for k, v in c.items() if not v]
    ok &= not bad
    print(i, f"{len(c)} checks pass" if not bad else "FAIL " + str(bad))
print("ALL OK" if ok else "SOME FAIL")
print()
print("| block | split | strips | bands | d_2 = r2_E | LB_priv | Open steps | steps/d_2 | dup eq/bw/tw | strip-trie |"
      " tower floors | P8 steps | crossings |")
print("|---|---|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|")
for i, a in {**f, **e}.items():
    p = pv[i]
    split = "fit" if i in (7, 57, 103, 160) else ("held-out" if i in (240, 277, 323, 405) else "edge")
    tr = sm[i]["trie_strip_nodes"] if i in sm else "-"
    print(f"| {i} | {split} | {a['open_strips']} | {a['bands_costs']} | {a['r2E_formula']} | {p['LB_private']} |"
          f" {a['open_steps']} | {a['open_steps'] / a['r2E_formula']:.3f} | {a['open_dup_eq']}/{a['open_dup_bw']}/"
          f"{a['open_dup_tw']} | {tr} | {a['T_LF_floors']} | {a['P8_steps']} | {p['crossings']} |")
T = lambda d, k: sum(v[k] for v in d.values())
print(f"\nfresh8 totals: d2 {T(f, 'r2E_formula')}, LB_priv {T({k: pv[k] for k in f}, 'LB_private')}, Open steps"
      f" {T(f, 'open_steps')} (dup eq/bw/tw {T(f, 'open_dup_eq')}/{T(f, 'open_dup_bw')}/{T(f, 'open_dup_tw')}),"
      f" strip-trie {T(sm, 'trie_strip_nodes')}, old R-block-keyed T_psi {T(f, 'T_psi_steps')}, tower floors"
      f" {T(f, 'T_LF_floors')}, P8 {T(f, 'P8_steps')}, crossings {T({k: pv[k] for k in f}, 'crossings')},"
      f" cut-class junctions {T({k: pv[k] for k in f}, 'cut_class_junctions')}, byte suffix trie"
      f" {T(f, 'content_suffixes_distinct')}, byte prefix trie {T(f, 'content_prefixes_distinct')},"
      f" junctions with a gap atom {T(f, 'open_junctions_with_gap')}, bands {T(f, 'bands_costs')}")
