#!/usr/bin/env python3
"""Cold audit of PR #2098 and cross-experiment synthesis; no new timings."""

import argparse
import csv
import hashlib
import json
import statistics
import subprocess
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent

K4_COMMIT = "e131368f808ba39f8bc4a61dfd872891308c526b"
RB_COMMIT = "6c6cb151ab9874eb71934e934ed35100cfc4dc21"
SL_COMMIT = "95a9eed67132d14899ce3de80d3ca8ed3026228a"
V8_COMMIT = "b7c881dc938752213c6699e140144d0560b7620a"

K4_BASE = "research/permutation-product-probes/kgram-4lane-consumer-bench/"
RB_BASE = "research/permutation-product-probes/return-bands-consumer-bench/"
SL_BASE = "research/permutation-product-probes/return-bands-sparse-limits/"
V8_BASE = "research/permutation-constructor-probes/band-bipartite-f1a/"

SOURCES = {
    "k4_registration": (
        K4_COMMIT,
        K4_BASE + "registration.md",
        "66d7b0a0ba91164229584665abfedd781a473955920c18b663b6428eccd3d9d3",
    ),
    "k4_main": (
        K4_COMMIT,
        K4_BASE + "src/main.rs",
        "ecbf5351665a610fd9497d933518684db488af973c6c15a8f28a76a6251a883b",
    ),
    "k4_baseline_tsv": (
        K4_COMMIT,
        K4_BASE + "data/baseline.tsv",
        "b1a60a3b66d85d125e96026a4b1333f7cde1faba3ce3e4d64fdcc48c380085e1",
    ),
    "k4_baseline_log": (
        K4_COMMIT,
        K4_BASE + "data/baseline.log",
        "4733adad683063a19a14cac11cc1e790d918ace1a93b69b43ad1414c4f4d3a02",
    ),
    "k4_native_tsv": (
        K4_COMMIT,
        K4_BASE + "data/native.tsv",
        "b72dc4435c55f205706319c3e7d23be4fa194af86bf0c662dd564be7a4bbd24f",
    ),
    "k4_native_log": (
        K4_COMMIT,
        K4_BASE + "data/native.log",
        "ff8ace7c806fa20a35e92527e3318beaf7caad51816a6c49d409c1625713b456",
    ),
    "k4_void1_tsv": (
        K4_COMMIT,
        K4_BASE + "data/baseline_run1_void_contended.tsv",
        "e46c989ae29678055688b82ab262a31f24814e0b08c25d4e4e94ab035ed777c2",
    ),
    "k4_void1_log": (
        K4_COMMIT,
        K4_BASE + "data/baseline_run1_void_contended.log",
        "a9714aa31ce7527b389bac1c552ab53435ff9016fd936b95eaea7f3fe6563b31",
    ),
    "k4_void2_tsv": (
        K4_COMMIT,
        K4_BASE + "data/baseline_run2_void_contended.tsv",
        "12ffd9cd509190c4331f6cb8cf94e43e303dc76d608e5614e44b79f708b55cdb",
    ),
    "k4_void2_log": (
        K4_COMMIT,
        K4_BASE + "data/baseline_run2_void_contended.log",
        "63544653830ca9690e1d1aa5988266d2308bb2f4978e2c6f887f2b05995bc975",
    ),
    "rb_baseline_tsv": (
        RB_COMMIT,
        RB_BASE + "data/baseline.tsv",
        "ff0eefd66a830a87f5ee421603e512b15082ee9f8af15dba9298320a3b6728a7",
    ),
    "rb_native_tsv": (
        RB_COMMIT,
        RB_BASE + "data/native.tsv",
        "2736000543604aac3e0c279cb5bfc0d4c6dfaee4a391d012962ace132cede599",
    ),
    "sl_census_tsv": (
        SL_COMMIT,
        SL_BASE + "data/census.tsv",
        "b790817c7480c4d03df20bd05e3462a56ca952f04d880595858d74230b80c9ff",
    ),
    "v8_baseline_raw": (
        V8_COMMIT,
        V8_BASE + "data/v8/baseline.txt",
        "68789ba33cdca65af048ed446ba66bbc9846e8ace00cdc032f3d88d84b79c695",
    ),
    "v8_native_raw": (
        V8_COMMIT,
        V8_BASE + "data/v8/native.txt",
        "18cca3d949b5b74ef40a3fc0ba1a1b35c712f3d555e992ac45c05660d5f2eb53",
    ),
}

