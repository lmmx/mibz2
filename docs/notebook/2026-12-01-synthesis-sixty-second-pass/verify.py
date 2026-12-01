#!/usr/bin/env python3
"""Cold primary-evidence audit and cross-experiment synthesis (pass 62).

Audits PR #2109 (kgram-flat-frontier), PR #2102 (BandBipartite v9), and
PR #2106 (five-factor S/C/M/R/D ideal-screen) directly from immutable
repository artefacts, computes exact paired 7-repeat 95% Student-t CIs
from #2109's archived raw repeats, diagnoses the #2109 vs #2098 RePair
ref_f4a tie-breaking difference, and quantifies the BandBipartite v9 vs
top_3gram_flat_c32_1lane constructor break-even chasm.

Usage:
    python3 docs/notebook/2026-12-01-synthesis-sixty-second-pass/verify.py --check
    python3 docs/notebook/2026-12-01-synthesis-sixty-second-pass/verify.py --write
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import statistics
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
SUMMARY_PATH = HERE / "summary.json"

# Student t_{0.975, df=6} for n=7 paired repeats.
T95_DF6 = 2.4469118487916806

K2109_DIR = ROOT / "research/permutation-product-probes/kgram-flat-frontier"
K2098_DIR = ROOT / "research/permutation-product-probes/kgram-4lane-consumer-bench"
V9_DIR = ROOT / "research/permutation-constructor-probes/band-bipartite-f1a"
IDEAL_DIR = ROOT / "research/ideal-screen"

K2109_BLOBS = [
    "registration.md",
    "src/main.rs",
    "data/baseline.tsv",
    "data/baseline.log",
    "data/baseline_repeats.tsv",
    "data/native.tsv",
    "data/native.log",
    "data/native_repeats.tsv",
    "data/baseline_run1_partial_void.tsv",
    "data/baseline_run1_partial_void.log",
    "data/baseline_run1_partial_void_repeats.tsv",
    "data/native_run1_void_contended.tsv",
    "data/native_run1_void_contended.log",
    "data/native_run1_void_contended_repeats.tsv",
]

V9_BLOBS = [
    "protocol-v9.md",
    "src/band_bipartite.rs",
    "src/main.rs",
    "data/v9/baseline.txt",
    "data/v9/native.txt",
    "data/v9/summary.csv",
    "data/v9/binaries.sha256",
    "data/v9/exact-baseline.txt",
    "data/v9/exact-native.txt",
    "data/v9/parity-baseline.txt",
    "data/v9/parity-native.txt",
    "data/v9/baseline.txt.process.json",
    "data/v9/native.txt.process.json",
]

IDEAL_BLOBS = [
    "docs/journal/2026-11-24-algorithm-level/ideal-parts/renewal-s5-registration.md",
    "research/ideal-screen/Cargo.lock",
    "research/ideal-screen/real-control/Cargo.lock",
    "research/ideal-screen/src/main.rs",
    "research/ideal-screen/real-control/src/main.rs",
    "research/ideal-screen/score.py",
]


def sha256_file(path: Path) -> str:
    """Return hex SHA-256 digest of a file."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def paired_log_ci(xs: list[float], ys: list[float]) -> dict[str, float | int]:
    """Compute paired 7-repeat log-ratio geometric mean and 95% Student-t CI."""
    assert len(xs) == len(ys) == 7
    logs = [math.log(x / y) for x, y in zip(xs, ys)]
    mean_l = statistics.mean(logs)
    sd_l = statistics.stdev(logs)
    half = T95_DF6 * sd_l / math.sqrt(len(logs))
    return {
        "n": len(logs),
        "wins": sum(1 for x, y in zip(xs, ys) if x < y),
        "gmean_ratio": round(math.exp(mean_l), 6),
        "ci95_lo": round(math.exp(mean_l - half), 6),
        "ci95_hi": round(math.exp(mean_l + half), 6),
        "med_num_ms": round(statistics.median(xs), 4),
        "med_den_ms": round(statistics.median(ys), 4),
        "med_ratio": round(statistics.median(xs) / statistics.median(ys), 6),
        "med_diff_ms": round(statistics.median(xs) - statistics.median(ys), 4),
        "disjoint_faster": max(xs) < min(ys),
        "min_gap_ms": round(min(ys) - max(xs), 4),
    }


