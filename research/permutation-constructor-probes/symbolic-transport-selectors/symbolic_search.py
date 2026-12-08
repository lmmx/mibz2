#!/usr/bin/env python3
"""Stage 1: Transferable symbolic search mechanisms (Case & Danger 2026) applied to
mibz2 child-specific transport geometry (m(cu) = r_c(I(u)) + h_c(u)):

  1A. Exact Bongard-style 1- and 2-clause symbolic selector induction
      (bitmask-aggregated over all 2.68M training child nodes, exact to the last bit)
      on strict training split ONLY.
  1B. Execution-guided 5-island evolutionary search over the small exact
      permutation-construction DSL, using the compiled Rust binary as exact oracle
      and Condensation (paid cost + simplicity + invariance) scoring, plus
      approximate Bayesian posterior with Dirichlet out-of-model mass.
  1C. AlexNot-ODE-style symbolic regression for competing constructor (C) and
      consumer (E) cost models, approximate Bayesian posterior, and optimal
      discriminating experiment design.

Pure Python 3 standard library only (zero external dependencies). Deterministic seed=20261202.
"""

from __future__ import annotations

import csv
import json
import math
import random
import subprocess
import sys
import tempfile
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Tuple

ROOT = Path(__file__).resolve().parent
BIN = ROOT / "target" / "release" / "symbolic-transport-selectors"
CORPORA_DIR = Path("/tmp/sts-corpora")
TRAIN_CHILDREN_TSV = Path("/tmp/sts-train-children.tsv")
DATA_DIR = ROOT / "data"


# ==============================================================================
# PART 1A: EXACT BITMASK-AGGREGATED BONGARD SELECTOR INDUCTION (STDLIB ONLY)
# ==============================================================================

# (spec_str, is_scale_invariant, uses_hc, is_ablation_only)
BONGARD_ATOM_META = [
    # Scale-invariant dimensionless transport predicates (lowest complexity prior)
    ("KappaGte:2:1", True, True, False),
    ("KappaGte:3:1", True, True, False),
    ("KappaGte:4:1", True, True, False),
    ("KappaGte:3:2", True, True, False),
    ("HcEqZero", True, True, False),
    ("HcLteRcRatio:1:1", True, True, False),
    ("HcLteRcRatio:1:2", True, True, False),
    ("HcLteMcRatio:1:2", True, True, False),
    ("HcLteMcRatio:1:3", True, True, False),
    ("HcLteMcRatio:2:3", True, True, False),
    ("DepthKappaGte:3:2:1", True, True, False),
    ("DepthKappaGte:3:3:1", True, True, False),
    ("DepthKappaGte:3:4:1", True, True, False),
    ("DepthKappaGte:4:3:1", True, True, False),
    ("DepthKappaGte:4:4:1", True, True, False),
    ("DepthHcLteMcRatio:3:1:2", True, True, False),
    ("DepthGainMinusSegGte:3:4", True, True, False),
    ("DepthGainMinusSegGte:3:6", True, True, False),
    ("DepthGainMinusSegGte:3:8", True, True, False),
    ("GainMinusSegGte:3:0", True, True, False),
    ("GainMinusSegGte:4:0", True, True, False),
    ("GainMinusSegGte:6:0", True, True, False),
    ("GainMinusSegGte:8:0", True, True, False),
    ("OccShareGte:1:16", True, False, False),
    ("OccShareGte:1:8", True, False, False),
    ("OccShareGte:1:4", True, False, False),
    # Scale-dependent hardcoded thresholds (higher literal penalty, AlexNot Section 3.4)
    ("OccGte:16", False, False, False),
    ("OccGte:32", False, False, False),
    ("OccGte:64", False, False, False),
    ("OccGte:128", False, False, False),
    ("DepthOccGte:3:32", False, False, False),
    ("DepthOccGte:3:64", False, False, False),
    ("DepthOccGte:4:64", False, False, False),
    ("DepthOccGte:4:128", False, False, False),
    ("GainMinusSegGte:4:64", False, True, False),
    ("GainMinusSegGte:4:128", False, True, False),
    ("GainMinusSegGte:6:128", False, True, False),
    # Causal ablation atoms (r_c only, ignoring h_c!)
    ("RcKappaGte:2:1", True, False, True),
    ("RcKappaGte:3:1", True, False, True),
    ("RcKappaGte:4:1", True, False, True),
    ("DepthRcKappaGte:3:3:1", True, False, True),
    # Scale-invariant block-length ratios (AlexNot scene_prop_coincidence replacing hardcoded OccGte)
    ("OccPerNRatio:1:4096", True, False, False),
    ("OccPerNRatio:1:8192", True, False, False),
    ("OccPerNRatio:1:16384", True, False, False),
]