SHARED_ARMS = [
    ("ctrl_open_fwd_4lane", "ctrl_open_fwd_4lane"),
    ("ref_f1b_1lane", "ref_f1b_orig_1lane"),
    ("ref_f4a_4lane", "ref_f4a_orig_4lane"),
    ("top_3gram_edge_1lane", "top_3gram_orig_1lane"),
    ("top_3gram_edge_4lane", "top_3gram_orig_4lane"),
    ("top_2gram_edge_1lane", "top_2gram_orig_1lane"),
    ("top_2gram_edge_4lane", "top_2gram_orig_4lane"),
]

FAMILIES = [
    "l_le_16",
    "f1a_repair_inl16",
    "f1b_repair_unb",
    "top_2gram",
    "top_3gram",
]


def read_sources():
    """Authenticate and decode all immutable git blobs."""
    out = {}
    for key, (commit, path, digest) in SOURCES.items():
        raw = subprocess.check_output(["git", "show", f"{commit}:{path}"], cwd=ROOT)
        actual = hashlib.sha256(raw).hexdigest()
        assert actual == digest, f"{key}: expected {digest}, got {actual}"
        out[key] = raw.decode()
    return out


def parse_tsv(text):
    """Parse tab-separated rows into an arm-keyed dict and ordered list."""
    rows = list(csv.DictReader(text.splitlines(), delimiter="\t"))
    return rows, {r["arm"]: r for r in rows}