def audit_k2109() -> dict:
    """Cold-audit PR #2109 kgram-flat-frontier blobs, repeats, CIs, and continuity."""
    blobs = {rel: sha256_file(K2109_DIR / rel) for rel in K2109_BLOBS}

    # Check #![forbid(unsafe_code)] with zero other unsafe tokens.
    src_text = (K2109_DIR / "src/main.rs").read_text()
    assert "#![forbid(unsafe_code)]" in src_text
    assert "unsafe" not in src_text.replace("#![forbid(unsafe_code)]", "")

    # Verify all 4 TSVs against their raw *_repeats.tsv files.
    tsv_checks = {}
    for stem in (
        "baseline",
        "native",
        "baseline_run1_partial_void",
        "native_run1_void_contended",
    ):
        tsv_rows = list(csv.DictReader((K2109_DIR / "data" / f"{stem}.tsv").open(), delimiter="\t"))
        rep_rows = list(
            csv.DictReader((K2109_DIR / "data" / f"{stem}_repeats.tsv").open(), delimiter="\t")
        )
        assert len(tsv_rows) == 37, f"{stem}: expected 37 summary rows"
        assert len(rep_rows) == 518, f"{stem}: expected 518 repeat rows"

        grouped: dict[tuple[str, str, str], list[float]] = {}
        for r in rep_rows:
            grouped.setdefault((r["corpus"], r["mode"], r["arm"]), []).append(float(r["ms"]))

        max_err_ms = 0.0
        spreads = {}
        for r in tsv_rows:
            sb, db, tb = int(r["struct_B"]), int(r["dict_B"]), int(r["total_B"])
            assert sb + db == tb, f"byte mismatch in {stem} {r['corpus']} {r['arm']}"
            for mode in ("warm", "cold"):
                vals = grouped[(r["corpus"], mode, r["arm"])]
                assert len(vals) == 7
                med = statistics.median(vals)
                lo = min(vals)
                hi = max(vals)
                max_err_ms = max(
                    max_err_ms,
                    abs(med - float(r[f"{mode}_med_ms"])),
                    abs(lo - float(r[f"{mode}_min_ms"])),
                    abs(hi - float(r[f"{mode}_max_ms"])),
                )
            ctrl = "ctrl_open_fwd_4lane" if r["corpus"] == "wikidata" else "ctrl_dense_bwt_walk"
            if r["arm"] == ctrl:
                w_sp = float(r["warm_max_ms"]) / float(r["warm_min_ms"])
                c_sp = float(r["cold_max_ms"]) / float(r["cold_min_ms"])
                valid = w_sp <= 1.25 and c_sp <= 1.25
                assert (r["validity"] == "VALID") == valid
                spreads[r["corpus"]] = {
                    "warm_spread": round(w_sp, 4),
                    "cold_spread": round(c_sp, 4),
                    "valid": valid,
                }
        assert max_err_ms <= 0.0011, f"{stem}: max_err_ms={max_err_ms}"
        tsv_checks[stem] = {
            "summary_rows": len(tsv_rows),
            "repeat_rows": len(rep_rows),
            "max_recompute_err_ms": round(max_err_ms, 6),
            "control_spreads": spreads,
        }

    # Verify exactness & Q3 logs on both valid runs.
    log_checks = {}
    for build in ("baseline", "native"):
        txt = (K2109_DIR / "data" / f"{build}.log").read_text()
        expected_tokens = [
            "synthetic exactness: 320/320 PASS; Q3 CSR identity: 80/80 PASS",
            "[wikidata] Q3 CSR identity: 348/348 PASS",
            "[wikidata] exactness: 1508/1508 PASS",
            "[docs_md] Q3 CSR identity: 52/52 PASS",
            "[docs_md] exactness: 104/104 PASS",
            "[src_rs] Q3 CSR identity: 40/40 PASS",
            "[src_rs] exactness: 80/80 PASS",
            "[repo_json] Q3 CSR identity: 44/44 PASS",
            "[repo_json] exactness: 88/88 PASS",
        ]
        for tok in expected_tokens:
            assert tok in txt, f"missing {tok!r} in {build}.log"
        log_checks[build] = {
            "exactness_pass": 320 + 1508 + 104 + 80 + 88,
            "q3_csr_identity_pass": 80 + 348 + 52 + 40 + 44,
        }

    # Exact paired 7-repeat 95% Student-t CIs on Wikidata valid runs.
    paired_wikidata = {}
    for build in ("baseline", "native"):
        rep_rows = list(
            csv.DictReader((K2109_DIR / "data" / f"{build}_repeats.tsv").open(), delimiter="\t")
        )
        paired_wikidata[build] = {}
        for mode in ("warm", "cold"):
            by_arm: dict[str, dict[int, float]] = {}
            for r in rep_rows:
                if r["corpus"] == "wikidata" and r["mode"] == mode:
                    by_arm.setdefault(r["arm"], {})[int(r["repeat"])] = float(r["ms"])
            reps = sorted(by_arm["top_3gram_flat_c16_1lane"].keys())
            assert reps == [1, 2, 3, 4, 5, 6, 7]
            f32 = [by_arm["top_3gram_flat_c32_1lane"][k] for k in reps]
            f16 = [by_arm["top_3gram_flat_c16_1lane"][k] for k in reps]
            c32 = [by_arm["top_3gram_csr32_c32_1lane"][k] for k in reps]
            f4a = [by_arm["ref_f4a_orig_4lane"][k] for k in reps]
            ctrl = [by_arm["ctrl_open_fwd_4lane"][k] for k in reps]
            d64 = [by_arm["top_3gram_direct64_c32_1lane"][k] for k in reps]
            paired_wikidata[build][mode] = {
                "flat_c32_vs_flat_c16": paired_log_ci(f32, f16),
                "flat_c32_vs_f4a": paired_log_ci(f32, f4a),
                "flat_c32_vs_csr32_c32": paired_log_ci(f32, c32),
                "flat_c32_vs_ctrl4": paired_log_ci(f32, ctrl),
                "flat_c32_vs_direct64_c32": paired_log_ci(f32, d64),
                "csr32_c32_vs_flat_c16": paired_log_ci(c32, f16),
            }

    # Verify repeat 5 native warm overlap detail explicitly.
    nat_reps = list(csv.DictReader((K2109_DIR / "data/native_repeats.tsv").open(), delimiter="\t"))
    nat_warm = {}
    for r in nat_reps:
        if r["corpus"] == "wikidata" and r["mode"] == "warm":
            nat_warm.setdefault(r["arm"], {})[int(r["repeat"])] = float(r["ms"])
    rep5_detail = {
        "flat_c32_rep5_ms": nat_warm["top_3gram_flat_c32_1lane"][5],
        "flat_c16_rep5_ms": nat_warm["top_3gram_flat_c16_1lane"][5],
        "flat_c16_min_rep6_ms": nat_warm["top_3gram_flat_c16_1lane"][6],
        "overlap_ms": round(
            nat_warm["top_3gram_flat_c32_1lane"][5] - nat_warm["top_3gram_flat_c16_1lane"][6],
            4,
        ),
        "paired_rep5_advantage_ms": round(
            nat_warm["top_3gram_flat_c16_1lane"][5] - nat_warm["top_3gram_flat_c32_1lane"][5],
            4,
        ),
    }

    # Cross-probe continuity against #2098 (e131368f) on Wikidata.
    r2109 = {
        (r["corpus"], r["arm"]): r
        for r in csv.DictReader((K2109_DIR / "data/baseline.tsv").open(), delimiter="\t")
    }
    r2098 = {
        r["arm"]: r
        for r in csv.DictReader((K2098_DIR / "data/baseline.tsv").open(), delimiter="\t")
    }
    continuity = {}
    for a9, a8 in [
        ("ctrl_open_fwd_4lane", "ctrl_open_fwd_4lane"),
        ("top_3gram_flat_c16_1lane", "top_3gram_flat_1lane"),
        ("top_3gram_direct64_c16_1lane", "top_3gram_direct64_1lane"),
        ("top_2gram_inline32_4lane", "top_2gram_inline32_4lane"),
        ("ref_f4a_orig_4lane", "ref_f4a_orig_4lane"),
    ]:
        x9, x8 = r2109[("wikidata", a9)], r2098[a8]
        continuity[a9] = {
            "visits_2109": int(x9["visits"]),
            "visits_2098": int(x8["visits"]),
            "visits_diff": int(x9["visits"]) - int(x8["visits"]),
            "total_B_2109": int(x9["total_B"]),
            "total_B_2098": int(x8["total_B"]),
            "total_B_diff": int(x9["total_B"]) - int(x8["total_B"]),
        }
    # Confirm 4 non-RePair arms match to 0 bytes/0 visits and RePair differs via tie-breaking.
    for exact_arm in (
        "ctrl_open_fwd_4lane",
        "top_3gram_flat_c16_1lane",
        "top_3gram_direct64_c16_1lane",
        "top_2gram_inline32_4lane",
    ):
        assert continuity[exact_arm]["visits_diff"] == 0
        assert continuity[exact_arm]["total_B_diff"] == 0
    assert "HashMap<u64, HashSet<u32>>" in src_text
    assert "occs.sort_unstable()" in src_text
    s2098 = (K2098_DIR / "src/main.rs").read_text()
    assert "struct PairRec" in s2098

    # Cross-corpus Q2 compactness summary (tot/n and wide_blks from valid baseline.tsv).
    q2_summary = {}
    for corpus in ("docs_md", "src_rs", "repo_json"):
        q2_summary[corpus] = {}
        for k in (1, 2, 3, 4):
            row = r2109[(corpus, f"top_{k}gram_csr32_c32_1lane")]
            n_b = int(row["n_bytes"])
            tot_b = int(row["total_B"])
            q2_summary[corpus][f"k={k}"] = {
                "n_bytes": n_b,
                "visits": int(row["visits"]),
                "total_B": tot_b,
                "tot_over_n": round(tot_b / n_b, 4),
                "wide_blks": int(row["wide_blks"]),
                "passes_tot_le_0p60n": tot_b <= 0.60 * n_b,
            }
            assert not q2_summary[corpus][f"k={k}"]["passes_tot_le_0p60n"]

    return {
        "blobs_sha256": blobs,
        "forbid_unsafe_code": True,
        "tsv_checks": tsv_checks,
        "log_checks": log_checks,
        "paired_wikidata": paired_wikidata,
        "native_warm_rep5_overlap": rep5_detail,
        "cross_probe_continuity_vs_2098": continuity,
        "q2_cross_corpus_compactness": q2_summary,
    }


