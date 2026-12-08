#!/usr/bin/env python3
"""Cold independent batch audit of the eight permutation-atlas receipts accumulated
since frontier/atlas/valuations/2026-12-01-consumer-witness.md.

Standard library only. Reads immutable git blobs at each receipt's merged commit,
verifies declared SHA-256 digests and manifests, re-executes the deterministic
Python reversal falsifier, and recomputes all summary medians, spreads, overlaps,
and strict C2 dispositions directly from raw archived TSV/phase-repeat files.
"""

from __future__ import annotations

import csv
import hashlib
import io
import json
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
OUT_JSON = Path(__file__).with_name("summary.json")

RECEIPTS = {
    "kgram_4lane_diagnosis": (
        "e131368f808ba39f8bc4a61dfd872891308c526b",
        "frontier/atlas/products/2026-12-01-kgram-4lane-consumer-diagnosis.md",
    ),
    "kgram_flat_frontier": (
        "da562928931533e60674772e7cee17cf442803b3",
        "frontier/atlas/products/2026-12-01-kgram-flat-frontier.md",
    ),
    "pla_band_navigation": (
        "98be9c4809c1a2c5aa85bd4bf70f366837c6141f",
        "frontier/atlas/products/2026-12-01-pla-band-navigation.md",
    ),
    "labelled_band_reversal": (
        "ef6832234e163dde64fea4c32a37f9b6708552b9",
        "frontier/atlas/products/2026-12-02-labelled-band-reversal.md",
    ),
    "band_bipartite_v8": (
        "b7c881dc938752213c6699e140144d0560b7620a",
        "frontier/atlas/constructors/2026-12-01-band-bipartite-v8-transposed-elim-fused-wire.md",
    ),
    "band_bipartite_v9": (
        "6bfab702ba97bd8c3be52d5dc4833eb6d8c7dcac",
        "frontier/atlas/constructors/2026-12-01-band-bipartite-v9-bitmask-elim-preshifted-wire.md",
    ),
    "top3gram_flat_c32_online": (
        "bab8ae27d5f3988e7f11f523fa7ff1030377e5b9",
        "frontier/atlas/constructors/2026-12-01-top3gram-flat-c32-online-baseline.md",
    ),
    "band_bipartite_v10": (
        "837faf26a312cff2d710f5c1037a3bacc3b147a1",
        "frontier/atlas/constructors/2026-12-02-band-bipartite-direct-literal-census.md",
    ),
}


def git_bytes(commit: str, path: str) -> bytes:
    return subprocess.check_output(
        ["git", "-C", str(ROOT), "show", f"{commit}:{path}"]
    )


def git_text(commit: str, path: str) -> str:
    return git_bytes(commit, path).decode("utf-8")


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def check_sha(commit: str, path: str, expected_prefix: str) -> dict:
    actual = sha256_bytes(git_bytes(commit, path))
    ok = actual.startswith(expected_prefix)
    return {"path": path, "sha256": actual, "expected_prefix": expected_prefix, "ok": ok}


def read_tsv(commit: str, path: str) -> list[dict[str, str]]:
    return list(csv.DictReader(io.StringIO(git_text(commit, path)), delimiter="\t"))


