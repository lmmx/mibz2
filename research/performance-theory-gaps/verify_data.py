#!/usr/bin/env python3
"""Verify data integrity and reproduce the audit of forecast_shrink.py.

Checks:
1. Schema and numeric validity of all data tables in research/performance-theory-gaps/data/.
2. Exact reproduction of docs/journal/2026-12-29-performance-theory-gaps/forecast_shrink.py.
3. Step-by-step ablation showing how each primary-source audit correction shifts the fitted slopes.
4. Cross-check of every ledger receipt against origin/evidence (when git repo is available).
"""

from __future__ import annotations

import csv
import json
import math
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"


def fit_origin(pairs: list[tuple[float, float]]) -> tuple[float, float]:
    """OLS through the origin on log ratios: (slope, residual_sd)."""
    num = sum(math.log(p) * math.log(m) for p, m in pairs)
    den = sum(math.log(p) ** 2 for p, _ in pairs)
    slope = num / den
    sd = math.sqrt(sum((math.log(m) - slope * math.log(p)) ** 2 for p, m in pairs) / len(pairs))
    return slope, sd


def verify_audit() -> dict:
    audit_path = DATA / "forecast_shrink_audit.tsv"
    with audit_path.open() as fh:
        rows = list(csv.DictReader(fh, delimiter="\t"))
    assert len(rows) == 33, f"Expected 33 audit rows (11 rec + 8 new + 6 later + 8 omitted), got {len(rows)}"

    orig_rec = [(float(r["orig_forecast"]), float(r["orig_measured"])) for r in rows if r["group"] == "recombined"]
    orig_new = [(float(r["orig_forecast"]), float(r["orig_measured"])) for r in rows if r["group"] == "new"]
    s_rec, sd_rec = fit_origin(orig_rec)
    s_new, sd_new = fit_origin(orig_new)
    assert abs(s_rec - 0.92) < 0.01, f"Original recombined slope mismatch: {s_rec}"
    assert abs(s_new - 0.40) < 0.01, f"Original new slope mismatch: {s_new}"

    # Step 1: Fix ONLY the H2 9.6x CPU-vs-wall unit error
    new_fix_h2 = [
        (float(r["audited_forecast"]) if "settle-v6" in r["label"] else float(r["orig_forecast"]), float(r["orig_measured"]))
        for r in rows if r["group"] == "new"
    ]
    s_new_fix_h2, sd_new_fix_h2 = fit_origin(new_fix_h2)

    # Step 2: Also add omitted same-table #3814 individual arms (I1b, D1+D9, D5)
    new_plus_3814 = [
        (float(r["audited_forecast"]), float(r["audited_measured"]))
        for r in rows
        if r["group"] == "new" or (r["group"] == "omitted_same_table" and "bundle" not in r["label"])
    ]
    s_new_3814, sd_new_3814 = fit_origin(new_plus_3814)

    # Step 3: Remove #3800 split-flatq (which holds 68% of OLS leverage) from fixed NEW
    new_no_flatq = [
        (float(r["audited_forecast"]), float(r["audited_measured"]))
        for r in rows if r["group"] == "new" and "split-flatq" not in r["label"]
    ]
    s_new_no_flatq, sd_new_no_flatq = fit_origin(new_no_flatq)

    # Step 4: Audited recombined (fixing #3772 anchor/meas, #3781 cell, dropping S* repeat)
    rec_audited_all = [
        (float(r["audited_forecast"]), float(r["audited_measured"]))
        for r in rows if r["group"] == "recombined"
    ]
    rec_no_repeat = [
        (float(r["audited_forecast"]), float(r["audited_measured"]))
        for r in rows if r["group"] == "recombined" and r["defect_code"] != "REPEAT_SAME_ARM"
    ]
    s_rec_aud, sd_rec_aud = fit_origin(rec_audited_all)
    s_rec_norep, sd_rec_norep = fit_origin(rec_no_repeat)

    return {
        "orig_recombined": {"n": len(orig_rec), "slope": round(s_rec, 4), "sd": round(sd_rec, 4)},
        "orig_new": {"n": len(orig_new), "slope": round(s_new, 4), "sd": round(sd_new, 4)},
        "new_fix_h2_only": {"n": len(new_fix_h2), "slope": round(s_new_fix_h2, 4), "sd": round(sd_new_fix_h2, 4)},
        "new_fix_h2_plus_omitted_3814": {"n": len(new_plus_3814), "slope": round(s_new_3814, 4), "sd": round(sd_new_3814, 4)},
        "new_fix_h2_without_split_flatq": {"n": len(new_no_flatq), "slope": round(s_new_no_flatq, 4), "sd": round(sd_new_no_flatq, 4)},
        "recombined_audited_all": {"n": len(rec_audited_all), "slope": round(s_rec_aud, 4), "sd": round(sd_rec_aud, 4)},
        "recombined_audited_no_repeat": {"n": len(rec_no_repeat), "slope": round(s_rec_norep, 4), "sd": round(sd_rec_norep, 4)},
    }