def audit_kgram_4lane(src):
    """Cold audit of kgram-4lane-consumer-bench (PR #2098)."""
    code = src["k4_main"]
    assert "#![forbid(unsafe_code)]" in code
    assert "struct Inline16Map" in code
    assert "struct FlatSpanMap" in code
    assert "HashMap<Vec<u8>, u32>" in code
    # Confirm ctrl_open_fwd_4lane uses standalone Inline16Map, not src/open/lanes.rs.
    assert "mibz2::open::" not in code
    assert "lanes::walk" not in code

    runs = {}
    hist_ref = None
    total_rows = 0
    for tag, tsv_key, log_key, expect_valid in [
        ("baseline", "k4_baseline_tsv", "k4_baseline_log", True),
        ("native", "k4_native_tsv", "k4_native_log", True),
        ("baseline_run1_void_contended", "k4_void1_tsv", "k4_void1_log", False),
        ("baseline_run2_void_contended", "k4_void2_tsv", "k4_void2_log", False),
    ]:
        rows, by = parse_tsv(src[tsv_key])
        assert len(rows) == 25, (tag, len(rows))
        total_rows += len(rows)

        log_lines = src[log_key].splitlines()
        assert "synthetic exactness: 448/448 PASS" in log_lines
        assert "held-out exactness: 2900/2900 PASS (25 arms x 116 blocks)" in log_lines
        for rep in range(1, 8):
            assert any(line.startswith(f"repeat {rep}/7 done ") for line in log_lines)
        hist_lines = [line for line in log_lines if line.startswith("HIST\t")]
        assert len(hist_lines) == 5, (tag, len(hist_lines))
        if hist_ref is None:
            hist_ref = hist_lines
        else:
            assert hist_lines == hist_ref, f"HIST mismatch in {tag}"

        ctrl = by["ctrl_open_fwd_4lane"]
        f4a = by["ref_f4a_orig_4lane"]
        g31 = by["top_3gram_orig_1lane"]
        warm_spread = float(ctrl["warm_max_ms"]) / float(ctrl["warm_min_ms"])
        cold_spread = float(ctrl["cold_max_ms"]) / float(ctrl["cold_min_ms"])
        valid = warm_spread <= 1.25 and cold_spread <= 1.25
        assert valid == expect_valid, (tag, warm_spread, cold_spread)

        max_ratio_err = 0.0
        for r in rows:
            assert int(r["struct_B"]) + int(r["dict_B"]) == int(r["total_B"])
            assert int(r["wide_blks"]) == 0
            for col, ref, num_col in [
                ("warm_vs_ctrl4", ctrl, "warm_med_ms"),
                ("cold_vs_ctrl4", ctrl, "cold_med_ms"),
                ("warm_vs_f4a", f4a, "warm_med_ms"),
                ("cold_vs_f4a", f4a, "cold_med_ms"),
                ("warm_vs_3g1l", g31, "warm_med_ms"),
                ("cold_vs_3g1l", g31, "cold_med_ms"),
            ]:
                err = abs(float(r[num_col]) / float(ref[num_col]) - float(r[col]))
                max_ratio_err = max(max_ratio_err, err)
                assert err <= 0.001, (tag, r["arm"], col, err)

        runs[tag] = {
            "rows": len(rows),
            "ctrl4_warm_spread": round(warm_spread, 4),
            "ctrl4_cold_spread": round(cold_spread, 4),
            "valid": valid,
            "max_ratio_rounding_err": round(max_ratio_err, 6),
        }

    # Verify exact byte decomposition of FlatSpan and strict C2 decisions on valid builds.
    valid_checks = {}
    for bld in ("baseline", "native"):
        _, by = parse_tsv(src[f"k4_{bld}_tsv"])
        fl = by["top_3gram_flat_1lane"]
        d64 = by["top_3gram_direct64_1lane"]
        f4a = by["ref_f4a_orig_4lane"]
        g31 = by["top_3gram_orig_1lane"]
        g2i = by["top_2gram_inline32_4lane"]
        g21 = by["top_2gram_orig_1lane"]
        g2f = by["top_2gram_flat_4lane"]

        # Exact byte identities: zero extra overflow on all 116 held-out blocks.
        assert int(fl["struct_B"]) == 4 * int(fl["visits"])
        assert int(d64["struct_B"]) == 8 * int(d64["visits"])
        # 116 blocks * 16 B trailing pad + 2 one-byte words excluded from payload_B.
        assert int(d64["dict_B"]) - int(d64["payload_B"]) - 16 * 116 == 2
        assert int(fl["dict_B"]) - int(d64["dict_B"]) == 8 * 422_682
        # top_2gram_flat_4lane: 4 * visits + 88 B/blk Lane4 metadata, zero extra overflow.
        assert int(g2f["struct_B"]) - 4 * int(g2f["visits"]) == 88 * 116

        # Strict C2 FAIL checks for Q1, Q2, Q3.
        q1_pass = any(
            float(by[a]["warm_max_ms"]) < float(g31["warm_min_ms"])
            and float(by[a]["cold_max_ms"]) < float(g31["cold_min_ms"])
            for a in ("top_3gram_chunk16_2lane", "top_3gram_chunk16_4lane")
        )
        q2_pass = any(
            float(by[a]["warm_med_ms"]) <= float(f4a["warm_med_ms"])
            and float(by[a]["cold_med_ms"]) <= float(f4a["cold_med_ms"])
            for a in by
            if a.startswith("top_3gram_") and (a.endswith("_2lane") or a.endswith("_4lane"))
        )
        q3_pass = any(
            float(by[a]["warm_vs_f4a"]) <= 0.95 and float(by[a]["cold_vs_f4a"]) <= 0.95
            for a in ("ref_f4a_chunk16_4lane", "ref_f4a_direct64_4lane")
        )
        assert not q1_pass and not q2_pass and not q3_pass

        flat_beats_f4a_warm = float(fl["warm_max_ms"]) < float(f4a["warm_min_ms"])
        flat_beats_f4a_cold = float(fl["cold_max_ms"]) < float(f4a["cold_min_ms"])
        top2_cured_warm = float(g2i["warm_max_ms"]) < float(g21["warm_min_ms"])
        top2_cured_cold = float(g2i["cold_max_ms"]) < float(g21["cold_min_ms"])
        assert flat_beats_f4a_warm and flat_beats_f4a_cold
        assert top2_cured_warm and top2_cured_cold

        valid_checks[bld] = {
            "q1_pass": q1_pass,
            "q2_pass": q2_pass,
            "q3_pass": q3_pass,
            "top_3gram_flat_1lane_zero_overlap_vs_f4a": {
                "warm": flat_beats_f4a_warm,
                "cold": flat_beats_f4a_cold,
                "warm_med_ms": float(fl["warm_med_ms"]),
                "f4a_warm_med_ms": float(f4a["warm_med_ms"]),
                "cold_med_ms": float(fl["cold_med_ms"]),
                "f4a_cold_med_ms": float(f4a["cold_med_ms"]),
            },
            "top_2gram_inline32_4lane_zero_overlap_vs_1lane": {
                "warm": top2_cured_warm,
                "cold": top2_cured_cold,
                "warm_med_ms": float(g2i["warm_med_ms"]),
                "orig_1lane_warm_med_ms": float(g21["warm_med_ms"]),
                "cold_med_ms": float(g2i["cold_med_ms"]),
                "orig_1lane_cold_med_ms": float(g21["cold_med_ms"]),
            },
        }

    return {
        "total_tsv_rows": total_rows,
        "forbid_unsafe_code": True,
        "standalone_control_not_production_lanes": True,
        "runs": runs,
        "valid_decisions": valid_checks,
    }