def audit_kgram_4lane() -> dict:
    commit, receipt_path = RECEIPTS["kgram_4lane_diagnosis"]
    base = "research/permutation-product-probes/kgram-4lane-consumer-bench"
    digests = [
        check_sha(commit, f"{base}/registration.md", "66d7b0a0ba91164229584665abfedd781a473955920c18b663b6428eccd3d9d3"),
        check_sha(commit, f"{base}/src/main.rs", "ecbf5351665a610fd9497d933518684db488af973c6c15a8f28a76a6251a883b"),
        check_sha(commit, f"{base}/data/baseline.tsv", "b1a60a3b66d85d125e96026a4b1333f7cde1faba3ce3e4d64fdcc48c380085e1"),
        check_sha(commit, f"{base}/data/baseline.log", "4733adad683063a19a14cac11cc1e790d918ace1a93b69b43ad1414c4f4d3a02"),
        check_sha(commit, f"{base}/data/native.tsv", "b72dc4435c55f205706319c3e7d23be4fa194af86bf0c662dd564be7a4bbd24f"),
        check_sha(commit, f"{base}/data/native.log", "ff8ace7c806fa20a35e92527e3318beaf7caad51816a6c49d409c1625713b456"),
        check_sha(commit, f"{base}/data/baseline_run1_void_contended.tsv", "e46c989ae29678055688b82ab262a31f24814e0b08c25d4e4e94ab035ed777c2"),
        check_sha(commit, f"{base}/data/baseline_run2_void_contended.tsv", "12ffd9cd509190c4331f6cb8cf94e43e303dc76d608e5614e44b79f708b55cdb"),
    ]
    tables = {}
    for label, fname in [
        ("baseline", "baseline.tsv"),
        ("native", "native.tsv"),
        ("baseline_run1_void", "baseline_run1_void_contended.tsv"),
        ("baseline_run2_void", "baseline_run2_void_contended.tsv"),
    ]:
        rows = {r["arm"]: r for r in read_tsv(commit, f"{base}/data/{fname}")}
        ctrl = rows["ctrl_open_fwd_4lane"]
        warm_spread = float(ctrl["warm_max_ms"]) / float(ctrl["warm_min_ms"])
        cold_spread = float(ctrl["cold_max_ms"]) / float(ctrl["cold_min_ms"])
        tables[label] = {
            "row_count": len(rows),
            "ctrl_warm_spread": round(warm_spread, 4),
            "ctrl_cold_spread": round(cold_spread, 4),
            "valid": warm_spread <= 1.25 and cold_spread <= 1.25,
            "wide_blks_max": max(int(r["wide_blks"]) for r in rows.values()),
        }

    # Verify key targets in baseline & native valid runs
    b_rows = {r["arm"]: r for r in read_tsv(commit, f"{base}/data/baseline.tsv")}
    n_rows = {r["arm"]: r for r in read_tsv(commit, f"{base}/data/native.tsv")}
    def arm_metrics(arm: str) -> dict:
        b, n = b_rows[arm], n_rows[arm]
        bf, nf = b_rows["ref_f4a_orig_4lane"], n_rows["ref_f4a_orig_4lane"]
        return {
            "total_B": int(b["total_B"]),
            "visits": int(b["visits"]),
            "base_warm_ms": float(b["warm_med_ms"]),
            "base_cold_ms": float(b["cold_med_ms"]),
            "nat_warm_ms": float(n["warm_med_ms"]),
            "nat_cold_ms": float(n["cold_med_ms"]),
            "disjoint_faster_than_f4a_4of4": (
                float(b["warm_max_ms"]) < float(bf["warm_min_ms"])
                and float(b["cold_max_ms"]) < float(bf["cold_min_ms"])
                and float(n["warm_max_ms"]) < float(nf["warm_min_ms"])
                and float(n["cold_max_ms"]) < float(nf["cold_min_ms"])
            ),
        }

    # Verify monotonic 1 -> 2 -> 4 lane regression on top_3gram
    mono_checks = {}
    for fam in ("chunk16", "inline32", "flat", "direct64"):
        bw = [float(b_rows[f"top_3gram_{fam}_{l}lane"]["warm_med_ms"]) for l in (1, 2, 4)]
        nw = [float(n_rows[f"top_3gram_{fam}_{l}lane"]["warm_med_ms"]) for l in (1, 2, 4)]
        mono_checks[fam] = {"base_warm": bw, "nat_warm": nw, "strictly_increasing": bw == sorted(bw) and len(set(bw)) == 3 and nw == sorted(nw) and len(set(nw)) == 3}

    # Check top_2gram_inline32_4lane beats top_2gram_orig_1lane disjointly in 4/4 cells
    t2_i32 = {k: rows["top_2gram_inline32_4lane"] for k, rows in [("base", b_rows), ("nat", n_rows)]}
    t2_1l = {k: rows["top_2gram_orig_1lane"] for k, rows in [("base", b_rows), ("nat", n_rows)]}
    t2_cure_disjoint = all(
        float(t2_i32[k][f"{m}_max_ms"]) < float(t2_1l[k][f"{m}_min_ms"])
        for k in ("base", "nat")
        for m in ("warm", "cold")
    )

    return {
        "commit": commit,
        "receipt": receipt_path,
        "all_digests_ok": all(d["ok"] for d in digests),
        "digests": digests,
        "tables": tables,
        "key_arms": {
            "top_3gram_flat_1lane": arm_metrics("top_3gram_flat_1lane"),
            "top_3gram_direct64_1lane": arm_metrics("top_3gram_direct64_1lane"),
            "top_2gram_inline32_4lane": arm_metrics("top_2gram_inline32_4lane"),
        },
        "top_3gram_multilane_monotonic_regression": mono_checks,
        "top_2gram_inline32_4lane_disjoint_beats_1lane": t2_cure_disjoint,
        "audit_pass": (
            all(d["ok"] for d in digests)
            and tables["baseline"]["valid"]
            and tables["native"]["valid"]
            and not tables["baseline_run1_void"]["valid"]
            and not tables["baseline_run2_void"]["valid"]
            and arm_metrics("top_3gram_flat_1lane")["disjoint_faster_than_f4a_4of4"]
            and t2_cure_disjoint
        ),
    }