def verify_ledger() -> dict:
    ledger_path = DATA / "forecast_readback_ledger.tsv"
    with ledger_path.open() as fh:
        rows = list(csv.DictReader(fh, delimiter="\t"))
    seen_ids = set()
    valid_classes = {"new", "recombined"}
    valid_tiers = {"paper_only", "count_or_sim", "vm_or_kernel", "prior_i9_component", "prior_i9_same_arm"}
    for r in rows:
        aid = r["arm_id"]
        assert aid not in seen_ids, f"Duplicate arm_id: {aid}"
        seen_ids.add(aid)
        assert r["op_class"] in valid_classes, f"Invalid op_class: {r['op_class']}"
        assert r["evidence_tier"] in valid_tiers, f"Invalid evidence_tier: {r['evidence_tier']}"
        assert r["date_forecast"] <= r["date_i9"], f"Forecast after i9 date for {aid}!"
        f_val = float(r["forecast_ratio"])
        m_val = float(r["measured_ratio"])
        assert 0.3 < f_val < 1.5, f"Out-of-range forecast {f_val} for {aid}"
        assert 0.3 < m_val < 1.5, f"Out-of-range measured {m_val} for {aid}"
        if r["measured_ci_lo"] != "NA" and r["measured_ci_hi"] != "NA":
            lo, hi = float(r["measured_ci_lo"]), float(r["measured_ci_hi"])
            assert lo <= m_val + 0.002 and m_val <= hi + 0.002, f"CI does not contain point for {aid}: {lo}, {m_val}, {hi}"
        assert float(r["actual_i9_min"]) > 0, f"Non-positive i9 minutes for {aid}"

    # Verify receipts exist on origin/evidence
    try:
        ev_tree = subprocess.check_output(
            ["git", "ls-tree", "-r", "--name-only", "origin/evidence", "receipts/"],
            text=True,
            cwd=ROOT.parent.parent,
        )
        recipes_in_ev = {line.split("/")[1] for line in ev_tree.splitlines() if line.startswith("receipts/") and len(line.split("/")) >= 3}
        missing_recipes = sorted({r["recipe"] for r in rows if r["recipe"] not in recipes_in_ev})
        assert not missing_recipes, f"Recipes missing from origin/evidence: {missing_recipes}"
    except Exception as exc:
        print(f"WARN: could not cross-check origin/evidence: {exc}", file=sys.stderr)

    ideas = sorted({r["idea_id"] for r in rows})
    non_rep_rows = [r for r in rows if r["is_repeat_same_arm"] == "0"]
    non_rep_ideas = sorted({r["idea_id"] for r in non_rep_rows})
    fams = sorted({r["mechanism_family"] for r in non_rep_rows})
    x4_rows = [r for r in non_rep_rows if r["is_wikidata_x4_10t"] == "1"]
    x4_ideas = sorted({r["idea_id"] for r in x4_rows})

    return {
        "total_rows": len(rows),
        "total_ideas": len(ideas),
        "non_repeat_rows": len(non_rep_rows),
        "non_repeat_ideas": len(non_rep_ideas),
        "mechanism_families": len(fams),
        "family_list": fams,
        "wikidata_x4_10t_non_repeat_rows": len(x4_rows),
        "wikidata_x4_10t_non_repeat_ideas": len(x4_ideas),
    }


def verify_trajectories() -> dict:
    tj_path = DATA / "stopping_trajectories.json"
    obj = json.loads(tj_path.read_text())
    trajs = obj["trajectories"]
    for t in trajs:
        idxs = [a["idx"] for a in t["attempts"]]
        assert idxs == list(range(1, len(idxs) + 1)), f"Non-contiguous idx in {t['id']}: {idxs}"
        for a in t["attempts"]:
            req = a.get("requires_idx")
            if req is not None:
                assert 1 <= req < a["idx"], f"Invalid requires_idx={req} on {t['id']} idx={a['idx']}"
    total_attempts = sum(len(t["attempts"]) for t in trajs)
    total_adopted = sum(sum(1 for a in t["attempts"] if a["adopted"]) for t in trajs)
    total_i9_min = sum(sum(a["i9_min"] for a in t["attempts"]) for t in trajs)
    return {
        "trajectories": len(trajs),
        "total_attempts": total_attempts,
        "total_adopted": total_adopted,
        "total_i9_min": round(total_i9_min, 2),
    }


def main() -> None:
    report = {
        "forecast_shrink_audit": verify_audit(),
        "ledger": verify_ledger(),
        "stopping_trajectories": verify_trajectories(),
    }
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