def check_shared_arms(src):
    """Verify byte-exact replication and measure timing drift across 6c6cb151 and e131368f."""
    out = []
    for bld in ("baseline", "native"):
        _, rb = parse_tsv(src[f"rb_{bld}_tsv"])
        _, k4 = parse_tsv(src[f"k4_{bld}_tsv"])
        for rb_arm, k4_arm in SHARED_ARMS:
            x, y = rb[rb_arm], k4[k4_arm]
            for col in ("visits", "struct_B", "dict_B", "payload_B", "total_B"):
                assert int(x[col]) == int(y[col]), (bld, k4_arm, col)
            dw = round(float(y["warm_med_ms"]) - float(x["warm_med_ms"]), 2)
            dc = round(float(y["cold_med_ms"]) - float(x["cold_med_ms"]), 2)
            out.append(
                {
                    "build": bld,
                    "arm": k4_arm,
                    "total_B": int(x["total_B"]),
                    "rb_warm_ms": float(x["warm_med_ms"]),
                    "k4_warm_ms": float(y["warm_med_ms"]),
                    "warm_drift_ms": dw,
                    "warm_drift_pct": round(100.0 * dw / float(x["warm_med_ms"]), 2),
                    "rb_cold_ms": float(x["cold_med_ms"]),
                    "k4_cold_ms": float(y["cold_med_ms"]),
                    "cold_drift_ms": dc,
                    "cold_drift_pct": round(100.0 * dc / float(x["cold_med_ms"]), 2),
                }
            )
    return out