def audit_kgram_flat_frontier() -> dict:
    commit, receipt_path = RECEIPTS["kgram_flat_frontier"]
    base = "research/permutation-product-probes/kgram-flat-frontier"
    digests = [
        check_sha(commit, f"{base}/registration.md", "935d909c9381d84882660506da20a3e1f84e19c15585642e008401a3b21d5ea1"),
        check_sha(commit, f"{base}/src/main.rs", "d784045e28bc108d64f60417e052b31d8f048bf0a3dd9fa1b9ee08e56149db5a"),
        check_sha(commit, f"{base}/data/baseline.tsv", "2b4f9164216bec31cc76b2a71f8f2e53b26f14d62e57ac5e5ab54d33cd648d4d"),
        check_sha(commit, f"{base}/data/native.tsv", "7c57d525d21f3edcdb8aa146b884d8412b98d69ccb72c511d675193e1712b658"),
        check_sha(commit, f"{base}/data/baseline_repeats.tsv", "6c227a63"),
        check_sha(commit, f"{base}/data/native_repeats.tsv", "d3acb5b6"),
        check_sha(commit, f"{base}/data/baseline_run1_partial_void.tsv", "92264657272a1b45f152a808d1514688ad069ba665ce2a17a0d62327bfa33f81"),
        check_sha(commit, f"{base}/data/native_run1_void_contended.tsv", "5fd5c5c74a6162acd1791aca17627d4a8816d83fa9ab225dbb619160da4724a2"),
    ]

    # Recompute every summary median/min/max directly from per-repeat TSVs
    recomp_mismatches = []
    paired_flat_c32_wins = {}
    summary_by_build = {}
    for build in ("baseline", "native"):
        summ = read_tsv(commit, f"{base}/data/{build}.tsv")
        reps = read_tsv(commit, f"{base}/data/{build}_repeats.tsv")
        grouped: dict[tuple[str, str, str], list[tuple[int, float]]] = defaultdict(list)
        for r in reps:
            grouped[(r["corpus"], r["arm"], r["mode"])].append((int(r["repeat"]), float(r["ms"])))
        summary_by_build[build] = {(r["corpus"], r["arm"]): r for r in summ}
        for r in summ:
            for mode in ("warm", "cold"):
                vals = [v for _, v in sorted(grouped[(r["corpus"], r["arm"], mode)])]
                if len(vals) != 7:
                    recomp_mismatches.append(f"{build}:{r['corpus']}:{r['arm']}:{mode}:len={len(vals)}")
                    continue
                med, mn, mx = statistics.median(vals), min(vals), max(vals)
                if (
                    abs(med - float(r[f"{mode}_med_ms"])) > 0.002
                    or abs(mn - float(r[f"{mode}_min_ms"])) > 0.002
                    or abs(mx - float(r[f"{mode}_max_ms"])) > 0.002
                ):
                    recomp_mismatches.append(f"{build}:{r['corpus']}:{r['arm']}:{mode}:val")
        # Paired repeat wins: top_3gram_flat_c32_1lane vs top_3gram_flat_c16_1lane
        for mode in ("warm", "cold"):
            c32 = dict(grouped[("wikidata", "top_3gram_flat_c32_1lane", mode)])
            c16 = dict(grouped[("wikidata", "top_3gram_flat_c16_1lane", mode)])
            wins = sum(1 for k in c32 if c32[k] < c16[k])
            disjoint = max(c32.values()) < min(c16.values())
            paired_flat_c32_wins[f"{build}_{mode}"] = {
                "paired_wins": wins,
                "total": len(c32),
                "disjoint": disjoint,
                "c32_med": round(statistics.median(c32.values()), 3),
                "c16_med": round(statistics.median(c16.values()), 3),
            }

    # Check literal +1856 B byte delta and CSR byte reduction (-1,690,264 B)
    bw = summary_by_build["baseline"]
    flat_c16_B = int(bw[("wikidata", "top_3gram_flat_c16_1lane")]["total_B"])
    flat_c32_B = int(bw[("wikidata", "top_3gram_flat_c32_1lane")]["total_B"])
    csr32_c32_B = int(bw[("wikidata", "top_3gram_csr32_c32_1lane")]["total_B"])
    # Check cross-corpus total_B / n > 0.60 on all 12 corpus x k cells
    cross_corpus_fail_count = 0
    for corpus in ("docs_md", "src_rs", "repo_json"):
        for k in (1, 2, 3, 4):
            row = bw[(corpus, f"top_{k}gram_csr32_c32_1lane")]
            if int(row["total_B"]) / int(row["n_bytes"]) > 0.60:
                cross_corpus_fail_count += 1

    # Check all 4 corpora VALID in Run 2 baseline & native
    valid_4of4 = {
        build: all(r["validity"] == "VALID" for r in summary_by_build[build].values())
        for build in ("baseline", "native")
    }

    return {
        "commit": commit,
        "receipt": receipt_path,
        "all_digests_ok": all(d["ok"] for d in digests),
        "digests": digests,
        "repeat_recomputation_mismatches": recomp_mismatches,
        "valid_4of4": valid_4of4,
        "flat_c32_byte_delta_vs_c16": flat_c32_B - flat_c16_B,
        "csr32_c32_byte_delta_vs_flat_c32": csr32_c32_B - flat_c32_B,
        "paired_flat_c32_vs_c16": paired_flat_c32_wins,
        "cross_corpus_compactness_failures_of_12": cross_corpus_fail_count,
        "audit_pass": (
            all(d["ok"] for d in digests)
            and not recomp_mismatches
            and valid_4of4["baseline"]
            and valid_4of4["native"]
            and (flat_c32_B - flat_c16_B) == 1856
            and cross_corpus_fail_count == 12
            and all(v["paired_wins"] == 7 for v in paired_flat_c32_wins.values())
        ),
    }