def eval_row_bitmask(k: int, occ: int, rc: int, hc: int, mc: int, p_occ: int, n_blk: int) -> int:
    """Evaluate all 44 Bongard atoms on one child record into a single 44-bit int."""
    gain = occ * (k - 1)
    m = 0
    if occ >= 2 * mc: m |= 1 << 0
    if occ >= 3 * mc: m |= 1 << 1
    if occ >= 4 * mc: m |= 1 << 2
    if occ * 2 >= 3 * mc: m |= 1 << 3
    if hc == 0: m |= 1 << 4
    if hc <= rc: m |= 1 << 5
    if hc * 2 <= rc: m |= 1 << 6
    if hc * 2 <= mc: m |= 1 << 7
    if hc * 3 <= mc: m |= 1 << 8
    if hc * 3 <= 2 * mc: m |= 1 << 9
    if k < 3 or occ >= 2 * mc: m |= 1 << 10
    if k < 3 or occ >= 3 * mc: m |= 1 << 11
    if k < 3 or occ >= 4 * mc: m |= 1 << 12
    if k < 4 or occ >= 3 * mc: m |= 1 << 13
    if k < 4 or occ >= 4 * mc: m |= 1 << 14
    if k < 3 or hc * 2 <= mc: m |= 1 << 15
    if k < 3 or gain >= 4 * mc: m |= 1 << 16
    if k < 3 or gain >= 6 * mc: m |= 1 << 17
    if k < 3 or gain >= 8 * mc: m |= 1 << 18
    if gain >= 3 * mc: m |= 1 << 19
    if gain >= 4 * mc: m |= 1 << 20
    if gain >= 6 * mc: m |= 1 << 21
    if gain >= 8 * mc: m |= 1 << 22
    if occ * 16 >= p_occ: m |= 1 << 23
    if occ * 8 >= p_occ: m |= 1 << 24
    if occ * 4 >= p_occ: m |= 1 << 25
    if occ >= 16: m |= 1 << 26
    if occ >= 32: m |= 1 << 27
    if occ >= 64: m |= 1 << 28
    if occ >= 128: m |= 1 << 29
    if k < 3 or occ >= 32: m |= 1 << 30
    if k < 3 or occ >= 64: m |= 1 << 31
    if k < 4 or occ >= 64: m |= 1 << 32
    if k < 4 or occ >= 128: m |= 1 << 33
    if gain >= 4 * mc + 64: m |= 1 << 34
    if gain >= 4 * mc + 128: m |= 1 << 35
    if gain >= 6 * mc + 128: m |= 1 << 36
    if occ >= 2 * rc: m |= 1 << 37
    if occ >= 3 * rc: m |= 1 << 38
    if occ >= 4 * rc: m |= 1 << 39
    if k < 3 or occ >= 3 * rc: m |= 1 << 40
    if occ * 4096 >= n_blk: m |= 1 << 41
    if occ * 8192 >= n_blk: m |= 1 << 42
    if occ * 16384 >= n_blk: m |= 1 << 43
    return m


def run_bongard_induction(path: Path) -> Tuple[List[dict], List[str]]:
    """Exact single-pass bitmask-aggregated Bongard 1- and 2-clause induction."""
    # Track per-slice bitmask histograms for ingroup (subtree_in_top_d==1) and outgroup (==0)
    slice_names = ("open_train", "dense_train", "joint_train")
    in_hist: Dict[str, Dict[int, int]] = {s: defaultdict(int) for s in slice_names}
    out_hist: Dict[str, Dict[int, int]] = {s: defaultdict(int) for s in slice_names}
    stats = {
        s: {"n": 0, "in_n": 0, "out_n": 0, "m_tot": 0, "rc_tot": 0, "hc_tot": 0, "wasted_segs": 0, "in_gain": 0}
        for s in slice_names
    }

    with path.open("r", newline="") as f:
        header = f.readline()
        assert header.startswith("corpus\t")
        for line in f:
            parts = line.split("\t")
            corp = parts[0]
            n_blk = int(parts[2])
            k = int(parts[4])
            occ = int(parts[5])
            rc = int(parts[6])
            hc = int(parts[7])
            mc = int(parts[8])
            p_occ = int(parts[9])
            sub_in = int(parts[13])
            sub_gain = int(parts[15])

            mask = eval_row_bitmask(k, occ, rc, hc, mc, p_occ, n_blk)
            targets = ("open_train", "joint_train") if corp == "wikidata_train" else ("dense_train", "joint_train")
            for s in targets:
                st = stats[s]
                st["n"] += 1
                st["m_tot"] += mc
                st["rc_tot"] += rc
                st["hc_tot"] += hc
                if sub_in == 1:
                    st["in_n"] += 1
                    st["in_gain"] += sub_gain
                    in_hist[s][mask] += sub_gain
                else:
                    st["out_n"] += 1
                    st["wasted_segs"] += mc
                    out_hist[s][mask] += mc

    log_lines: List[str] = ["=== PART 1A: Exact Bongard-Style Non-Materialising Selector Induction (Train Split Only) ==="]
    top_gates_for_search: List[dict] = []
    n_atoms = len(BONGARD_ATOM_META)

    for s in slice_names:
        st = stats[s]
        log_lines.append(
            f"[census:{s}] children={st['n']:,} (ingroup={st['in_n']:,}, outgroup={st['out_n']:,}) | "
            f"m_total={st['m_tot']:,} = r_c({st['rc_tot']:,}, {100*st['rc_tot']/st['m_tot']:.1f}%) + "
            f"h_c({st['hc_tot']:,}, {100*st['hc_tot']/st['m_tot']:.1f}%) | "
            f"outgroup_wasted_segs={st['wasted_segs']:,} ({100*st['wasted_segs']/st['m_tot']:.1f}%) | "
            f"unique_masks=({len(in_hist[s])},{len(out_hist[s])})"
        )

    for s in slice_names:
        in_items = list(in_hist[s].items())
        out_items = list(out_hist[s].items())
        in_tot = float(stats[s]["in_gain"]) + 1e-9
        out_tot = float(stats[s]["wasted_segs"]) + 1e-9

        # Precompute bit-indexed lists for fast exact 1- and 2-clause evaluation
        in_by_bit: List[List[Tuple[int, int]]] = [[] for _ in range(n_atoms)]
        out_by_bit: List[List[Tuple[int, int]]] = [[] for _ in range(n_atoms)]
        in_single = [0] * n_atoms
        out_single = [0] * n_atoms

        for mask, w in in_items:
            m = mask
            while m:
                lsb = m & -m
                b = lsb.bit_length() - 1
                in_single[b] += w
                in_by_bit[b].append((mask, w))
                m ^= lsb
        for mask, w in out_items:
            m = mask
            while m:
                lsb = m & -m
                b = lsb.bit_length() - 1
                out_single[b] += w
                out_by_bit[b].append((mask, w))
                m ^= lsb

        candidates = []
        # 1-clause candidates
        for i in range(n_atoms):
            spec_i, inv_i, uses_hc_i, abl_i = BONGARD_ATOM_META[i]
            recall = in_single[i] / in_tot
            segs_saved = 1.0 - (out_single[i] / out_tot)
            lit_pen = 0.0 if inv_i else 0.04
            cond_score = recall + 0.60 * segs_saved - 0.03 * 1 - lit_pen
            candidates.append({
                "slice": s,
                "c1": spec_i,
                "c2": "Always",
                "clauses": 1,
                "invariant": inv_i,
                "uses_hc": uses_hc_i,
                "ablation_only": abl_i,
                "gain_recall": recall,
                "segs_saved": segs_saved,
                "score": cond_score,
            })

        # 2-clause conjunctions (normal atoms only)
        for i in range(n_atoms):
            if BONGARD_ATOM_META[i][3]:
                continue
            in_i = in_by_bit[i]
            out_i = out_by_bit[i]
            for j in range(i + 1, n_atoms):
                if BONGARD_ATOM_META[j][3]:
                    continue
                bit_j = 1 << j
                in_ij = sum(w for mask, w in in_i if mask & bit_j)
                out_ij = sum(w for mask, w in out_i if mask & bit_j)
                recall = in_ij / in_tot
                segs_saved = 1.0 - (out_ij / out_tot)
                inv_both = BONGARD_ATOM_META[i][1] and BONGARD_ATOM_META[j][1]
                lit_pen = (0.0 if BONGARD_ATOM_META[i][1] else 0.04) + (0.0 if BONGARD_ATOM_META[j][1] else 0.04)
                cond_score = recall + 0.60 * segs_saved - 0.03 * 2 - lit_pen
                candidates.append({
                    "slice": s,
                    "c1": BONGARD_ATOM_META[i][0],
                    "c2": BONGARD_ATOM_META[j][0],
                    "clauses": 2,
                    "invariant": inv_both,
                    "uses_hc": BONGARD_ATOM_META[i][2] or BONGARD_ATOM_META[j][2],
                    "ablation_only": False,
                    "gain_recall": recall,
                    "segs_saved": segs_saved,
                    "score": cond_score,
                })

        candidates.sort(key=lambda x: -x["score"])
        normal = [c for c in candidates if not c["ablation_only"]]
        abls = [c for c in candidates if c["ablation_only"]]

        log_lines.append(f"\n--- Top Bongard Gates ({s}) ---")
        for rank, c in enumerate(normal[:8], 1):
            log_lines.append(
                f"  #{rank} [{c['c1']} & {c['c2']}] score={c['score']:.4f} | "
                f"gain_recall={100*c['gain_recall']:.2f}% | wasted_segs_pruned={100*c['segs_saved']:.2f}% | "
                f"inv={c['invariant']} uses_hc={c['uses_hc']}"
            )
            if rank <= 4:
                top_gates_for_search.append(c)

        log_lines.append(f"  [Causal Ablation r_c-only ({s})]:")
        for c in abls[:4]:
            log_lines.append(
                f"    [{c['c1']}] score={c['score']:.4f} | gain_recall={100*c['gain_recall']:.2f}% | "
                f"wasted_segs_pruned={100*c['segs_saved']:.2f}%"
            )

    return top_gates_for_search, log_lines