def band_vs_direct_decomposition(src):
    """Decompose band-vs-direct thresholds into separate within-experiment steps."""
    out = {"top_3gram": {}, "top_2gram": {}}
    for bld in ("baseline", "native"):
        _, rb = parse_tsv(src[f"rb_{bld}_tsv"])
        _, k4 = parse_tsv(src[f"k4_{bld}_tsv"])

        # top_3gram: Step 1 within 6c6cb151 (same inline16 dict), Step 2 within e131368f.
        b3 = rb["top_3gram_band_1lane"]
        e3_rb = rb["top_3gram_edge_1lane"]
        e3_k4 = k4["top_3gram_orig_1lane"]
        f3_k4 = k4["top_3gram_flat_1lane"]

        s1_bytes = int(b3["total_B"]) - int(e3_rb["total_B"])
        s2_bytes = int(e3_k4["total_B"]) - int(f3_k4["total_B"])
        s1_warm = round(float(b3["warm_med_ms"]) - float(e3_rb["warm_med_ms"]), 2)
        s1_cold = round(float(b3["cold_med_ms"]) - float(e3_rb["cold_med_ms"]), 2)
        s2_warm = round(float(e3_k4["warm_med_ms"]) - float(f3_k4["warm_med_ms"]), 2)
        s2_cold = round(float(e3_k4["cold_med_ms"]) - float(f3_k4["cold_med_ms"]), 2)
        out["top_3gram"][bld] = {
            "step1_within_6c6cb151_band_minus_inline16_edge": {
                "bytes": s1_bytes,
                "warm_ms": s1_warm,
                "cold_ms": s1_cold,
            },
            "step2_within_e131368f_inline16_minus_flat_span": {
                "bytes": s2_bytes,
                "warm_ms": s2_warm,
                "cold_ms": s2_cold,
            },
            "additive_two_step_sum": {
                "bytes": s1_bytes + s2_bytes,
                "warm_ms": round(s1_warm + s2_warm, 2),
                "cold_ms": round(s1_cold + s2_cold, 2),
            },
            "anchor_drift_e3_k4_minus_rb": {
                "warm_ms": round(float(e3_k4["warm_med_ms"]) - float(e3_rb["warm_med_ms"]), 2),
                "cold_ms": round(float(e3_k4["cold_med_ms"]) - float(e3_rb["cold_med_ms"]), 2),
            },
        }

        # top_2gram: size comparison with FlatSpan (1-lane equiv) & speed with inline32_4lane.
        b2 = rb["top_2gram_band_1lane"]
        e2_rb = rb["top_2gram_edge_1lane"]
        e2_k4 = k4["top_2gram_orig_1lane"]
        f2_4l = k4["top_2gram_flat_4lane"]
        i2_4l = k4["top_2gram_inline32_4lane"]

        flat_1l_equiv_bytes = int(f2_4l["total_B"]) - 88 * 116
        s1_2_bytes = int(b2["total_B"]) - int(e2_rb["total_B"])
        s2_2_bytes_saved = int(e2_k4["total_B"]) - flat_1l_equiv_bytes
        s1_2_warm = round(float(b2["warm_med_ms"]) - float(e2_rb["warm_med_ms"]), 2)
        s1_2_cold = round(float(b2["cold_med_ms"]) - float(e2_rb["cold_med_ms"]), 2)
        s2_2_warm = round(float(e2_k4["warm_med_ms"]) - float(i2_4l["warm_med_ms"]), 2)
        s2_2_cold = round(float(e2_k4["cold_med_ms"]) - float(i2_4l["cold_med_ms"]), 2)
        out["top_2gram"][bld] = {
            "step1_within_6c6cb151_band_minus_inline16_edge": {
                "bytes": s1_2_bytes,
                "warm_ms": s1_2_warm,
                "cold_ms": s1_2_cold,
            },
            "flat_span_dict_reduction_1lane_equiv_bytes": s2_2_bytes_saved,
            "band_minus_flat_1lane_equiv_bytes": int(b2["total_B"]) - flat_1l_equiv_bytes,
            "step2_within_e131368f_orig_1lane_minus_inline32_4lane": {
                "warm_ms": s2_2_warm,
                "cold_ms": s2_2_cold,
            },
            "additive_two_step_speed_sum": {
                "warm_ms": round(s1_2_warm + s2_2_warm, 2),
                "cold_ms": round(s1_2_cold + s2_2_cold, 2),
            },
        }
    return out