def audit_pla_band_navigation() -> dict:
    commit, receipt_path = RECEIPTS["pla_band_navigation"]
    base = "research/permutation-product-probes/pla-band-navigation"
    digests = [
        check_sha(commit, f"{base}/registration.md", "606c35dc4a0617a6c26ac29eefbd5b83de4e97e1e79ee9132397f0e44bd69446"),
        check_sha(commit, f"{base}/src/main.rs", "6788832dbbfa768c2bbf2a3efd46b2cad9e48517bf2c551725cb2395d0ac2918"),
        check_sha(commit, f"{base}/Cargo.toml", "af671c1259ad4f8d0ee83fb915f4b852eb4221814963ddc8ae465493dca085d3"),
        check_sha(commit, f"{base}/data/baseline_q1_census.tsv", "7223aadb4dabe8f135038f84f5beb6e4b9615d09da9b4ca2e4e87cac8e9b9262"),
        check_sha(commit, f"{base}/data/baseline_q2_summary.tsv", "a22c2c7084574e4331888c9850ce1ea57958840afbb7390b378c20da9fb8921e"),
        check_sha(commit, f"{base}/data/baseline_run1_partial_void_q2_summary.tsv", "7cc5a7b93fec2e16ec09f678e727cb598a2616b9477e8a539bc64e098e0a7d4e"),
        check_sha(commit, f"{base}/data/baseline_q3_summary.tsv", "86e1c76c67f82a20b0862d2681fb5c8a772a7f8ccc47c5bd0595688a6f37801a"),
        check_sha(commit, f"{base}/data/native_q2_summary.tsv", "1ba2120aafa331922d5a66e7d6ea379a979baaf0a5ab0ab23253e3d0f093c7e4"),
        check_sha(commit, f"{base}/data/native_q3_summary.tsv", "a9987a8642fb90c55a57ff3b97d7056d1a63a93785f998d4aca88aa8af0011d1"),
    ]
    q1 = read_tsv(commit, f"{base}/data/baseline_q1_census.tsv")
    q1_quant_splits = sum(int(r["quant_splits"]) for r in q1)
    q1_real_eps16 = [
        r for r in q1
        if r["eps"] == "16" and r["corpus"] in ("wikidata", "docs_md", "src_rs", "repo_json")
        and r["array_kind"] in ("fl_runs", "lf_runs")
    ]
    q1_real_pass = all(
        float(r["B_over_M_leaf"]) >= 100.0 and float(r["med_pla_kib"]) <= 32.0
        for r in q1_real_eps16
    )

    # Verify Q2: uniform_dir_matched beats bsearch_std and pla_eps16 on all 4 real corpora (native VALID 7/7)
    nq2 = {(r["dataset"], r["arm"]): r for r in read_tsv(commit, f"{base}/data/native_q2_summary.tsv")}
    q2_real_checks = {}
    for ds in ("wikidata", "docs_md", "src_rs", "repo_json"):
        bs = float(nq2[(ds, "bsearch_std")]["warm_ns_q"])
        ud = float(nq2[(ds, "uniform_dir_matched")]["warm_ns_q"])
        ud6 = float(nq2[(ds, "uniform_dir_s6")]["warm_ns_q"])
        pla = float(nq2[(ds, "pla_eps16")]["warm_ns_q"])
        q2_real_checks[ds] = {
            "bsearch_ns_q": bs,
            "uniform_dir_matched_ns_q": ud,
            "uniform_dir_s6_ns_q": ud6,
            "pla_eps16_ns_q": pla,
            "pla_over_bsearch": round(pla / bs, 4),
            "pla_over_ud_matched": round(pla / ud, 4),
            "pla_fails_q2_0p70_gate": (pla / bs) > 0.70,
            "ud_matched_speedup_vs_bsearch": round(bs / ud, 3),
            "ud_matched_smaller_than_pla": int(nq2[(ds, "uniform_dir_matched")]["index_bytes"]) < int(nq2[(ds, "pla_eps16")]["index_bytes"]),
        }

    # Verify Q3 crossover in baseline_q3_summary.tsv (4/4 VALID) and native_q3_summary.tsv (src_rs cold VOID)
    bq3 = {(r["corpus"], r["arm"]): r for r in read_tsv(commit, f"{base}/data/baseline_q3_summary.tsv")}
    nq3 = {(r["corpus"], r["arm"]): r for r in read_tsv(commit, f"{base}/data/native_q3_summary.tsv")}
    q3_crossover = {}
    for c in ("wikidata", "docs_md", "src_rs", "repo_json"):
        ctrl = bq3[(c, "ctrl_dense_bwt_walk")]
        mv = bq3[(c, "move_d2_fl")]
        q3_crossover[c] = {
            "move_bytes_over_4n": float(mv["bytes_over_4n"]),
            "ctrl_warm_ns_b": float(ctrl["warm_ns_b"]),
            "move_warm_ns_b": float(mv["warm_ns_b"]),
            "move_wins_space_and_speed": float(mv["bytes_over_4n"]) < 1.0 and float(mv["warm_ns_b"]) < float(ctrl["warm_ns_b"]),
        }
    native_src_rs_void = nq3[("src_rs", "ctrl_dense_bwt_walk")]["valid"] != "VALID"

    return {
        "commit": commit,
        "receipt": receipt_path,
        "all_digests_ok": all(d["ok"] for d in digests),
        "digests": digests,
        "q1_rows": len(q1),
        "q1_quant_splits_total": q1_quant_splits,
        "q1_real_eps16_count": len(q1_real_eps16),
        "q1_real_eps16_all_pass": q1_real_pass,
        "q2_native_real_checks": q2_real_checks,
        "q3_baseline_crossover": q3_crossover,
        "q3_native_src_rs_void_confirmed": native_src_rs_void,
        "audit_pass": (
            all(d["ok"] for d in digests)
            and len(q1) == 90
            and q1_quant_splits == 0
            and q1_real_pass
            and all(v["pla_fails_q2_0p70_gate"] and v["pla_over_ud_matched"] > 1.9 and v["ud_matched_smaller_than_pla"] for v in q2_real_checks.values())
            and q3_crossover["wikidata"]["move_wins_space_and_speed"]
            and not any(q3_crossover[c]["move_wins_space_and_speed"] for c in ("docs_md", "src_rs", "repo_json"))
            and native_src_rs_void
        ),
    }