def audit_v9() -> dict:
    """Cold-audit PR #2102 BandBipartite v9 blobs, RAW rows, rules, and break-even ratios."""
    blobs = {rel: sha256_file(V9_DIR / rel) for rel in V9_BLOBS}

    main_txt = (V9_DIR / "src/main.rs").read_text()
    bb_txt = (V9_DIR / "src/band_bipartite.rs").read_text()
    assert "#![forbid(unsafe_code)]" in main_txt
    assert "unsafe" not in main_txt.replace("#![forbid(unsafe_code)]", "")
    assert "unsafe" not in bb_txt

    # Verify parity logs: 4310 + 80 + 80 + 80 = 4550 per build.
    parity_totals = {}
    for build in ("baseline", "native"):
        lines = (V9_DIR / "data/v9" / f"parity-{build}.txt").read_text().splitlines()
        counts = [int(l.split()[2]) for l in lines if l.startswith("v8/v9 parity:")]
        assert sum(counts) == 4550, f"{build}: parity total {sum(counts)}"
        parity_totals[build] = sum(counts)

    # Parse all 290 RAW lines per build and reproduce summary.csv to 1e-6 ms.
    csv_lines = (V9_DIR / "data/v9/summary.csv").read_text().splitlines()
    csv_rows: dict[tuple[str, str, str], dict[str, str]] = {}
    cur_build = None
    header = None
    for line in csv_lines:
        if line.endswith("baseline.txt"):
            cur_build = "baseline"
            continue
        if line.endswith("native.txt"):
            cur_build = "native"
            continue
        if line.startswith("mode,arm,"):
            header = line.split(",")
            continue
        if line and cur_build and header:
            rec = dict(zip(header, line.split(",")))
            csv_rows[(cur_build, rec["mode"], rec["arm"])] = rec
    assert len(csv_rows) == 16

    breakeven = {}
    rule_tallies = {"rule1_primary_pass": 0, "rule2_primary_pass": 0, "ce_primary_pass": 0}
    max_csv_err_ms = 0.0
    raw_row_counts = {}

    for build in ("baseline", "native"):
        raw: dict[tuple[str, str, str], list[list[float]]] = {}
        n_raw = 0
        for line in (V9_DIR / "data/v9" / f"{build}.txt").read_text().splitlines():
            if line.startswith("RAW,"):
                n_raw += 1
                p = line.split(",")
                # a6a, a6b, bsort, cens_cut, dict_mat, rank, wire, emit, qdec
                raw.setdefault((p[1], p[2], p[3]), []).append([int(x) / 1e6 for x in p[5:]])
        assert n_raw == 290
        raw_row_counts[build] = n_raw

        breakeven[build] = {}
        lbl = "V9 HELDOUT wikidata[117..233]"
        for mode in ("WARM", "EVICT64"):
            breakeven[build][mode] = {}
            for arm_v9, arm_v8, ctrl_arm, is_primary in [
                ("v9_B2_compact", "v8_B2_compact", "ctrl_fwd", True),
                ("v9_B3_compact_4l", "v8_B3_compact_4l", "ctrl_fwd_4lane", False),
                ("v9_B4_lit_only", "v8_B4_lit_only", "ctrl_fwd", True),
                ("v9_B4_lit_only_4l", "v8_B4_lit_only_4l", "ctrl_fwd_4lane", False),
            ]:
                r9 = raw[(lbl, mode, arm_v9)]
                r8 = raw[(lbl, mode, arm_v8)]
                rc = raw[(lbl, mode, ctrl_arm)]
                assert len(r9) == len(r8) == len(rc) == 7

                rw9 = statistics.median(x[5] + x[6] for x in r9)
                rw8 = statistics.median(x[5] + x[6] for x in r8)
                c9_list = [sum(x[:7]) for x in r9]
                c8_list = [sum(x[:7]) for x in r8]
                cc_list = [sum(x[:7]) for x in rc]
                c9 = statistics.median(c9_list)
                c8 = statistics.median(c8_list)
                cc = statistics.median(cc_list)
                e9 = statistics.median(x[7] for x in r9)
                e8 = statistics.median(x[7] for x in r8)
                ec = statistics.median(x[7] for x in rc)
                ce9 = statistics.median(sum(x[:8]) for x in r9)
                ce8 = statistics.median(sum(x[:8]) for x in r8)
                cec = statistics.median(sum(x[:8]) for x in rc)

                rec = csv_rows[(build, mode, arm_v9)]
                max_csv_err_ms = max(
                    max_csv_err_ms,
                    abs(rw9 - float(rec["rank+wire_v9_ms"])),
                    abs(rw8 - float(rec["rank+wire_v8_ms"])),
                    abs(c9 - float(rec["C9_ms"])),
                    abs(c8 - float(rec["C8_ms"])),
                    abs(ce9 - float(rec["CE9_ms"])),
                    abs(ce8 - float(rec["CE8_ms"])),
                )
                r1 = (rw9 / rw8) <= 0.90
                r2 = (c9 / c8) <= 0.95 and ce9 < ce8
                assert str(r1) == rec["rule1_rw"]
                assert str(r2) == rec["rule2_c_ce"]
                if is_primary:
                    rule_tallies["rule1_primary_pass"] += int(r1)
                    rule_tallies["rule2_primary_pass"] += int(r2)
                    rule_tallies["ce_primary_pass"] += int(ce9 < ce8)

                ph9 = [statistics.median(x[i] for x in r9) for i in range(9)]
                phc = [statistics.median(x[i] for x in rc) for i in range(9)]
                dc = c9 - cc
                de_save = ec - e9
                breakeven[build][mode][arm_v9] = {
                    "ctrl": ctrl_arm,
                    "C9_ms": round(c9, 3),
                    "C_ctrl_ms": round(cc, 3),
                    "dC_ms": round(dc, 3),
                    "E9_ms": round(e9, 3),
                    "E_ctrl_ms": round(ec, 3),
                    "dE_save_ms": round(de_save, 3),
                    "CE9_ms": round(ce9, 3),
                    "CE_ctrl_ms": round(cec, 3),
                    "dCE_ms": round(ce9 - cec, 3),
                    "dC_over_dE_save": round(dc / de_save, 3),
                    "phases_ms": {
                        "dA6a": round(ph9[0] - phc[0], 3),
                        "dA6b": round(ph9[1] - phc[1], 3),
                        "bsort": round(ph9[2], 3),
                        "cens_cut": round(ph9[3], 3),
                        "dict_mat": round(ph9[4], 3),
                        "rank": round(ph9[5], 3),
                        "dwire": round(ph9[6] - phc[6], 3),
                        "qdec": round(ph9[8], 3),
                    },
                    "v9_vs_v8_C_ratio": round(c9 / c8, 6),
                    "v9_vs_v8_rw_ratio": round(rw9 / rw8, 6),
                    "no_overlap_vs_v8": max(c9_list) < min(c8_list),
                }

    assert max_csv_err_ms <= 1e-5
    assert rule_tallies == {
        "rule1_primary_pass": 6,
        "rule2_primary_pass": 5,
        "ce_primary_pass": 8,
    }

    return {
        "blobs_sha256": blobs,
        "forbid_unsafe_code": True,
        "parity_comparisons": parity_totals,
        "raw_rows_per_build": raw_row_counts,
        "max_summary_csv_err_ms": round(max_csv_err_ms, 8),
        "primary_rule_tallies_out_of_8": rule_tallies,
        "breakeven": breakeven,
    }


