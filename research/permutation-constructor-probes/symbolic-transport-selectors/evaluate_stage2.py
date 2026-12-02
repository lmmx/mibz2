#!/usr/bin/env python3
"""Stage 2 strict C2 evaluator & held-out cost-model discriminator.

Reads:
  - data/stage1_cost_models.json (frozen on training split BEFORE held-out runs)
  - data/stage2_cost_heldout.tsv (strictly held-out per-block C/E observations)
  - data/confirm_{baseline,native}_summary.tsv & _repeats.tsv
  - data/guards_{baseline,native}_summary.tsv
  - data/synthetic_families.json

Pure Python 3 standard library only.
"""

from __future__ import annotations

import csv
import json
import math
from pathlib import Path
from typing import Dict, List, Tuple

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"


def median_float(xs: List[float]) -> float:
    s = sorted(xs)
    n = len(s)
    return s[n // 2] if n % 2 == 1 else 0.5 * (s[n // 2 - 1] + s[n // 2])


def eval_cost_model_rows(X: List[List[float]], m: dict) -> List[float]:
    coeffs = m["coeffs"]
    if m["tied_groups"] is None:
        terms = m["terms"]
        return [sum(coeffs[i] * row[terms[i]] for i in range(len(terms))) for row in X]
    grps = m["tied_groups"]
    return [sum(coeffs[i] * sum(row[t] for t in grps[i]) for i in range(len(grps))) for row in X]


def evaluate_heldout_cost_models() -> List[str]:
    models_path = DATA / "stage1_cost_models.json"
    held_path = DATA / "stage2_cost_heldout.tsv"
    if not models_path.exists() or not held_path.exists():
        return ["[WARN] Missing cost model files"]

    models = json.loads(models_path.read_text())
    rows = []
    with held_path.open("r", newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if int(r["used_lf"]) == 0:
                rows.append(r)

    X_c: List[List[float]] = []
    X_e: List[List[float]] = []
    c_y: List[float] = []
    e_y: List[float] = []
    for r in rows:
        n_mb = float(r["n"]) / 1e6
        r_m = float(r["r"]) / 1e6
        rn = float(r["r_over_n"])
        pre_m = float(r["prescore_ops"]) / 1e6
        smat_m = float(r["segs_mat"]) / 1e6
        bw_m = float(r["base_writes"]) / 1e6
        dw_k = float(r["dict_words"]) / 1e3
        vis_m = float(r["visits"]) / 1e6
        sb_m = float(r["short_bytes"]) / 1e6
        lit_m = max(0.0, n_mb - sb_m)
        X_c.append([n_mb, r_m, pre_m, smat_m, bw_m, dw_k, smat_m * rn, pre_m * rn])
        X_e.append([vis_m, n_mb, sb_m, lit_m, vis_m * math.log2(dw_k * 1000.0 + 2.0) / 10.0, vis_m * rn])
        c_y.append(float(r["c_ms"]))
        e_y.append(float(r["e_ms"]))

    lines = ["=== RULE C: Strictly Held-Out Symbolic Cost-Model Discrimination ==="]
    for target, X, y in [("C_ms", X_c, c_y), ("E_ms", X_e, e_y)]:
        info = models[target]
        base = info["n_baseline"]
        p_base = eval_cost_model_rows(X, base)
        mape_base = median_float([abs(p - a) / max(a, 1e-6) for p, a in zip(p_base, y)])
        lines.append(f"\n--- Held-out {target} (n_obs={len(rows)}, 134 unseen real blocks x 6 arms) ---")
        lines.append(f"  [n_MB baseline] {base['expr']} | train_MAPE={100*base['train_mape']:.2f}% -> HELDOUT_MAPE={100*mape_base:.2f}%")
        preds_top = []
        for idx, m in enumerate(info["top_models"], 1):
            pm = eval_cost_model_rows(X, m)
            preds_top.append((m, pm))
            hm = median_float([abs(p - a) / max(a, 1e-6) for p, a in zip(pm, y)])
            # Per-corpus held-out MAPE
            by_corp: Dict[str, List[float]] = {}
            for r_row, p, a in zip(rows, pm, y):
                by_corp.setdefault(r_row["corpus"], []).append(abs(p - a) / max(a, 1e-6))
            c_str = " ".join(f"{k}:{100*median_float(v):.1f}%" for k, v in sorted(by_corp.items()))
            lines.append(
                f"  #{idx} P={100*m['posterior_prob']:.1f}%: {m['expr']} | "
                f"train={100*m['train_mape']:.2f}% -> HELDOUT_MAPE={100*hm:.2f}% ({c_str})"
            )

        # Max divergence among top 4 competing models on strictly held-out data + who won on the diverging point!
        max_div = 0.0
        best_disc = None
        for i in range(min(4, len(preds_top))):
            m1, p1 = preds_top[i]
            for j in range(i + 1, min(4, len(preds_top))):
                m2, p2 = preds_top[j]
                for ri in range(len(y)):
                    rd = abs(p1[ri] - p2[ri]) / max(0.5 * (p1[ri] + p2[ri]), 0.1)
                    if rd > max_div:
                        max_div = rd
                        e1 = abs(p1[ri] - y[ri]) / max(y[ri], 1e-6)
                        e2 = abs(p2[ri] - y[ri]) / max(y[ri], 1e-6)
                        best_disc = (
                            f"rel_div={100*rd:.1f}% on ({rows[ri]['corpus']}[{rows[ri]['blk_idx']}], {rows[ri]['arm']}): "
                            f"actual={y[ri]:.3f}ms | M{i+1}={p1[ri]:.3f}ms (err {100*e1:.1f}%) vs M{j+1}={p2[ri]:.3f}ms (err {100*e2:.1f}%)"
                        )
        lines.append(f"  [Held-out Discriminating Point]: {best_disc}")
    return lines


def load_summary(path: Path) -> Dict[Tuple[str, str, str], dict]:
    out = {}
    with path.open("r", newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            out[(r["corpus"], r["cache"], r["arm"])] = {
                "n_bytes": int(r["n_bytes"]),
                "visits": int(r["visits"]),
                "vis_over_n": float(r["vis_over_n"]),
                "segs_mat": int(r["segs_mat"]),
                "persist_mb": float(r["persist_mb"]),
                "peak_mb": float(r["peak_scratch_mb"]),
                "c_med": float(r["c_med_ms"]),
                "e_med": float(r["e_med_ms"]),
                "ce_med": float(r["ce_med_ms"]),
                "ce_min": float(r["ce_min_ms"]),
                "ce_max": float(r["ce_max_ms"]),
                "spread": float(r["ce_spread"]),
                "wall_med": float(r["wall_med_ms"]),
                "exact_ok": int(r["exact_ok"]),
            }
    return out


def load_c_minmax(rep_path: Path) -> Dict[Tuple[str, str, str], Tuple[float, float]]:
    buckets: Dict[Tuple[str, str, str], List[float]] = {}
    with rep_path.open("r", newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            buckets.setdefault((r["corpus"], r["cache"], r["arm"]), []).append(float(r["c_cpu_ms"]))
    return {k: (min(v), max(v)) for k, v in buckets.items()}


def evaluate_confirm_tables() -> List[str]:
    lines = ["\n=== RULES A, B & D: Strictly Held-Out Confirmation Audit ==="]
    for build_tag in ("baseline", "native"):
        sp = DATA / f"confirm_{build_tag}_summary.tsv"
        rp = DATA / f"confirm_{build_tag}_repeats.tsv"
        if not sp.exists():
            continue
        sm = load_summary(sp)
        c_mm = load_c_minmax(rp)
        lines.append(f"\n--- Confirmation ({build_tag}) ---")
        corpora = sorted({k[0] for k in sm})
        arms = sorted({k[2] for k in sm})
        challengers = [a for a in arms if not a.startswith("ctrl_")]
        for corp in corpora:
            for cache in ("WARM", "COLD_64M"):
                v4 = sm[(corp, cache, "ctrl_v4_weiner_k6")]
                fl4 = sm[(corp, cache, "ctrl_fl_online_4lane")]
                lf8 = sm[(corp, cache, "ctrl_lf_online_8lane")]
                v6b = sm[(corp, cache, "ctrl_v6b_lf2_8lane")]
                ship = sm[(corp, cache, "ctrl_mibz2_shipped")]
                valid = "VALID" if fl4["spread"] <= 1.25 else f"VOID({fl4['spread']:.3f})"
                lines.append(
                    f"  [{corp} | {cache} | {valid}] ctrl_v4: C={v4['c_med']:.1f} E={v4['e_med']:.1f} CE={v4['ce_med']:.1f} segs={v4['segs_mat']:,} vis/n={v4['vis_over_n']:.4f} | "
                    f"fl4={fl4['ce_med']:.1f} lf8={lf8['ce_med']:.1f} v6b={v6b['ce_med']:.1f} ship={ship['ce_med']:.1f}"
                )
                v4_cmin, v4_cmax = c_mm[(corp, cache, "ctrl_v4_weiner_k6")]
                v4_red = max(1.0 - v4["vis_over_n"], 1e-9)
                for ch in challengers:
                    r = sm[(corp, cache, ch)]
                    ch_cmin, ch_cmax = c_mm[(corp, cache, ch)]
                    c_ratio = r["c_med"] / max(v4["c_med"], 1e-6)
                    c_zo = "FAST" if ch_cmax < v4_cmin else ("SLOW" if ch_cmin > v4_cmax else "OVLP")
                    ce_v4 = r["ce_med"] / max(v4["ce_med"], 1e-6)
                    ce_v4_zo = "FAST" if r["ce_max"] < v4["ce_min"] else ("SLOW" if r["ce_min"] > v4["ce_max"] else "OVLP")
                    ce_fl4 = r["ce_med"] / max(fl4["ce_med"], 1e-6)
                    ce_fl4_zo = "FAST" if r["ce_max"] < fl4["ce_min"] else ("SLOW" if r["ce_min"] > fl4["ce_max"] else "OVLP")
                    ce_v6b = r["ce_med"] / max(v6b["ce_med"], 1e-6)
                    seg_cut = 100.0 * (1.0 - r["segs_mat"] / max(v4["segs_mat"], 1))
                    vis_ret = 100.0 * (1.0 - r["vis_over_n"]) / v4_red
                    lines.append(
                        f"    {ch:26s}: C={r['c_med']:6.1f} ({c_ratio:.3f}x v4 {c_zo}) E={r['e_med']:5.1f} CE={r['ce_med']:6.1f} "
                        f"({ce_v4:.3f}x v4 {ce_v4_zo}, {ce_fl4:.3f}x fl4 {ce_fl4_zo}, {ce_v6b:.3f}x v6b) | "
                        f"segs_cut={seg_cut:5.1f}% vis_ret={vis_ret:5.1f}% peak={r['peak_mb']:.2f}MB"
                    )
    return lines


def evaluate_guards_tables() -> List[str]:
    lines = ["\n=== RULE D: Synthetic Guard Suite Audit (guard_random, guard_runs, guard_periodic) ==="]
    for build_tag in ("baseline", "native"):
        sp = DATA / f"guards_{build_tag}_summary.tsv"
        if not sp.exists():
            continue
        sm = load_summary(sp)
        lines.append(f"\n--- Guards ({build_tag}) ---")
        corpora = sorted({k[0] for k in sm})
        arms = sorted({k[2] for k in sm})
        challengers = [a for a in arms if not a.startswith("ctrl_")]
        for corp in corpora:
            for cache in ("WARM", "COLD_64M"):
                fl4 = sm[(corp, cache, "ctrl_fl_online_4lane")]
                v4 = sm[(corp, cache, "ctrl_v4_weiner_k6")]
                v6b = sm[(corp, cache, "ctrl_v6b_lf2_8lane")]
                lines.append(
                    f"  [{corp} | {cache}] fl4: C={fl4['c_med']:.2f} CE={fl4['ce_med']:.2f} | "
                    f"v4: C={v4['c_med']:.2f} CE={v4['ce_med']:.2f} segs={v4['segs_mat']:,} | "
                    f"v6b: CE={v6b['ce_med']:.2f}"
                )
                for ch in challengers:
                    r = sm[(corp, cache, ch)]
                    c_fl4 = r["c_med"] / max(fl4["c_med"], 1e-6)
                    ce_v4 = r["ce_med"] / max(v4["ce_med"], 1e-6)
                    lines.append(
                        f"    {ch:26s}: C={r['c_med']:6.2f} ({c_fl4:.2f}x fl4) E={r['e_med']:5.2f} "
                        f"CE={r['ce_med']:6.2f} ({ce_v4:.2f}x v4) segs={r['segs_mat']:,} vis/n={r['vis_over_n']:.4f} exact={r['exact_ok']}"
                    )
    return lines


def evaluate_synthetic_discrimination() -> List[str]:
    fam_path = DATA / "synthetic_families.json"
    if not fam_path.exists():
        return []
    fams = json.loads(fam_path.read_text())
    lines = ["\n=== SYNTHETIC CONTROLLED DISCRIMINATION (E1a vs E1b vs E2) ==="]
    preds = [
        ("KappaGte:16:1 (uses m=r_c+h_c)", lambda o, rc, hc, m: o >= 16 * m),
        ("RcKappaGte:16:1 (ablation r_c-only)", lambda o, rc, hc, m: o >= 16 * rc),
        ("HcEqZero (Corollary 1)", lambda o, rc, hc, m: hc == 0),
        ("HcLteMcRatio:1:2 (h_c <= m/2)", lambda o, rc, hc, m: 2 * hc <= m),
        ("HcLteRcRatio:1:1 (h_c <= r_c)", lambda o, rc, hc, m: hc <= rc),
    ]
    for pname, fn in preds:
        res = []
        for fnm in ("E1a_run_fragmented", "E1b_boundary_shredded", "E2_nonmonotone_kappa"):
            info = fams[fnm]
            ok = fn(info["occ_cu"], info["r_c"], info["h_c"], info["m_cu"])
            res.append(f"{fnm.split('_')[0]}={'KEEP' if ok else 'PRUNE'}")
        lines.append(f"  {pname:36s}: " + " | ".join(res))
    return lines


def main() -> None:
    out = (
        evaluate_heldout_cost_models()
        + evaluate_confirm_tables()
        + evaluate_guards_tables()
        + evaluate_synthetic_discrimination()
    )
    text = "\n".join(out) + "\n"
    print(text)
    (DATA / "stage2_audit.txt").write_text(text)


if __name__ == "__main__":
    main()