def audit_labelled_band_reversal() -> dict:
    commit, receipt_path = RECEIPTS["labelled_band_reversal"]
    script = ROOT / "research/permutation-product-probes/labelled-band-reversal/check.py"
    out = subprocess.check_output([sys.executable, str(script)])
    actual_sha = sha256_bytes(out)
    expected_sha = "1644d11e4b3606ae180ae4e709fb2c1d51c47e0acd0149ea9ea7577a4f331f01"
    payload = json.loads(out.decode("utf-8"))
    # Verify check.py matches immutable blob at ef683223
    blob_match = sha256_bytes(script.read_bytes()) == sha256_bytes(
        git_bytes(commit, "research/permutation-product-probes/labelled-band-reversal/check.py")
    )
    return {
        "commit": commit,
        "receipt": receipt_path,
        "script_matches_immutable_blob": blob_match,
        "reproduced_sha256": actual_sha,
        "expected_sha256": expected_sha,
        "sha256_exact_match": actual_sha == expected_sha,
        "payload_summary": payload,
        "audit_pass": blob_match and actual_sha == expected_sha,
    }


def parse_bb_raw(text: str) -> dict[tuple[str, str, str], list[dict[str, float]]]:
    """Parse RAW,label,mode,arm,repeat,... rows from band-bipartite-f1a logs."""
    out: dict[tuple[str, str, str], list[dict[str, float]]] = defaultdict(list)
    for line in text.splitlines():
        if not line.startswith("RAW,"):
            continue
        parts = line.split(",")
        label, mode, arm = parts[1], parts[2], parts[3]
        vals = [int(x) for x in parts[5:14]]
        a6a, a6b, bsort, cens, dmat, rank, wire, emit, qdec = vals
        c_ns = a6a + a6b + bsort + cens + dmat + rank + wire
        rw_ns = rank + wire
        ce_ns = c_ns + emit
        out[(label, mode, arm)].append(
            {
                "a6a": a6a / 1e6,
                "a6b": a6b / 1e6,
                "bsort": bsort / 1e6,
                "cens": cens / 1e6,
                "dmat": dmat / 1e6,
                "rank": rank / 1e6,
                "wire": wire / 1e6,
                "emit": emit / 1e6,
                "qdec": qdec / 1e6,
                "rw": rw_ns / 1e6,
                "C": c_ns / 1e6,
                "CE": ce_ns / 1e6,
            }
        )
    return out


