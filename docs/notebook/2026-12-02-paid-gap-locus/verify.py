#!/usr/bin/env python3
"""Replay two oracle-zero bounds from archived constructor receipts (no new timing).

1. BandBipartite (v8/v9 held-out, v9/v10 development, LitOnly 1- and 4-lane):
   median per-repeat C+E with bsort, census+cut, dict and rank set to zero,
   against the matched forward control. qdec is a census+cut subphase and is
   not added again (summarize_v9.py, band_bipartite.rs total_c_ns).
2. top_3gram_flat_c32 v2_back_trie_mlp4 (held-out): propagation budget
   = control C+E - (v2 C - prop) - v2 E, divided by the recorded trie steps.

Verifies each receipt's SHA-256 manifest first. Run from the repository root.
"""

import csv, hashlib, json, os, statistics as st, sys

ROOT = os.getcwd()
BB = "research/permutation-constructor-probes/band-bipartite-f1a"
TG = "research/permutation-constructor-probes/top3gram-flat-c32"


def check_manifest(base, manifest):
    ok = 0
    for line in open(os.path.join(base, manifest)):
        digest, name = line.split(None, 1)
        name = name.strip().lstrip("*")
        with open(os.path.join(base, name), "rb") as fh:
            if hashlib.sha256(fh.read()).hexdigest() != digest:
                sys.exit(f"digest mismatch: {base}/{name}")
        ok += 1
    return ok


def load_raw(path):
    hdr, out = None, {}
    for line in open(path):
        if line.startswith("RAW_HEADER"):
            hdr = line.strip().split(",")
        elif line.startswith("RAW,"):
            r = line.strip().split(",")
            rec = {
                h: int(r[i]) / 1e6
                for i, h in enumerate(hdr)
                if h.endswith("_ns") and h != "qdec_ns"
            }
            out.setdefault((r[1], r[2]), {}).setdefault(r[3], []).append(rec)
    return out


BAND = ["band_sort_ns", "census_cut_ns", "dict_mat_ns", "rank_build_ns"]
summary = {"manifests": {}, "bandbipartite": [], "top3gram": []}
summary["manifests"]["v10"] = check_manifest(f"{BB}/data/v10", "MANIFEST.sha256")
summary["manifests"]["top3gram"] = check_manifest(TG, "data/MANIFEST.sha256")

for f in ["v9/baseline.txt", "v9/native.txt", "v10/train-baseline.txt", "v10/train-native.txt"]:
    for (label, regime), arms in load_raw(f"{BB}/data/{f}").items():
        if f.startswith("v9/") and "HELD" not in label.upper():
            continue
        for lane, ctrl in (("", "ctrl_fwd"), ("_4l", "ctrl_fwd_4lane")):
            c_ce = st.median(sum(r.values()) for r in arms[ctrl])
            c_e = st.median(r["emit_ns"] for r in arms[ctrl])
            c_w = st.median(r["wire_ns"] for r in arms[ctrl])
            for arm, rs in arms.items():
                if arm.startswith("ctrl") or not arm.endswith("lit_only" + lane):
                    continue
                zero = st.median(sum(r.values()) - sum(r[b] for b in BAND) for r in rs)
                summary["bandbipartite"].append(
                    {
                        "file": f,
                        "label": label,
                        "regime": regime,
                        "arm": arm,
                        "ctrl_ce_ms": round(c_ce, 3),
                        "arm_ce_ms": round(st.median(sum(r.values()) for r in rs), 3),
                        "zero_band_ce_ms": round(zero, 3),
                        "residual_ms": round(zero - c_ce, 3),
                        "emit_saving_ms": round(c_e - st.median(r["emit_ns"] for r in rs), 3),
                        "wire_excess_ms": round(st.median(r["wire_ns"] for r in rs) - c_w, 3),
                    }
                )

STEPS = None
for line in open(f"{TG}/data/heldout_native.txt"):
    if "meta v2_back_trie_mlp4" in line:
        kv = dict(t.split("=") for t in line.split(":", 1)[1].split())
        STEPS = int(kv["sing_steps"]) + int(kv["multi_nodes"])
        SING = int(kv["sing_steps"])
        break
CTRL_VISITS = 13.525e6  # ctrl_open_fwd_4lane vis_M in heldout_*.txt
for f in ["heldout_baseline_repeats.tsv", "heldout_native_repeats.tsv"]:
    rows = list(csv.DictReader(open(f"{TG}/data/{f}"), delimiter="\t"))
    for regime in sorted({r["regime"] for r in rows}):
        sel = lambda a: [r for r in rows if r["regime"] == regime and r["arm"] == a]
        ctrl, v2 = sel("ctrl_open_fwd_4lane"), sel("v2_back_trie_mlp4")
        ce = st.median(float(r["CE_ms"]) for r in ctrl)
        nonprop = st.median(float(r["C_ms"]) - float(r["prop_ms"]) for r in v2)
        prop = st.median(float(r["prop_ms"]) for r in v2)
        e = st.median(float(r["E_ms"]) for r in v2)
        budget = ce - nonprop - e
        summary["top3gram"].append(
            {
                "file": f,
                "regime": regime,
                "ctrl_ce_ms": round(ce, 3),
                "ctrl_c_ms": round(st.median(float(r["C_ms"]) for r in ctrl), 3),
                "v2_nonprop_c_ms": round(nonprop, 3),
                "v2_prop_ms": round(prop, 3),
                "v2_e_ms": round(e, 3),
                "prop_budget_ms": round(budget, 3),
                "steps": STEPS,
                "singleton_steps": SING,
                "budget_ns_per_step": round(budget / STEPS * 1e6, 3),
                "measured_ns_per_step": round(prop / STEPS * 1e6, 3),
                "ctrl_ns_per_visit": round(
                    st.median(float(r["E_ms"]) for r in ctrl) / CTRL_VISITS * 1e6, 3
                ),
                "gap_factor": round(prop / budget, 3),
            }
        )

res = [c["residual_ms"] for c in summary["bandbipartite"]]
summary["bandbipartite_cells"] = len(res)
summary["bandbipartite_positive_residual"] = sum(x > 0 for x in res)
json.dump(summary, sys.stdout, indent=1)
print()