def audit_ideal_screen() -> dict:
    """Cold-audit PR #2106 five-factor ideal-screen blobs, locks, fingerprints, and tests."""
    blobs = {rel: sha256_file(ROOT / rel) for rel in IDEAL_BLOBS}

    for rel in (
        "research/ideal-screen/src/main.rs",
        "research/ideal-screen/real-control/src/main.rs",
    ):
        txt = (ROOT / rel).read_text()
        assert "#![forbid(unsafe_code)]" in txt
        assert "unsafe" not in txt.replace("#![forbid(unsafe_code)]", "")

    # Check Cargo.lock mibz2 pins.
    lock_versions = {}
    for rel in (
        "research/ideal-screen/Cargo.lock",
        "research/ideal-screen/real-control/Cargo.lock",
    ):
        txt = (ROOT / rel).read_text()
        assert 'name = "mibz2"\nversion = "0.5.23"' in txt
        lock_versions[rel] = "0.5.23"

    # Check immutable performance_input_fingerprint for v0.5.23 (76f3a3ae) and #1943 (cc2dfab6).
    sys.path.insert(0, str(ROOT / "frontier/tools"))
    import frontier  # noqa: PLC0415

    fp_0523 = frontier.performance_input_fingerprint("76f3a3ae8208501a0b73db6a90f485efc3deaea6")
    fp_1943 = frontier.performance_input_fingerprint("cc2dfab6bcea4dea8fcfea4856980b979f5ba907")
    assert fp_0523["fingerprint"] == "fd39ab7da67d46c7"
    assert fp_1943["fingerprint"] == "a3608a9babf26a8b"

    # Run pure-Python unittest suite in research/ideal-screen/test_screen.py.
    proc = subprocess.run(
        [
            sys.executable,
            "-m",
            "unittest",
            "discover",
            "-s",
            str(IDEAL_DIR),
            "-p",
            "test_screen.py",
        ],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    assert "Ran 23 tests" in proc.stderr and "OK" in proc.stderr

    return {
        "blobs_sha256": blobs,
        "forbid_unsafe_code": True,
        "lock_mibz2_versions": lock_versions,
        "fingerprint_v0523_76f3a3ae": fp_0523["fingerprint"],
        "fingerprint_pr1943_cc2dfab6": fp_1943["fingerprint"],
        "unit_tests_passed": 23,
    }


def build_summary() -> dict:
    """Assemble full synthesis-62 cold-audit and cross-experiment summary."""
    k2109 = audit_k2109()
    v9 = audit_v9()
    ideal = audit_ideal_screen()

    # Cross-experiment headroom comparison (held-out Wikidata, 116 blocks, cold/EVICT64).
    v9_nat_4l = v9["breakeven"]["native"]["EVICT64"]["v9_B4_lit_only_4l"]
    v9_base_4l = v9["breakeven"]["baseline"]["EVICT64"]["v9_B4_lit_only_4l"]
    k_nat_cold = k2109["paired_wikidata"]["native"]["cold"]["flat_c32_vs_ctrl4"]
    k_base_cold = k2109["paired_wikidata"]["baseline"]["cold"]["flat_c32_vs_ctrl4"]

    k_nat_de = round(k_nat_cold["med_den_ms"] - k_nat_cold["med_num_ms"], 3)
    k_base_de = round(k_base_cold["med_den_ms"] - k_base_cold["med_num_ms"], 3)

    headroom = {
        "native_evict64_v9_B4_4l_dE_save_ms": v9_nat_4l["dE_save_ms"],
        "native_evict64_v9_B4_4l_dC_ms": v9_nat_4l["dC_ms"],
        "native_evict64_v9_B4_4l_dC_over_dE": v9_nat_4l["dC_over_dE_save"],
        "baseline_evict64_v9_B4_4l_dE_save_ms": v9_base_4l["dE_save_ms"],
        "baseline_evict64_v9_B4_4l_dC_ms": v9_base_4l["dC_ms"],
        "baseline_evict64_v9_B4_4l_dC_over_dE": v9_base_4l["dC_over_dE_save"],
        "native_cold_top3g_flat_c32_dE_save_ms": k_nat_de,
        "baseline_cold_top3g_flat_c32_dE_save_ms": k_base_de,
        "headroom_multiple_native": round(k_nat_de / v9_nat_4l["dE_save_ms"], 2),
        "headroom_multiple_baseline": round(k_base_de / v9_base_4l["dE_save_ms"], 2),
    }

    return {
        "synthesis_pass": 62,
        "pr_2109_kgram_flat_frontier": k2109,
        "pr_2102_band_bipartite_v9": v9,
        "pr_2106_ideal_screen_5factor": ideal,
        "cross_experiment_headroom": headroom,
    }


def main() -> int:
    """CLI entry point for writing or verifying summary.json."""
    ap = argparse.ArgumentParser()
    ap.add_argument("--write", action="store_true")
    ap.add_argument("--check", action="store_true")
    args = ap.parse_args()
    if not (args.write or args.check):
        args.check = True

    data = build_summary()
    rendered = json.dumps(data, indent=2, sort_keys=True) + "\n"

    if args.write:
        SUMMARY_PATH.write_text(rendered)
        print(f"wrote {SUMMARY_PATH} (sha256 {sha256_file(SUMMARY_PATH)})")
        return 0

    if not SUMMARY_PATH.exists():
        print(f"FAIL: missing {SUMMARY_PATH}", file=sys.stderr)
        return 1
    existing = SUMMARY_PATH.read_text()
    if existing != rendered:
        print("FAIL: summary.json differs from recomputed cold audit", file=sys.stderr)
        return 1
    print(f"OK: summary.json reproduced byte-for-byte (sha256 {sha256_file(SUMMARY_PATH)})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