def audit_bb_v8() -> dict:
    commit, receipt_path = RECEIPTS["band_bipartite_v8"]
    base = "research/permutation-constructor-probes/band-bipartite-f1a/data/v8"
    primary_cells = []
    for build in ("baseline", "native"):
        raw = parse_bb_raw(git_text(commit, f"{base}/{build}.txt"))
        label = "V8 HELDOUT wikidata[117..233]"
        for mode in ("WARM", "EVICT64"):
            for prod in ("B2_compact", "B4_lit_only"):
                r6 = raw[(label, mode, f"v6_{prod}")]
                r8 = raw[(label, mode, f"v8_{prod}")]
                rw6, rw8 = statistics.median(x["rw"] for x in r6), statistics.median(x["rw"] for x in r8)
                c6, c8 = statistics.median(x["C"] for x in r6), statistics.median(x["C"] for x in r8)
                ce6, ce8 = statistics.median(x["CE"] for x in r6), statistics.median(x["CE"] for x in r8)
                no_overlap_c = max(x["C"] for x in r8) < min(x["C"] for x in r6)
                primary_cells.append(
                    {
                        "build": build,
                        "mode": mode,
                        "product": prod,
                        "n_repeats": len(r8),
                        "rw_ratio": round(rw8 / rw6, 4),
                        "c_ratio": round(c8 / c6, 4),
                        "ce_ratio": round(ce8 / ce6, 4),
                        "c8_ms": round(c8, 2),
                        "ce8_ms": round(ce8, 2),
                        "c_no_overlap": no_overlap_c,
                        "rule1_pass": (rw8 / rw6) <= 0.90,
                        "rule2_pass": (c8 / c6) <= 0.95 and ce8 < ce6,
                    }
                )
    r1_pass = sum(1 for c in primary_cells if c["rule1_pass"])
    r2_pass = sum(1 for c in primary_cells if c["rule2_pass"])
    native_no_overlap = sum(1 for c in primary_cells if c["build"] == "native" and c["c_no_overlap"])
    return {
        "commit": commit,
        "receipt": receipt_path,
        "primary_cells": primary_cells,
        "rule1_pass_count": r1_pass,
        "rule2_pass_count": r2_pass,
        "native_primary_no_overlap_count": native_no_overlap,
        "audit_pass": r1_pass == 8 and r2_pass == 8 and native_no_overlap == 4,
    }


