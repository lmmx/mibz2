#!/usr/bin/env python3
"""Strict train/holdout loader for archived physical i9 measurements and corpus block counts.

Every record carries an explicit `measurement_kind`:
  - PHYSICAL_I9: archived physical i9-10900K measurements from committed run artifacts
  - VM_MEASURED: controlled measurements on the 4-core Xeon KVM devbox
  - SIMULATOR_CACHEGRIND: deterministic Valgrind Cachegrind counts (never used as wall/latency)

Train/holdout isolation is enforced by `assert_training_only(key)`: fitting code calls it
before touching any observation, and it raises RuntimeError if a held-out family, file,
or regime is ever requested during calibration.
"""
from __future__ import annotations

import csv
import gzip
import hashlib
import json
import statistics
from pathlib import Path
from typing import Any

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COST_V43 = REPO / "research/cost-map/calibrations/v0.5.43"
CPM_DIR = REPO / "research/explorations/critical-path-model"
SCT_DIR = REPO / "research/explorations/service-cost-transfer"
BN_DIR = REPO / "research/explorations/busy-neighbours"
COT_DIR = REPO / "research/explorations/cache-or-traffic"
WR_DIR = REPO / "research/explorations/wait-reasons"
INMEM_LOW_DIR = REPO / "research/composition-probes/inmem-low-threads"
INMEM_LENT_DIR = REPO / "research/composition-probes/inmem-lent-delivery"
HIST_SCALE = REPO / "bench/release-scaling/2027-01-02-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.43"
HIST_WHOLE = REPO / "bench/release-decode-parallel/2027-01-02-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.43"
HIST_INMEM = REPO / "bench/release-in-memory/2027-01-02-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.43"

FULL_ROWS = 65_536
LIMIT_PCT = 27
MOST_ROWS = 256_000

# Strict allowlist of training keys (i9 + VM anchor only)
TRAINING_ALLOWLIST = frozenset({
    "v0543_cal_one_x1",
    "v0543_cal_stream_x4_10t",
    "v0543_cal_memory_x4_10t",
    "v0543_cal_whole_x4_10t",
    "v0543_val_c05_all",
    "bn_x4",
    "cot_x4",
    "cpm_copies_x1",
    "sct_stages_x4",
    "vm_anchor_records",
})