# ==============================================================================
# PART 1B: EXECUTION-GUIDED 5-ISLAND EVOLUTIONARY DSL SEARCH
# ==============================================================================

@dataclass(frozen=True)
class ProgramKey:
    rep: str
    c1: str
    c2: str
    score: str
    max_k: int
    tau: int
    dict_budget: int
    bail_r_milli: int = 850

    def canonical(self) -> "ProgramKey":
        a, b = self.c1, self.c2
        if a == "Always" and b != "Always":
            a, b = b, "Always"
        elif a != "Always" and b != "Always" and a > b:
            a, b = b, a
        return ProgramKey(self.rep, a, b, self.score, self.max_k, self.tau, self.dict_budget, self.bail_r_milli)

    def to_spec_line(self, name: str) -> str:
        return f"{name}\t{self.rep}\t{self.c1}\t{self.c2}\t{self.score}\t{self.max_k}\t{self.tau}\t{self.dict_budget}\t{self.bail_r_milli}"

    def complexity(self) -> float:
        cost = 1.0
        if self.rep.startswith("AdaptiveDispatch"):
            cost += 0.6
        clauses = [c for c in (self.c1, self.c2) if c != "Always"]
        cost += 0.5 * len(clauses)
        for c in clauses:
            if c.startswith(("OccGte", "DepthOccGte", "McLte", "HcLte:")):
                cost += 0.4
            elif ":" in c:
                cost += 0.15
        if self.score != "GainOnly":
            cost += 0.35
        return cost