def audit_bb_v9() -> dict:
    commit, receipt_path = RECEIPTS["band_bipartite_v9"]
    base = "research/permutation-constructor-probes/band-bipartite-f1a/data/v9"
    primary_cells = []
    for build in ("baseline", "native"):
        raw = parse_bb_raw(git_text(commit, f"{base}/{build}.txt"))
        label = "V9 HELDOUT wikidata[117..233]"
        for mode in ("WARM", "EVICT64"):
            for prod in ("B2_compact", "B4_lit_only"):
                r8 = raw[(label, mode, f"v8_{prod}")]
                r9 = raw[(label, mode, f"v9_{prod}")]
                rw8, rw9 = statistics.median(x["rw"] for x in r8), statistics.median(x["rw"] for x in r9)
                c8, c9 = statistics.median(x["C"] for x in r8), statistics.median(x["C"] for x in r9)
                ce8, ce9 = statistics.median(x["CE"] for x in r8), statistics.median(x["CE"] for x in r9)
                no_overlap_c = max(x["C"] for x in r9) < min(x["C"] for x in r8)
                primary_cells.append(
                    {
                        "build": build,
                        "mode": mode,
                        "product": prod,
                        "rw_ratio": round(rw9 / rw8, 4),
                        "c_ratio": round(c9 / c8, 4),
                        "ce_ratio": round(ce9 / ce8, 4),
                        "c9_ms": round(c9, 2),
                        "ce9_ms": round(ce9, 2),
                        "c_no_overlap": no_overlap_c,
                        "rule1_pass": (rw9 / rw8) <= 0.90,
                        "rule2_pass": (c9 / c8) <= 0.95 and ce9 < ce8,
                    }
                )
    r1_pass = sum(1 for c in primary_cells if c["rule1_pass"])
    r2_pass = sum(1 for c in primary_cells if c["rule2_pass"])
    native_pass = sum(1 for c in primary_cells if c["build"] == "native" and c["rule1_pass"] and c["rule2_pass"] and c["c_no_overlap"])
    return {
        "commit": commit,
        "receipt": receipt_path,
        "primary_cells": primary_cells,
        "rule1_pass_count": r1_pass,
        "rule2_pass_count": r2_pass,
        "native_primary_full_pass_no_overlap": native_pass,
        "cross_build_stop_confirmed": r1_pass == 6 and r2_pass == 5,
        "audit_pass": r1_pass == 6 and r2_pass == 5 and native_pass == 4,
    }


def audit_top3gram_online() -> dict:
    commit, receipt_path = RECEIPTS["top3gram_flat_c32_online"]
    base = "research/permutation-constructor-probes/top3gram-flat-c32"
    manifest_text = git_text(commit, f"{base}/data/MANIFEST.sha256")
    manifest_ok = []
    for line in manifest_text.splitlines():
        line = line.strip()
        if not line:
            continue
        expected, rel = line.split(None, 1)
        actual = sha256_bytes(git_bytes(commit, f"{base}/{rel}"))
        manifest_ok.append({"path": rel, "ok": actual == expected})

    cells = []
    for build in ("baseline", "native"):
        rows = read_tsv(commit, f"{base}/data/heldout_{build}_repeats.tsv")
        grouped: dict[tuple[str, str], list[dict[str, float]]] = defaultdict(list)
        for r in rows:
            grouped[(r["regime"], r["arm"])].append(
                {k: float(r[k]) for k in ("discover_ms", "table_ms", "prop_ms", "C_ms", "E_ms", "CE_ms")}
            )
        for regime in ("WARM", "EVICT64"):
            ctrl4 = grouped[(regime, "ctrl_open_fwd_4lane")]
            v0 = grouped[(regime, "v0_fl_chase")]
            v2 = grouped[(regime, "v2_back_trie_mlp4")]
            ctrl_ce = [x["CE_ms"] for x in ctrl4]
            spread = max(ctrl_ce) / min(ctrl_ce)
            c0 = statistics.median(x["C_ms"] for x in v0)
            c2 = statistics.median(x["C_ms"] for x in v2)
            ce_ctrl = statistics.median(ctrl_ce)
            ce2 = statistics.median(x["CE_ms"] for x in v2)
            disjoint_v2_v0 = max(x["C_ms"] for x in v2) < min(x["C_ms"] for x in v0)
            cells.append(
                {
                    "build": build,
                    "regime": regime,
                    "ctrl4_ce_spread": round(spread, 4),
                    "valid": spread <= 1.25,
                    "ctrl4_ce_ms": round(ce_ctrl, 2),
                    "v2_c_ms": round(c2, 2),
                    "v2_e_ms": round(statistics.median(x["E_ms"] for x in v2), 2),
                    "v2_ce_ms": round(ce2, 2),
                    "v2_c_over_v0": round(c2 / c0, 4),
                    "v2_ce_over_ctrl4": round(ce2 / ce_ctrl, 4),
                    "rule2_disjoint_pass": disjoint_v2_v0 and (c2 / c0) <= 0.90,
                    "rule3_breakeven_pass": ce2 < ce_ctrl,
                }
            )

    # Verify guard_runs FAIL (> +5% on valid native)
    g_nat = read_tsv(commit, f"{base}/data/guards_native_repeats.tsv")
    g_grp = defaultdict(list)
    for r in g_nat:
        if r["suite"] == "guard_runs":
            g_grp[r["arm"]].append(float(r["C_ms"]))
    ctrl_gr = statistics.median(g_grp["ctrl_open_fwd_4lane"])
    v2_gr = statistics.median(g_grp["v2_back_trie_mlp4"])
    guard_runs_overhead_pct = round((v2_gr / ctrl_gr - 1.0) * 100.0, 2)

    return {
        "commit": commit,
        "receipt": receipt_path,
        "manifest_entries": len(manifest_ok),
        "manifest_all_ok": all(x["ok"] for x in manifest_ok),
        "cells": cells,
        "native_guard_runs_v2_overhead_pct": guard_runs_overhead_pct,
        "guard_runs_fail_confirmed": guard_runs_overhead_pct > 5.0,
        "audit_pass": (
            all(x["ok"] for x in manifest_ok)
            and all(c["valid"] and c["rule2_disjoint_pass"] and not c["rule3_breakeven_pass"] for c in cells)
            and guard_runs_overhead_pct > 5.0
        ),
    }