def structural_and_constructor_ledger(src):
    """Derive exact per-block census invariants and v8 phase breakdown."""
    all_rows = list(csv.DictReader(src["sl_census_tsv"].splitlines(), delimiter="\t"))
    assert len(all_rows) == 11_637

    census_summary = {}
    for split_name, predicate in [
        ("heldout_116", lambda r: r["held_out"] == "1" and r["d"] == "inf"),
        ("primary_233", lambda r: r["primary"] == "1" and r["d"] == "inf"),
    ]:
        ds = [r for r in all_rows if predicate(r)]
        fam_out = {}
        for fam in FAMILIES:
            sub = [r for r in ds if r["family"] == fam]
            m_sum = sum(int(r["m"]) for r in sub)
            r_sum = sum(int(r["r"]) for r in sub)
            a_sum = sum(int(r["a"]) for r in sub)
            b0_sum = sum(int(r["b0"]) for r in sub)
            wd_sum = sum(int(r["distinct_words"]) for r in sub)
            u1w_sum = sum(int(r["one_use_words"]) for r in sub)
            u1b_sum = sum(int(r["one_use_dict_bytes"]) for r in sub)
            reb_sum = sum(int(r["reused_dict_bytes"]) for r in sub)
            db_sum = sum(int(r["dict_bytes"]) for r in sub)
            assert u1b_sum + reb_sum == db_sum

            max_m = max(int(r["m"]) for r in sub)
            max_bits = max(1 if int(r["m"]) <= 1 else (int(r["m"]) - 1).bit_length() for r in sub)
            max_b0 = max(int(r["b0"]) for r in sub)
            b0_fits_u32 = sum(
                int(r["b0"])
                <= (1 << (32 - (1 if int(r["m"]) <= 1 else (int(r["m"]) - 1).bit_length())))
                for r in sub
            )
            edges_k = [int(r["m"]) * 4 / 1024.0 for r in sub]
            wspans_k = [(int(r["m"]) * 4 + int(r["distinct_words"]) * 8) / 1024.0 for r in sub]
            bspans_k = [(int(r["m"]) * 4 + int(r["b0"]) * 8) / 1024.0 for r in sub]
            e64_k = [int(r["m"]) * 8 / 1024.0 for r in sub]
            rew_sum = wd_sum - u1w_sum
            fam_out[fam] = {
                "blocks": len(sub),
                "m": m_sum,
                "max_m": max_m,
                "max_bits": max_bits,
                "a": a_sum,
                "b0": b0_sum,
                "max_b0": max_b0,
                "b0_over_r": round(b0_sum / r_sum, 4),
                "b0_over_m": round(b0_sum / m_sum, 4),
                "b0_fits_u32_blocks": b0_fits_u32,
                "distinct_words_gt1": wd_sum,
                "one_use_words": u1w_sum,
                "reused_words": rew_sum,
                "non_u1_bands": b0_sum - u1w_sum,
                "dict_bytes": db_sum,
                "u1_dict_bytes": u1b_sum,
                "u1_dict_pct": round(100.0 * u1b_sum / db_sum, 2),
                "reused_dict_bytes": reb_sum,
                "mean_u1_word_bytes": round(u1b_sum / u1w_sum, 2),
                "mean_reused_word_bytes": round(reb_sum / rew_sum, 2),
                "l2_256k_kib": {
                    "edges_med": round(statistics.median(edges_k), 1),
                    "edges_max": round(max(edges_k), 1),
                    "edges_gt256k": sum(x > 256.0 for x in edges_k),
                    "edges_plus_wspans_med": round(statistics.median(wspans_k), 1),
                    "edges_plus_wspans_max": round(max(wspans_k), 1),
                    "edges_plus_wspans_gt256k": sum(x > 256.0 for x in wspans_k),
                    "edges_plus_bspans_med": round(statistics.median(bspans_k), 1),
                    "edges_plus_bspans_max": round(max(bspans_k), 1),
                    "edges_plus_bspans_gt256k": sum(x > 256.0 for x in bspans_k),
                    "edges64_med": round(statistics.median(e64_k), 1),
                    "edges64_max": round(max(e64_k), 1),
                    "edges64_gt256k": sum(x > 256.0 for x in e64_k),
                },
            }
        census_summary[split_name] = fam_out

    # Parse v8 raw rows (verify 580 total RAW rows across both builds).
    raw_count = 0
    v8_native_evict = {}
    for bld in ("baseline", "native"):
        for row in csv.reader(src[f"v8_{bld}_raw"].splitlines()):
            if not row or row[0] != "RAW":
                continue
            assert len(row) == 14
            raw_count += 1
            if bld == "native" and "HELDOUT" in row[1] and row[2] == "EVICT64":
                v8_native_evict.setdefault(row[3], []).append([int(v) / 1e6 for v in row[5:]])
    assert raw_count == 580

    phase_names = ["a6a", "a6b", "sort", "census", "dict", "rank", "wire", "emit"]
    v8_phases = {}
    for arm in ("ctrl_fwd", "ctrl_fwd_4lane", "v8_B4_lit_only", "v8_B4_lit_only_4l"):
        rs = v8_native_evict[arm]
        assert len(rs) == 7
        p = {
            name: round(statistics.median([r[i] for r in rs]), 2)
            for i, name in enumerate(phase_names)
        }
        p["C_med_ms"] = round(statistics.median([sum(r[:7]) for r in rs]), 2)
        p["CE_med_ms"] = round(statistics.median([sum(r[:8]) for r in rs]), 2)
        v8_phases[arm] = p

    ctrl = v8_phases["ctrl_fwd"]
    b4 = v8_phases["v8_B4_lit_only"]
    delta_c = round(b4["C_med_ms"] - ctrl["C_med_ms"], 2)
    scattered_phases = round(
        b4["rank"] + (b4["wire"] - ctrl["wire"]) + b4["census"] + b4["sort"], 2
    )
    return {
        "census_rows_checked": len(all_rows),
        "v8_raw_rows_checked": raw_count,
        "census": census_summary,
        "v8_native_evict64_ledger": {
            "arms": v8_phases,
            "b4_minus_ctrl_fwd_C_ms": delta_c,
            "b4_scattered_anchor_phases_ms": scattered_phases,
            "b4_scattered_components_ms": {
                "rank": b4["rank"],
                "wire_excess": round(b4["wire"] - ctrl["wire"], 2),
                "census": b4["census"],
                "sort": b4["sort"],
            },
        },
    }


def build_summary():
    """Run all immutable checks and assemble the deterministic summary."""
    src = read_sources()
    return {
        "sources": {k: {"commit": c, "path": p, "sha256": h} for k, (c, p, h) in SOURCES.items()},
        "kgram_4lane_audit": audit_kgram_4lane(src),
        "shared_arm_replication": check_shared_arms(src),
        "band_vs_direct_decomposition": band_vs_direct_decomposition(src),
        "structural_constructor_ledger": structural_and_constructor_ledger(src),
    }


def main():
    """CLI entry point for writing or verifying summary.json."""
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--write", action="store_true")
    group.add_argument("--check", action="store_true")
    args = parser.parse_args()

    payload = json.dumps(build_summary(), indent=2, sort_keys=True) + "\n"
    out = HERE / "summary.json"
    if args.write:
        out.write_text(payload)
        print(f"wrote {out}")
    else:
        assert out.exists(), f"missing {out}"
        assert out.read_text() == payload, "summary.json mismatch"
        print(
            "OK: 15 SHA-256 blobs, 100 kgram-4lane rows, 30 return-bands rows, 11,637 census rows, 580 v8 RAW rows verified"
        )


if __name__ == "__main__":
    main()