def eval_dsl_batch(programs: List[Tuple[str, ProgramKey]]) -> Dict[str, Dict[str, dict]]:
    if not programs:
        return {}
    with tempfile.TemporaryDirectory(prefix="sts_dsl_") as td:
        spec_file = Path(td) / "spec.tsv"
        out_file = Path(td) / "out.tsv"
        lines = ["name\trep\tc1\tc2\tscore\tmax_k\ttau\tdict_budget\tbail_r_milli"]
        for name, pk in programs:
            lines.append(pk.to_spec_line(name))
        spec_file.write_text("\n".join(lines) + "\n")

        cmd = [
            "taskset", "-c", "0", str(BIN),
            "--stage", "dsl-eval",
            "--corpora", str(CORPORA_DIR),
            "--spec", str(spec_file),
            "--out", str(out_file),
        ]
        subprocess.run(cmd, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)

        results: Dict[str, Dict[str, dict]] = {}
        with out_file.open("r", newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                nm = row["name"]
                corp = row["corpus"]
                results.setdefault(nm, {})[corp] = {
                    "n_bytes": int(row["n_bytes"]),
                    "r_runs": int(row["r_runs"]),
                    "c_ms": float(row["c_cpu_ms"]),
                    "e_ms": float(row["e_cpu_ms"]),
                    "ce_ms": float(row["ce_cpu_ms"]),
                    "visits": int(row["visits"]),
                    "vis_over_n": float(row["vis_over_n"]),
                    "cov_pct": float(row["cov_pct"]),
                    "segs_mat": int(row["segs_mat"]),
                    "segs_pruned": int(row["segs_pruned"]),
                    "prescore_ops": int(row["prescore_ops"]),
                    "base_writes": int(row["base_writes"]),
                    "dict_words": int(row["dict_words"]),
                    "peak_mb": float(row["peak_scratch_mb"]),
                    "persist_mb": float(row["persist_mb"]),
                    "bailed": int(row["bailed"]),
                    "t_runs_ms": float(row["t_runs_ms"]),
                    "t_d1_ms": float(row["t_d1_ms"]),
                    "t_weiner_ms": float(row["t_weiner_ms"]),
                    "t_fill_ms": float(row["t_fill_ms"]),
                    "exact_ok": int(row["exact_ok"]),
                }
        return results


def score_program_islands(pk: ProgramKey, res: Dict[str, dict], ref_ce: Dict[str, float], ref_segs: Dict[str, float]) -> dict:
    exact_all = all(v["exact_ok"] == 1 for v in res.values())
    if not exact_all:
        return {"exact_ok": False, "joint_score": 1e9, "open_score": 1e9, "dense_score": 1e9, "pareto_score": 1e9, "guard_score": 1e9}

    r_open = res["wikidata_train"]["ce_ms"] / ref_ce["wikidata_train"]
    r_dense = (
        res["docs_md_train"]["ce_ms"] / ref_ce["docs_md_train"]
        + res["src_rs_train"]["ce_ms"] / ref_ce["src_rs_train"]
        + res["repo_json_train"]["ce_ms"] / ref_ce["repo_json_train"]
    ) / 3.0
    r_joint = 0.5 * r_open + 0.5 * r_dense

    if pk.rep == "FlPrescoreWeiner":
        seg_ratio = 0.5 * (res["wikidata_train"]["segs_mat"] / ref_segs["wikidata_train"]) + 0.5 * (
            (
                res["docs_md_train"]["segs_mat"] / ref_segs["docs_md_train"]
                + res["src_rs_train"]["segs_mat"] / ref_segs["src_rs_train"]
                + res["repo_json_train"]["segs_mat"] / ref_segs["repo_json_train"]
            )
            / 3.0
        )
        vis_pen = 0.5 * res["wikidata_train"]["vis_over_n"] + 0.5 * (
            (res["docs_md_train"]["vis_over_n"] + res["src_rs_train"]["vis_over_n"] + res["repo_json_train"]["vis_over_n"]) / 3.0
        )
        pareto_score = 0.55 * seg_ratio + 1.20 * vis_pen + 0.015 * pk.complexity()
    else:
        pareto_score = 10.0

    g_ce = res["guard_random"]["ce_ms"] / max(ref_ce["guard_random"], 1.0)
    guard_score = 0.5 * g_ce + 0.5 * r_joint + 0.015 * pk.complexity()
    comp_pen = 0.015 * pk.complexity()
    return {
        "exact_ok": True,
        "r_open": r_open,
        "r_dense": r_dense,
        "r_joint": r_joint,
        "joint_score": r_joint + comp_pen,
        "open_score": r_open + comp_pen,
        "dense_score": r_dense + comp_pen,
        "pareto_score": pareto_score,
        "guard_score": guard_score,
        "complexity": pk.complexity(),
    }


def run_island_dsl_search(bongard_gates: List[dict]) -> Tuple[List[dict], List[str]]:
    rng = random.Random(20261202)
    log_lines = ["\n=== PART 1B: Execution-Guided 5-Island Evolutionary DSL Search (Train Split Only) ==="]

    bongard_pairs: List[Tuple[str, str]] = []
    seen_bp = set()
    for g in bongard_gates:
        pair = (g["c1"], g["c2"])
        if pair not in seen_bp:
            seen_bp.add(pair)
            bongard_pairs.append(pair)

    inv_atoms = [
        "KappaGte:2:1", "KappaGte:3:1", "KappaGte:4:1", "KappaGte:3:2",
        "HcEqZero", "HcLteRcRatio:1:1", "HcLteMcRatio:1:2", "HcLteMcRatio:2:3",
        "DepthKappaGte:3:2:1", "DepthKappaGte:3:3:1", "DepthKappaGte:3:4:1",
        "DepthKappaGte:4:3:1", "DepthGainMinusSegGte:3:4", "DepthGainMinusSegGte:3:6",
        "GainMinusSegGte:4:0", "GainMinusSegGte:6:0", "OccShareGte:1:8",
        "OccPerNRatio:1:4096", "OccPerNRatio:1:8192", "OccPerNRatio:1:16384",
    ]
    score_pool = [
        "GainOnly", "GainPerSeg", "GainMinusAlphaSeg:2", "GainMinusAlphaSeg:4",
        "GainMinusAlphaSeg:8", "GainKappaBlend:2", "GainKappaBlend:4",
        "GainKappaBlend:8", "GainHcPenalty:4", "GainSplitPenalty:2:4",
    ]
    rep_pool = [
        "FlPrescoreWeiner", "LfHot2",
        "AdaptiveDispatch:150", "AdaptiveDispatch:180", "AdaptiveDispatch:220",
    ]

    seed_specs: List[Tuple[str, ProgramKey]] = [
        ("seed_weiner_unpruned", ProgramKey("FlPrescoreWeiner", "Always", "Always", "GainOnly", 6, 4, 1792).canonical()),
        ("seed_lf_hot2", ProgramKey("LfHot2", "Always", "Always", "GainOnly", 2, 4, 1792).canonical()),
        ("seed_weiner_k4_t16", ProgramKey("FlPrescoreWeiner", "Always", "Always", "GainOnly", 4, 16, 1792).canonical()),
    ]
    for idx, (c1, c2) in enumerate(bongard_pairs[:6]):
        seed_specs.append((
            f"seed_bongard_{idx}",
            ProgramKey("FlPrescoreWeiner", c1, c2, "GainOnly", 6, 4, 1792).canonical(),
        ))

    population: Dict[ProgramKey, dict] = {}
    batch0: List[Tuple[str, ProgramKey]] = []
    for nm, pk in seed_specs:
        if pk not in population:
            batch0.append((nm, pk))
            population[pk] = {"name": nm, "key": pk, "gen": 0, "monkey": "seed"}

    res0 = eval_dsl_batch(batch0)
    ref_raw = res0["seed_weiner_unpruned"]
    ref_ce = {c: max(ref_raw[c]["ce_ms"], 1.0) for c in ref_raw}
    ref_segs = {c: max(float(ref_raw[c]["segs_mat"]), 1.0) for c in ref_raw}

    for nm, pk in batch0:
        population[pk]["raw"] = res0[nm]
        population[pk]["scores"] = score_program_islands(pk, res0[nm], ref_ce, ref_segs)

    def select_islands() -> List[dict]:
        vals = [v for v in population.values() if v["scores"]["exact_ok"]]
        islands = [
            ("joint", sorted(vals, key=lambda x: x["scores"]["joint_score"])[:2]),
            ("open", sorted(vals, key=lambda x: x["scores"]["open_score"])[:2]),
            ("dense", sorted(vals, key=lambda x: x["scores"]["dense_score"])[:2]),
            ("pareto_weiner", sorted([v for v in vals if v["key"].rep == "FlPrescoreWeiner"], key=lambda x: x["scores"]["pareto_score"])[:3]),
            ("guard", sorted(vals, key=lambda x: x["scores"]["guard_score"])[:1]),
        ]
        parents = []
        seen_k = set()
        for _, lst in islands:
            for item in lst:
                if item["key"] not in seen_k:
                    seen_k.add(item["key"])
                    parents.append(item)
        return parents

    def propose_from_parents(parents: List[dict], gen: int) -> List[Tuple[str, ProgramKey, str]]:
        props: Dict[ProgramKey, str] = {}

        def add(pk: ProgramKey, monkey: str):
            pk = pk.canonical()
            if pk not in population and pk not in props:
                props[pk] = monkey

        for p in parents:
            k: ProgramKey = p["key"]
            for c1, c2 in rng.sample(bongard_pairs, min(3, len(bongard_pairs))):
                add(ProgramKey(k.rep, c1, c2, k.score, k.max_k, k.tau, k.dict_budget), "bongard_gate")
            for atom in rng.sample(inv_atoms, 3):
                add(ProgramKey(k.rep, atom, k.c2, k.score, k.max_k, k.tau, k.dict_budget), "coincidence_inv")
                if k.c1 != "Always":
                    add(ProgramKey(k.rep, k.c1, atom, k.score, k.max_k, k.tau, k.dict_budget), "coincidence_inv")
            for sc in rng.sample(score_pool, 3):
                add(ProgramKey(k.rep, k.c1, k.c2, sc, k.max_k, k.tau, k.dict_budget), "score_algebra")
            for mk in (3, 4, 5, 6):
                if mk != k.max_k:
                    add(ProgramKey(k.rep, k.c1, k.c2, k.score, mk, k.tau, k.dict_budget), "depth_tau")
            for tau in (4, 8, 16, 32, 64):
                if tau != k.tau:
                    add(ProgramKey(k.rep, k.c1, k.c2, k.score, k.max_k, tau, k.dict_budget), "depth_tau")
            for db in (512, 1024, 1792):
                if db != k.dict_budget:
                    add(ProgramKey(k.rep, k.c1, k.c2, k.score, k.max_k, k.tau, db), "depth_tau")
            for rep in rep_pool:
                if rep != k.rep:
                    add(ProgramKey(rep, k.c1, k.c2, k.score, k.max_k, k.tau, k.dict_budget), "rep_switch")
            if k.c2 != "Always":
                add(ProgramKey(k.rep, k.c1, "Always", k.score, k.max_k, k.tau, k.dict_budget), "condense_prune")
                add(ProgramKey(k.rep, k.c2, "Always", k.score, k.max_k, k.tau, k.dict_budget), "condense_prune")
            if k.score != "GainOnly":
                add(ProgramKey(k.rep, k.c1, k.c2, "GainOnly", k.max_k, k.tau, k.dict_budget), "condense_prune")

        items = list(props.items())
        rng.shuffle(items)
        chosen = items[:14]
        return [(f"g{gen}_{i}_{m}", pk, m) for i, (pk, m) in enumerate(chosen)]

    for gen in range(1, 6):
        parents = select_islands()
        batch_full = propose_from_parents(parents, gen)
        if not batch_full:
            break
        batch = [(nm, pk) for nm, pk, _ in batch_full]
        res = eval_dsl_batch(batch)
        for nm, pk, monkey in batch_full:
            population[pk] = {
                "name": nm,
                "key": pk,
                "gen": gen,
                "monkey": monkey,
                "raw": res[nm],
                "scores": score_program_islands(pk, res[nm], ref_ce, ref_segs),
            }
        best_joint = min(population.values(), key=lambda x: x["scores"]["joint_score"])
        best_weiner = min(
            [v for v in population.values() if v["key"].rep == "FlPrescoreWeiner"],
            key=lambda x: x["scores"]["open_score"],
        )
        best_pareto = min(
            [v for v in population.values() if v["key"].rep == "FlPrescoreWeiner"],
            key=lambda x: x["scores"]["pareto_score"],
        )
        log_lines.append(
            f"[gen {gen}] eval={len(batch)} total={len(population)} | "
            f"best_joint={best_joint['name']}({best_joint['scores']['r_joint']:.3f}x) | "
            f"best_weiner_open={best_weiner['name']}({best_weiner['scores']['r_open']:.3f}x, "
            f"segs={best_weiner['raw']['wikidata_train']['segs_mat']:,}, vis/n={best_weiner['raw']['wikidata_train']['vis_over_n']:.4f}) | "
            f"best_pareto={best_pareto['name']}({best_pareto['scores']['pareto_score']:.3f})"
        )

    all_vals = [v for v in population.values() if v["scores"]["exact_ok"]]
    all_vals.sort(key=lambda x: x["scores"]["joint_score"])
    beta_temp = 12.0
    dummy_score = all_vals[0]["scores"]["joint_score"] + 0.12
    logits = [-beta_temp * v["scores"]["joint_score"] for v in all_vals] + [-beta_temp * dummy_score]
    m_log = max(logits)
    exps = [math.exp(x - m_log) for x in logits]
    z = sum(exps)
    probs = [e / z for e in exps]
    for v, pr in zip(all_vals, probs[:-1]):
        v["posterior_prob"] = pr
    out_of_model_prob = probs[-1]

    log_lines.append(f"\n--- Approximate Bayesian Posterior (out-of-model Dirichlet mass = {100*out_of_model_prob:.2f}%) ---")
    for rank, v in enumerate(all_vals[:8], 1):
        pk = v["key"]
        w_r = v["raw"]["wikidata_train"]
        log_lines.append(
            f"  #{rank} P={100*v['posterior_prob']:.2f}% {v['name']} ({v['monkey']}): "
            f"rep={pk.rep} gate=({pk.c1}&{pk.c2}) score={pk.score} k={pk.max_k} tau={pk.tau} D={pk.dict_budget} | "
            f"joint={v['scores']['r_joint']:.3f}x open={v['scores']['r_open']:.3f}x dense={v['scores']['r_dense']:.3f}x | "
            f"wiki_C={w_r['c_ms']:.1f}ms wiki_E={w_r['e_ms']:.1f}ms segs={w_r['segs_mat']:,} vis/n={w_r['vis_over_n']:.4f}"
        )

    weiner_vals = [v for v in all_vals if v["key"].rep == "FlPrescoreWeiner"]
    weiner_vals.sort(key=lambda x: x["scores"]["open_score"])
    log_lines.append("\n--- Top Pure FlPrescoreWeiner Candidates (ranked on wikidata_train paid CE) ---")
    for rank, v in enumerate(weiner_vals[:10], 1):
        pk = v["key"]
        w_r = v["raw"]["wikidata_train"]
        d_c = v["raw"]["docs_md_train"]["c_ms"] + v["raw"]["src_rs_train"]["c_ms"] + v["raw"]["repo_json_train"]["c_ms"]
        log_lines.append(
            f"  W#{rank} {v['name']}: gate=({pk.c1}&{pk.c2}) score={pk.score} k={pk.max_k} tau={pk.tau} D={pk.dict_budget} | "
            f"wiki_C={w_r['c_ms']:.1f}ms wiki_E={w_r['e_ms']:.1f}ms wiki_CE={w_r['ce_ms']:.1f}ms "
            f"segs={w_r['segs_mat']:,} ({100*w_r['segs_mat']/ref_segs['wikidata_train']:.1f}%) "
            f"vis/n={w_r['vis_over_n']:.4f} dense_C={d_c:.1f}ms"
        )

    trace_path = DATA_DIR / "stage1_search_trace.tsv"
    with trace_path.open("w", newline="") as f:
        w = csv.writer(f, delimiter="\t")
        w.writerow([
            "name", "gen", "monkey", "rep", "c1", "c2", "score", "max_k", "tau", "dict_budget",
            "r_joint", "r_open", "r_dense", "joint_score", "pareto_score", "posterior_prob",
            "wiki_c_ms", "wiki_e_ms", "wiki_ce_ms", "wiki_segs_mat", "wiki_vis_n",
            "docs_ce_ms", "src_ce_ms", "json_ce_ms", "guard_rand_ce_ms", "exact_ok",
        ])
        for v in all_vals:
            pk = v["key"]
            w.writerow([
                v["name"], v["gen"], v["monkey"], pk.rep, pk.c1, pk.c2, pk.score, pk.max_k, pk.tau, pk.dict_budget,
                f"{v['scores']['r_joint']:.4f}", f"{v['scores']['r_open']:.4f}", f"{v['scores']['r_dense']:.4f}",
                f"{v['scores']['joint_score']:.4f}", f"{v['scores']['pareto_score']:.4f}", f"{v['posterior_prob']:.5f}",
                f"{v['raw']['wikidata_train']['c_ms']:.3f}", f"{v['raw']['wikidata_train']['e_ms']:.3f}",
                f"{v['raw']['wikidata_train']['ce_ms']:.3f}", v["raw"]["wikidata_train"]["segs_mat"],
                f"{v['raw']['wikidata_train']['vis_over_n']:.5f}",
                f"{v['raw']['docs_md_train']['ce_ms']:.3f}", f"{v['raw']['src_rs_train']['ce_ms']:.3f}",
                f"{v['raw']['repo_json_train']['ce_ms']:.3f}", f"{v['raw']['guard_random']['ce_ms']:.3f}",
                int(v["scores"]["exact_ok"]),
            ])

    return all_vals, log_lines


# ==============================================================================
# PART 1C: ALEXNOT-ODE-STYLE SYMBOLIC COST-MODEL INDUCTION (STDLIB ONLY)
# ==============================================================================

def solve_linear_system(A: List[List[float]], b: List[float]) -> List[float]:
    """Gaussian elimination with partial pivoting for small (<= 4x4) dense systems."""
    n = len(b)
    M = [row[:] + [b[i]] for i, row in enumerate(A)]
    for col in range(n):
        piv = max(range(col, n), key=lambda r: abs(M[r][col]))
        M[col], M[piv] = M[piv], M[col]
        diag = M[col][col]
        if abs(diag) < 1e-12:
            diag = 1e-12
        for j in range(col, n + 1):
            M[col][j] /= diag
        for r in range(n):
            if r != col:
                fac = M[r][col]
                for j in range(col, n + 1):
                    M[r][j] -= fac * M[col][j]
    return [M[i][n] for i in range(n)]


def median_float(xs: List[float]) -> float:
    s = sorted(xs)
    n = len(s)
    return s[n // 2] if n % 2 == 1 else 0.5 * (s[n // 2 - 1] + s[n // 2])


def fit_and_score_cost_model(
    X: List[List[float]],
    y: List[float],
    term_idx: Tuple[int, ...],
    tied_groups: Tuple[Tuple[int, ...], ...] | None = None,
):
    n_obs = len(y)
    if tied_groups is None:
        cols = [[X[r][i] for r in range(n_obs)] for i in term_idx]
    else:
        cols = [[sum(X[r][i] for i in grp) for r in range(n_obs)] for grp in tied_groups]
    p = len(cols)

    # Normal equations (A^T A + lam I) c = A^T y
    lam = 1e-6
    ATA = [[0.0] * p for _ in range(p)]
    ATy = [0.0] * p
    for i in range(p):
        ci = cols[i]
        ATy[i] = sum(ci[r] * y[r] for r in range(n_obs))
        for j in range(i, p):
            cj = cols[j]
            v = sum(ci[r] * cj[r] for r in range(n_obs))
            if i == j:
                v += lam
            ATA[i][j] = v
            ATA[j][i] = v

    coeffs = solve_linear_system(ATA, ATy)
    pred = [sum(coeffs[i] * cols[i][r] for i in range(p)) for r in range(n_obs)]
    rel_errs = [abs(pred[r] - y[r]) / max(y[r], 1e-6) for r in range(n_obs)]
    mape = median_float(rel_errs)
    score = 25.0 * math.log(mape + 0.005) + 0.35 * len(term_idx) + 0.70 * p
    return coeffs, mape, pred, score, p


def eval_cost_model_rows(X: List[List[float]], m: dict) -> List[float]:
    n_obs = len(X)
    coeffs = m["coeffs"]
    if m["tied_groups"] is None:
        terms = m["terms"]
        return [sum(coeffs[i] * X[r][terms[i]] for i in range(len(terms))) for r in range(n_obs)]
    grps = m["tied_groups"]
    return [sum(coeffs[i] * sum(X[r][t] for t in grps[i]) for i in range(len(grps))) for r in range(n_obs)]


def run_ode_cost_induction(cost_tsv: Path) -> Tuple[dict, List[str]]:
    rows = []
    with cost_tsv.open("r", newline="") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            if int(r["used_lf"]) == 0:
                rows.append(r)

    c_names = ["n_MB", "r_M", "prescore_M", "segs_mat_M", "base_writes_M", "dict_K", "segs_x_rn", "prescore_x_rn"]
    e_names = ["visits_M", "n_MB", "short_MB", "lit_MB", "vis_x_logD", "vis_x_rn"]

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

    log_lines = ["\n=== PART 1C: AlexNot-ODE Symbolic Cost-Model Induction & Bayesian Posterior (Train Split Only) ==="]
    out_models = {}

    for target_name, X, y, names in [("C_ms", X_c, c_y, c_names), ("E_ms", X_e, e_y, e_names)]:
        m_dim = len(names)
        pop: Dict[Tuple, dict] = {}

        def eval_cand(t_idx: Tuple[int, ...], groups: Tuple[Tuple[int, ...], ...] | None, origin: str):
            t_idx = tuple(sorted(set(t_idx)))
            if not t_idx:
                return
            key = (t_idx, groups)
            if key in pop:
                return
            coeffs, mape, _, score, n_params = fit_and_score_cost_model(X, y, t_idx, groups)
            if any(c < -0.5 for c in coeffs):
                return
            if groups is None:
                expr = " + ".join(f"{c:.3f}*{names[i]}" for c, i in zip(coeffs, t_idx))
            else:
                parts = []
                for c, grp in zip(coeffs, groups):
                    gstr = "(" + "+".join(names[i] for i in grp) + ")" if len(grp) > 1 else names[grp[0]]
                    parts.append(f"{c:.3f}*{gstr}")
                expr = " + ".join(parts)
            pop[key] = {
                "terms": list(t_idx),
                "term_names": [names[i] for i in t_idx],
                "tied_groups": [list(g) for g in groups] if groups else None,
                "coeffs": coeffs,
                "n_params": n_params,
                "train_mape": mape,
                "score": score,
                "expr": expr,
                "origin": origin,
            }

        for i in range(m_dim):
            eval_cand((i,), None, "single")

        for _ in range(4):
            parents = sorted(pop.values(), key=lambda x: x["score"])[:8]
            for p in parents:
                t = tuple(p["terms"])
                if len(t) < 4 and p["tied_groups"] is None:
                    for i in range(m_dim):
                        if i not in t:
                            eval_cand(t + (i,), None, "add_term")
                if len(t) > 1 and p["tied_groups"] is None:
                    for i in range(len(t)):
                        eval_cand(t[:i] + t[i + 1:], None, "delete_term")
                if len(t) >= 2 and p["tied_groups"] is None:
                    cs = p["coeffs"]
                    for a in range(len(t)):
                        for b in range(a + 1, len(t)):
                            if cs[a] > 0.05 and cs[b] > 0.05 and max(cs[a], cs[b]) <= 1.6 * min(cs[a], cs[b]):
                                grps = [(t[a], t[b])] + [(t[k],) for k in range(len(t)) if k != a and k != b]
                                eval_cand(t, tuple(sorted(grps)), "tie_params")

        ranked = sorted(pop.values(), key=lambda x: x["score"])
        dummy_s = ranked[0]["score"] + 2.5
        logits = [-0.8 * m["score"] for m in ranked[:10]] + [-0.8 * dummy_s]
        ml = max(logits)
        ex = [math.exp(v - ml) for v in logits]
        zs = sum(ex)
        for m, pr in zip(ranked[:10], [e / zs for e in ex[:-1]]):
            m["posterior_prob"] = pr
        oom_p = ex[-1] / zs

        # Max predictive divergence among top 4 competing models (Optimal Experiment Design)
        top4 = ranked[:4]
        max_div = 0.0
        div_row = None
        for i in range(len(top4)):
            p1 = eval_cost_model_rows(X, top4[i])
            for j in range(i + 1, len(top4)):
                p2 = eval_cost_model_rows(X, top4[j])
                for r_i in range(len(y)):
                    rd = abs(p1[r_i] - p2[r_i]) / max(0.5 * (p1[r_i] + p2[r_i]), 0.1)
                    if rd > max_div:
                        max_div = rd
                        div_row = {
                            "m1": top4[i]["expr"],
                            "m2": top4[j]["expr"],
                            "arm": rows[r_i]["arm"],
                            "corpus": rows[r_i]["corpus"],
                            "blk_idx": int(rows[r_i]["blk_idx"]),
                            "actual": y[r_i],
                            "pred_m1": round(p1[r_i], 4),
                            "pred_m2": round(p2[r_i], 4),
                            "rel_div": round(rd, 4),
                        }

        n_idx = names.index("n_MB")
        n_base = [m for m in ranked if m["terms"] == [n_idx] and m["tied_groups"] is None][0]

        log_lines.append(f"\n--- Induced Symbolic Cost Models for {target_name} (n_obs={len(rows)}, out-of-model={100*oom_p:.1f}%) ---")
        log_lines.append(f"  [n_MB baseline] {n_base['expr']} | train_MAPE={100*n_base['train_mape']:.2f}% | score={n_base['score']:.2f}")
        for rank, m in enumerate(ranked[:5], 1):
            log_lines.append(
                f"  #{rank} P={100*m['posterior_prob']:.1f}% ({m['origin']}, k={m['n_params']}): "
                f"{m['expr']} | train_MAPE={100*m['train_mape']:.2f}% | score={m['score']:.2f}"
            )
        log_lines.append(f"  [Max Posterior Divergence among top-4]: {100*max_div:.1f}% -> {div_row}")

        out_models[target_name] = {
            "basis_names": names,
            "out_of_model_prob": oom_p,
            "n_baseline": n_base,
            "top_models": ranked[:5],
            "max_train_divergence": div_row,
        }

    return out_models, log_lines


def main() -> None:
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    if not TRAIN_CHILDREN_TSV.exists():
        sys.exit(f"Missing {TRAIN_CHILDREN_TSV}; run --stage dump-train first")

    bongard_gates, log_a = run_bongard_induction(TRAIN_CHILDREN_TSV)
    for line in log_a:
        print(line)

    _, log_b = run_island_dsl_search(bongard_gates)
    for line in log_b:
        print(line)

    diverse_specs = [
        ("c_unpruned_k6", ProgramKey("FlPrescoreWeiner", "Always", "Always", "GainOnly", 6, 4, 1792)),
        ("c_unpruned_k3", ProgramKey("FlPrescoreWeiner", "Always", "Always", "GainOnly", 3, 4, 1792)),
        ("c_kappa3_k6", ProgramKey("FlPrescoreWeiner", "KappaGte:3:1", "Always", "GainOnly", 6, 4, 1792)),
        ("c_hc0_k6", ProgramKey("FlPrescoreWeiner", "HcEqZero", "Always", "GainOnly", 6, 4, 1792)),
        ("c_dkappa3_t16", ProgramKey("FlPrescoreWeiner", "DepthKappaGte:3:3:1", "Always", "GainKappaBlend:4", 6, 16, 1792)),
        ("c_gain4_k4", ProgramKey("FlPrescoreWeiner", "GainMinusSegGte:4:0", "Always", "GainMinusAlphaSeg:4", 4, 8, 1024)),
    ]
    cost_spec_path = DATA_DIR / "stage1_cost_probe_specs.tsv"
    cost_spec_path.write_text(
        "name\trep\tc1\tc2\tscore\tmax_k\ttau\tdict_budget\tbail_r_milli\n"
        + "\n".join(pk.to_spec_line(nm) for nm, pk in diverse_specs)
        + "\n"
    )
    cost_train_tsv = DATA_DIR / "stage1_cost_train.tsv"
    subprocess.run(
        [
            "taskset", "-c", "0", str(BIN),
            "--stage", "cost-data",
            "--corpora", str(CORPORA_DIR),
            "--spec", str(cost_spec_path),
            "--split", "train",
            "--out", str(cost_train_tsv),
        ],
        check=True,
    )

    cost_models, log_c = run_ode_cost_induction(cost_train_tsv)
    for line in log_c:
        print(line)

    (DATA_DIR / "stage1_cost_models.json").write_text(json.dumps(cost_models, indent=2) + "\n")
    (DATA_DIR / "stage1_summary.txt").write_text("\n".join(log_a + log_b + log_c) + "\n")
    print(f"\nSaved Stage 1 summary, search trace, and frozen cost models under {DATA_DIR}")


if __name__ == "__main__":
    main()