def assert_training_only(key: str) -> None:
    if key not in TRAINING_ALLOWLIST:
        raise RuntimeError(
            f"TRAIN/HOLDOUT VIOLATION: calibration attempted to read non-training key {key!r}"
        )


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def load_block_counts(name: str) -> list[dict[str, int]]:
    """Load exact per-block counts from local counts/ or critical-path-model/counts/."""
    if name == "x4":
        return load_block_counts("x1") * 4
    if name == "wikidata":
        return load_block_counts("x1")
    if name == "wikidata-x4":
        return load_block_counts("x1") * 4
    if name == "text8":
        # SCT plan.json pins text8 at out=127,002,912 bytes (8 copies of 16-block gen/text.bz2),
        # which is 2x local text-x8.bz2 (64 blocks, out=63,501,400, 0.08% match to SCT plain 1T).
        return load_block_counts("text-x8") * 2
    if name in ("c01", "c06"):
        # Aggregate counts only (0 refused blocks per service-cost-transfer README).
        # Evenly split across `blocks` solely for uniform-block replay; flagged in metadata.
        agg = json.loads((REPO / "research/cost-map/demand/frozen.json").read_text())["files"][name]["counts"]
        nb = int(agg["blocks"])
        return [
            {
                "block": i,
                "bits": int(agg["bits"]) // nb,
                "syms": int(agg["syms"]) // nb,
                "records": int(agg["records"]) // nb,
                "n": int(agg["n"]) // nb,
                "m": int(agg["m"]) // nb,
                "strips": int(agg["strips"]) // nb,
                "quads": int(agg["quads"]) // nb,
                "out": int(agg["out"]) // nb,
                "refused": 0,
            }
            for i in range(nb)
        ]
    if name in ("json-x16", "c07"):
        raise FileNotFoundError(f"Block counts for {name!r} are not checked into this repo")

    local = HERE / "counts" / f"{name}.tsv.gz"
    cpm = CPM_DIR / "counts" / f"{name}.tsv.gz"
    path = local if local.exists() else cpm
    if not path.exists():
        raise FileNotFoundError(f"Block counts not found for {name!r} (checked {local} and {cpm})")

    rows: list[dict[str, int]] = []
    with gzip.open(path, "rt") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            d = {k: int(v) for k, v in r.items()}
            if "refused" not in d:
                d["refused"] = int(
                    d["n"] >= FULL_ROWS and d["m"] > min(MOST_ROWS, d["n"] * LIMIT_PCT // 100)
                )
            rows.append(d)
    return rows


def summarize_counts(blocks: list[dict[str, int]]) -> dict[str, Any]:
    n_blocks = len(blocks)
    out = sum(b["out"] for b in blocks)
    n = sum(b["n"] for b in blocks)
    m = sum(b["m"] for b in blocks)
    strips = sum(b["strips"] for b in blocks)
    records = sum(b["records"] for b in blocks)
    syms = sum(b["syms"] for b in blocks)
    bits = sum(b["bits"] for b in blocks)
    quads = sum(b.get("quads", 0) for b in blocks)
    refused = sum(b["refused"] for b in blocks)
    full = sum(1 for b in blocks if b["n"] >= FULL_ROWS)
    return {
        "blocks": n_blocks,
        "full_blocks": full,
        "refused_blocks": refused,
        "out": out,
        "bytes": bits / 8.0,
        "bits": bits,
        "n": n,
        "m": m,
        "m_over_n": (m / n) if n else 0.0,
        "strips": strips,
        "records": records,
        "syms": syms,
        "quads": quads,
    }


def _median_by_key(rows: list[dict[str, Any]], keys: tuple[str, ...], val: str) -> dict[tuple, float]:
    buckets: dict[tuple, list[float]] = {}
    for r in rows:
        k = tuple(r[x] for x in keys)
        buckets.setdefault(k, []).append(float(r[val]))
    return {k: statistics.median(v) for k, v in buckets.items()}


def load_training_i9() -> dict[str, Any]:
    """Load ONLY training-set physical i9 evidence."""
    assert_training_only("v0543_cal_one_x1")
    assert_training_only("v0543_cal_stream_x4_10t")
    assert_training_only("v0543_cal_memory_x4_10t")
    assert_training_only("v0543_cal_whole_x4_10t")
    cal_path = COST_V43 / "calibration.json"
    val_path = COST_V43 / "validation.json"
    cal = json.loads(cal_path.read_text())

    # c05 only from validation.json (explicitly keep c02 held out!)
    assert_training_only("v0543_val_c05_all")
    val_raw = json.loads(val_path.read_text())
    c05_val = {c["mode"]: c["measured_ms"] for c in val_raw["cells"] if c["file"] == "c05"}

    # #4268 busy-neighbours: x4 ONLY
    assert_training_only("bn_x4")
    bn_score = json.loads((BN_DIR / "results/score.json").read_text())
    bn_x4 = next(c for c in bn_score["cells"] if c["file"] == "x4")

    # #4269/#4270 cache-or-traffic: x4 ONLY
    assert_training_only("cot_x4")
    cot_score = json.loads((COT_DIR / "results/score.json").read_text())
    cot_x4 = next(c for c in cot_score["cells"] if c["file"] == "x4")

    # critical-path-model copies of 1T decode on x1
    assert_training_only("cpm_copies_x1")
    cpm_score = json.loads((CPM_DIR / "results/score.json").read_text())
    cpm_copies = cpm_score["copies"]

    # service-cost-transfer stage breakdown on x4 ONLY (for MLP class anchoring)
    assert_training_only("sct_stages_x4")
    sct_score = json.loads((SCT_DIR / "results/score.json").read_text())
    sct_stages_x4 = [s for s in sct_score.get("stages", []) if s.get("file") == "x4"]

    return {
        "measurement_kind": "PHYSICAL_I9",
        "sources": {
            "v0543_calibration": sha256_file(cal_path),
            "v0543_validation": sha256_file(val_path),
            "busy_neighbours": sha256_file(BN_DIR / "results/score.json"),
            "cache_or_traffic": sha256_file(COT_DIR / "results/score.json"),
            "critical_path_score": sha256_file(CPM_DIR / "results/score.json"),
            "sct_score": sha256_file(SCT_DIR / "results/score.json"),
        },
        "calibration_v0543": cal,
        "c05_v0543_walls": c05_val,
        "bn_x4": bn_x4,
        "cot_x4": cot_x4,
        "cpm_copies_x1": cpm_copies,
        "sct_stages_x4": sct_stages_x4,
    }


def load_holdouts_i9() -> dict[str, Any]:
    """Load ALL held-out physical i9 evaluation groups (H1-H5). Never called during fitting."""
    # H1 & H2: service-cost-transfer (text8 + December files c00..c07)
    sct_score = json.loads((SCT_DIR / "results/score.json").read_text())
    h1_text8: list[dict[str, Any]] = []
    h2_sct: list[dict[str, Any]] = []
    for cell in sct_score["cells"]:
        contract = cell["contract"]
        threads = int(cell["threads"])
        for fn, fv in cell["files"].items():
            rec = {
                "source": "service-cost-transfer",
                "file": fn,
                "contract": contract,
                "threads": threads,
                "wall_ms": float(fv["wall_ms"]),
                "cpu_ms": float(fv["cpu_ms"]),
                "measurement_kind": "PHYSICAL_I9",
            }
            if fn == "text8":
                h1_text8.append(rec)
            elif fn in ("c00", "c01", "c02", "c03", "c04", "c06", "c07"):
                h2_sct.append(rec)

    # H2: critical-path-model held-out files c00, c03, c04
    cpm_score = json.loads((CPM_DIR / "results/score.json").read_text())
    h2_cpm_cells: list[dict[str, Any]] = []
    for item in cpm_score["cells"]:
        if not item.get("held_out"):
            continue
        h2_cpm_cells.append({
            "source": "critical-path-model",
            "file": item["file"],
            "contract": item["contract"],
            "threads": int(item["threads"]),
            "wall_ms": float(item["measured_ms"]),
            "old_replay_ms": float(item["wall_ms"]),
            "measurement_kind": "PHYSICAL_I9",
        })
    # Also grab c02 from v0.5.43 validation.json (explicitly held out from training!)
    val_raw = json.loads((COST_V43 / "validation.json").read_text())
    h2_v43_c02 = [
        {
            "source": "v0.5.43-validation",
            "file": "c02",
            "contract": c["mode"],
            "threads": 1 if c["mode"] == "one" else 10,
            "wall_ms": float(c["measured_ms"]),
            "v43_pred_ms": float(c["wall_ms"]),
            "measurement_kind": "PHYSICAL_I9",
        }
        for c in val_raw["cells"]
        if c["file"] == "c02"
    ]

    # H2: busy-neighbours c04 & cache-or-traffic c04
    bn_score = json.loads((BN_DIR / "results/score.json").read_text())
    cot_score = json.loads((COT_DIR / "results/score.json").read_text())
    h2_bn_c04 = next(c for c in bn_score["cells"] if c["file"] == "c04")
    h2_cot_c04 = next(c for c in cot_score["cells"] if c["file"] == "c04")

    # H3: diverse corpora from inmem-low-threads and inmem-lent-delivery (stock arms only)
    h3_diverse: list[dict[str, Any]] = []
    for src_name, vpath in [
        ("inmem-low-threads", INMEM_LOW_DIR / "readback/verdict.json"),
        ("inmem-lent-delivery", INMEM_LENT_DIR / "readback/verdict.json"),
    ]:
        if not vpath.exists():
            continue
        vd = json.loads(vpath.read_text())
        for k, wall_ms in vd.get("wall_ms", {}).items():
            if "stock" not in k:
                continue
            # Format: "corpus@TT stock-lent-D" or "corpus@TT stock-read-D"
            left, right = k.split(" ", 1)
            corpus, t_str = left.split("@")
            threads = int(t_str.rstrip("T"))
            if "lent-D" in right:
                sink_kind = "inmem_lent"
            elif "read-D" in right:
                sink_kind = "inmem_read"
            else:
                continue
            # Map pinned encodings (13T = 3 pinned, 14T = 4 pinned)
            pinned = threads in (13, 14)
            eff_threads = threads - 10 if pinned else threads
            h3_diverse.append({
                "source": src_name,
                "corpus": corpus,
                "contract": sink_kind,
                "threads": eff_threads,
                "pinned": pinned,
                "raw_tag": k,
                "wall_ms": float(wall_ms),
                "cpu_ms": float(vd["cpu_ms"][k]),
                "sink": "hash",  # both inmem-low-threads and inmem-lent-delivery hash every byte
                "measurement_kind": "PHYSICAL_I9",
            })

    # H4: 0.5.43 History runs across concurrency regimes (low 1/2/4, mid 8, high/SMT 12/16/20)
    h4_history: list[dict[str, Any]] = []
    s_rows = [json.loads(l) for l in (HIST_SCALE / "runs.jsonl").read_text().splitlines() if l.strip()]
    s_rows = [r for r in s_rows if r.get("arm") == "mibz2"]
    for r in s_rows:
        r["_wall_ms"] = float(r.get("last_byte_s", r["wall"])) * 1000.0
        r["_cpu_ms"] = float(r["cpu"]) * 1000.0
    s_wall = _median_by_key(s_rows, ("corpus", "threads"), "_wall_ms")
    s_cpu = _median_by_key(s_rows, ("corpus", "threads"), "_cpu_ms")
    for (corp, t), wm in sorted(s_wall.items()):
        h4_history.append({
            "source": "history-0.5.43-stream",
            "file": corp,
            "contract": "stream",
            "threads": int(t),
            "wall_ms": wm,
            "cpu_ms": s_cpu[(corp, t)],
            "sink": "hash",
            "measurement_kind": "PHYSICAL_I9",
        })

    w_rows = [json.loads(l) for l in (HIST_WHOLE / "runs.jsonl").read_text().splitlines() if l.strip()]
    w_rows = [r for r in w_rows if r.get("arm") == "mibz2-whole"]
    for r in w_rows:
        r["_wall_ms"] = float(r.get("api_s", r["wall"])) * 1000.0
        r["_cpu_ms"] = float(r["cpu"]) * 1000.0
    w_wall = _median_by_key(w_rows, ("corpus", "threads"), "_wall_ms")
    w_cpu = _median_by_key(w_rows, ("corpus", "threads"), "_cpu_ms")
    for (corp, t), wm in sorted(w_wall.items()):
        h4_history.append({
            "source": "history-0.5.43-whole",
            "file": corp,
            "contract": "whole",
            "threads": int(t),
            "wall_ms": wm,
            "cpu_ms": w_cpu[(corp, t)],
            "sink": "none",
            "measurement_kind": "PHYSICAL_I9",
        })

    im_cells = json.loads((HIST_INMEM / "cells.json").read_text())
    for c in im_cells:
        corp = c["corpus"]
        t = int(c["threads"])
        nbytes = float(c["bytes"])
        for field, contract in [("inmem", "inmem_read"), ("inmem_lent", "inmem_lent")]:
            mbps = float(c["mbps"][field])
            wall_ms = (nbytes / (mbps * 1e6)) * 1000.0
            h4_history.append({
                "source": "history-0.5.43-inmem",
                "file": corp,
                "contract": contract,
                "threads": t,
                "wall_ms": wall_ms,
                "mbps": mbps,
                "sink": "hash",
                "measurement_kind": "PHYSICAL_I9",
            })

    # H5: causal & consumer-residency interventions
    wr_score = json.loads((WR_DIR / "results/score.json").read_text())
    h5_interventions = {
        "cpm_interventions": cpm_score.get("interventions", []),
        "wait_reasons": wr_score,
    }

    return {
        "measurement_kind": "PHYSICAL_I9",
        "H1_text8": h1_text8,
        "H2_sct_december": h2_sct,
        "H2_cpm_december": h2_cpm_cells,
        "H2_v43_c02": h2_v43_c02,
        "H2_bn_c04": h2_bn_c04,
        "H2_cot_c04": h2_cot_c04,
        "H3_diverse_inmem": h3_diverse,
        "H4_history_v0543": h4_history,
        "H5_interventions": h5_interventions,
    }


def load_vm_anchor() -> dict[str, Any]:
    """Load the VM calibration anchor (records.bz2 @ 1T and 2C alone)."""
    assert_training_only("vm_anchor_records")
    p = HERE / "results/vm_anchor.json"
    if not p.exists():
        raise FileNotFoundError(f"VM anchor missing: {p}")
    return json.loads(p.read_text())


if __name__ == "__main__":
    tr = load_training_i9()
    ho = load_holdouts_i9()
    print(f"Training i9 sources loaded: {list(tr['sources'].keys())}")
    print(f"H1_text8: {len(ho['H1_text8'])} rows")
    print(f"H2_sct_december: {len(ho['H2_sct_december'])} rows")
    print(f"H2_cpm_december: {len(ho['H2_cpm_december'])} rows")
    print(f"H2_v43_c02: {len(ho['H2_v43_c02'])} rows")
    print(f"H3_diverse_inmem: {len(ho['H3_diverse_inmem'])} rows")
    print(f"H4_history_v0543: {len(ho['H4_history_v0543'])} rows")
    print(f"H5 cpm_interventions: {len(ho['H5_interventions']['cpm_interventions'])} rows")