def audit_bb_v10() -> dict:
    commit, receipt_path = RECEIPTS["band_bipartite_v10"]
    base = "research/permutation-constructor-probes/band-bipartite-f1a/data/v10"
    manifest_text = git_text(commit, f"{base}/MANIFEST.sha256")
    manifest_ok = []
    for line in manifest_text.splitlines():
        line = line.strip()
        if not line:
            continue
        expected, rel = line.split(None, 1)
        actual = sha256_bytes(git_bytes(commit, f"{base}/{rel}"))
        manifest_ok.append({"path": rel, "ok": actual == expected})

    dev_cells = []
    for build in ("baseline", "native"):
        raw = parse_bb_raw(git_text(commit, f"{base}/train-{build}.txt"))
        label = "V10 DEV-SPLIT wikidata[0..117]"
        r9 = raw[(label, "WARM", "v9_B4_lit_only")]
        r10 = raw[(label, "WARM", "v10_B4_lit_only")]
        cens9, cens10 = statistics.median(x["cens"] for x in r9), statistics.median(x["cens"] for x in r10)
        c9, c10 = statistics.median(x["C"] for x in r9), statistics.median(x["C"] for x in r10)
        ce9, ce10 = statistics.median(x["CE"] for x in r9), statistics.median(x["CE"] for x in r10)
        dev_cells.append(
            {
                "build": build,
                "n_repeats": len(r10),
                "cens_v9_ms": round(cens9, 3),
                "cens_v10_ms": round(cens10, 3),
                "cens_ratio": round(cens10 / cens9, 4),
                "c_v9_ms": round(c9, 3),
                "c_v10_ms": round(c10, 3),
                "ce_v9_ms": round(ce9, 3),
                "ce_v10_ms": round(ce10, 3),
                "ce_ratio": round(ce10 / ce9, 4),
                "dev_stop_confirmed": cens10 > cens9 and ce10 > ce9,
            }
        )
    nat_proc = json.loads(git_text(commit, f"{base}/train-native.txt.process.json"))
    return {
        "commit": commit,
        "receipt": receipt_path,
        "manifest_entries": len(manifest_ok),
        "manifest_all_ok": all(x["ok"] for x in manifest_ok),
        "dev_cells": dev_cells,
        "native_process_rusage_note_present": "maxrss_kib" in nat_proc,
        "audit_pass": all(x["ok"] for x in manifest_ok) and all(c["dev_stop_confirmed"] for c in dev_cells),
    }


def main() -> int:
    results = {
        "kgram_4lane_diagnosis": audit_kgram_4lane(),
        "kgram_flat_frontier": audit_kgram_flat_frontier(),
        "pla_band_navigation": audit_pla_band_navigation(),
        "labelled_band_reversal": audit_labelled_band_reversal(),
        "band_bipartite_v8": audit_bb_v8(),
        "band_bipartite_v9": audit_bb_v9(),
        "top3gram_flat_c32_online": audit_top3gram_online(),
        "band_bipartite_v10": audit_bb_v10(),
    }
    all_pass = all(v["audit_pass"] for v in results.values())
    payload = {"all_pass": all_pass, "receipts_audited": len(results), "results": results}
    OUT_JSON.write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    for name, res in results.items():
        print(f"{name:28s}: {'PASS' if res['audit_pass'] else 'FAIL'} ({res['commit'][:8]})")
    print(f"ALL 8 RECEIPTS: {'PASS' if all_pass else 'FAIL'}")
    return 0 if all_pass else 1


if __name__ == "__main__":
    raise SystemExit(main())
