#!/usr/bin/env python3
"""Cold verification and synthesis replay for 485aec45 (bench-segmented-scratch),
#1864 (explore-compact-lf-walk), and 93df8c47 / 60b963b4 (text-walk PMU).

Reproduces:
1. SHA-256 digests of origin/evidence bundles 485aec45, 93df8c47, and 60b963b4.
2. All 36 paired wall/RSS 95% t-intervals, 37 gates, 36 parity rows, 576 timed rows,
   and 288 order-balance pairs in 485aec45, plus paired cycle, instruction, IPC,
   and cycle-per-saved-4KiB-page decomposition.
3. Per-BWT-row 1T retired-instruction deltas across scale-8 Segmented corpora.
4. Deterministic exact replay of src/bwt.rs::room_segments (L=32, ns=512, TILE=256,
   n=900_000, production random_rows) comparing base (cap=3579), head (0e422376,
   SEG_CHUNK=512 coupled), SEG_CHUNK=2048 coupled, and decoupled (SEG_CHUNK=512,
   w=TILE=256 with <=1 chunk split per flush).
5. Verification that src/rle.rs::find_runs_avx2 still uses four overlapping 32 B loads
   after PR #1703 deleted four-load unrle.

Usage:
  python3 docs/notebook/2026-12-02-synthesis-segmented-scratch-cliff/verify.py
  python3 docs/notebook/2026-12-02-synthesis-segmented-scratch-cliff/verify.py --check
"""

from __future__ import annotations

import hashlib
import io
import json
import math
import pathlib
import statistics
import subprocess
import sys
import tarfile
from collections import defaultdict

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
SUMMARY_PATH = HERE / "summary.json"

# Two-sided 95% Student-t critical value for df = 15 (n = 16 paired rounds).
T_CRIT_15 = 2.131449545559323

EVIDENCE_BUNDLES = {
    "485aec45": (
        "485aec45ba6d388533975f85dcb82989d57ce646",
        "segmented-scratch/run-20261130T180042Z.tar.gz",
    ),
    "93df8c47": (
        "93df8c47",
        "text-walk-l3/run-20261130T065145Z.tar.gz",
    ),
    "60b963b4": (
        "60b963b4",
        "text-walk-snoop/run-20261130T102024Z.tar.gz",
    ),
}

# Exact scale-8 BWT row counts measured by scanning pinned v0.5.22 ab gen 8 corpora
# (matching 485aec45 references.json output lengths and SHA-256 digests).
SCALE8_BWT_ROWS = {
    "pattern": {
        "blocks": 44,
        "tot_bwt": 39_200_000,
        "r_over_n": 0.00001,
        "tt_dbl8": 0,
        "base_8w_hwm_mib": 2.48,
        "base_8w_tch_mib": 1.44,
        "base_8w_pages": 646,
    },
    "text": {
        "blocks": 30,
        "tot_bwt": 26_541_110,
        "r_over_n": 0.22026,
        "tt_dbl8": 3,
        "base_8w_hwm_mib": 2.68,
        "base_8w_tch_mib": 1.72,
        "base_8w_pages": 691,
    },
    "records": {
        "blocks": 22,
        "tot_bwt": 19_200_003,
        "r_over_n": 0.99684,
        "tt_dbl8": 0,
        "base_8w_hwm_mib": 2.44,
        "base_8w_tch_mib": 1.47,
        "base_8w_pages": 648,
    },
    "random": {
        "blocks": 18,
        "tot_bwt": 16_000_004,
        "r_over_n": 0.99220,
        "tt_dbl8": 0,
        "base_8w_hwm_mib": 2.33,
        "base_8w_tch_mib": 1.34,
        "base_8w_pages": 623,
    },
}


def git_show(spec: str) -> bytes:
    return subprocess.check_output(["git", "-C", str(ROOT), "show", spec])


def verify_bundle(rev: str, path: str) -> tuple[str, bytes]:
    raw = git_show(f"{rev}:{path}")
    sha = hashlib.sha256(raw).hexdigest()
    want = git_show(f"{rev}:{path}.sha256").decode().split()[0]
    if sha != want:
        raise RuntimeError(f"SHA-256 mismatch for {rev}:{path}: {sha} != {want}")
    return sha, raw


def paired_gm_ci(pairs: list[tuple[float, float]]) -> list[float]:
    lrs = [math.log(h / b) for b, h in pairs]
    mean = sum(lrs) / len(lrs)
    se = statistics.stdev(lrs) / math.sqrt(len(lrs))
    return [
        math.exp(mean),
        math.exp(mean - T_CRIT_15 * se),
        math.exp(mean + T_CRIT_15 * se),
    ]


def audit_485aec45(raw: bytes) -> dict:
    tf = tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz")
    prefix = "run-20261130T180042Z"
    refs = json.loads(tf.extractfile(f"{prefix}/references.json").read().decode())
    summ = json.loads(tf.extractfile(f"{prefix}/summary.json").read().decode())
    outcome = tf.extractfile(f"{prefix}/outcome.txt").read().decode().strip()
    commit = tf.extractfile(f"{prefix}/commit.txt").read().decode().strip()
    parity = [
        json.loads(line)
        for line in tf.extractfile(f"{prefix}/parity.jsonl").read().decode().splitlines()
        if line.strip()
    ]
    runs = [
        json.loads(line)
        for line in tf.extractfile(f"{prefix}/runs.jsonl").read().decode().splitlines()
        if line.strip()
    ]

    parity_ok = sum(
        1
        for c, _t, _arm, r in parity
        if r["sha256"] == refs[c]["sha256"] and r["out"] == refs[c]["out"]
    )
    parity_hash = {c: r["hash"] for c, _t, _arm, r in parity}
    timed_ok = sum(
        1
        for r in runs
        if r["hash"] == parity_hash[r["corpus"]]
        and r["out"] == refs[r["corpus"]]["out"]
        and r["termination"] == "success"
    )

    by_cell = defaultdict(lambda: defaultdict(dict))
    for r in runs:
        tag = "base" if "/base/" in r["arm"] else "head"
        by_cell[(r["corpus"], r["threads"])][r["round"]][tag] = r

    max_ci_diff = 0.0
    order_ok = 0
    cells_out = {}
    for (corp, th), rmap in sorted(by_cell.items()):
        assert len(rmap) == 16
        for rnd, d in rmap.items():
            bp, hp = d["base"]["position"], d["head"]["position"]
            if (rnd % 2 == 0 and bp < hp) or (rnd % 2 == 1 and hp < bp):
                order_ok += 1

        wall_ci = paired_gm_ci(
            [(rmap[i]["base"]["wall"], rmap[i]["head"]["wall"]) for i in range(16)]
        )
        rss_ci = paired_gm_ci(
            [(rmap[i]["base"]["rss_kb"], rmap[i]["head"]["rss_kb"]) for i in range(16)]
        )
        cyc_ci = paired_gm_ci(
            [(rmap[i]["base"]["cycles"], rmap[i]["head"]["cycles"]) for i in range(16)]
        )
        ins_ci = paired_gm_ci(
            [(rmap[i]["base"]["instructions"], rmap[i]["head"]["instructions"]) for i in range(16)]
        )

        want_cell = summ["cells"][f"{corp}/{th}"]
        for got, want in [
            (wall_ci, want_cell["wall_ratio_ci"]),
            (rss_ci, want_cell["rss_ratio_ci"]),
        ]:
            for a, b in zip(got, want):
                max_ci_diff = max(max_ci_diff, abs(a - b))

        base_cycs = statistics.median(rmap[i]["base"]["cycles"] for i in range(16))
        head_cycs = statistics.median(rmap[i]["head"]["cycles"] for i in range(16))
        base_inss = statistics.median(rmap[i]["base"]["instructions"] for i in range(16))
        head_inss = statistics.median(rmap[i]["head"]["instructions"] for i in range(16))
        drss_kib = statistics.median(
            rmap[i]["head"]["rss_kb"] - rmap[i]["base"]["rss_kb"] for i in range(16)
        )
        dcyc = statistics.median(
            rmap[i]["head"]["cycles"] - rmap[i]["base"]["cycles"] for i in range(16)
        )
        dins = statistics.median(
            rmap[i]["head"]["instructions"] - rmap[i]["base"]["instructions"] for i in range(16)
        )
        saved_pages = -drss_kib / 4.0
        cyc_per_saved_page = (-dcyc / saved_pages) if saved_pages > 50 else None

        entry = {
            "wall_gm_ci": [round(x, 6) for x in wall_ci],
            "rss_gm_ci": [round(x, 6) for x in rss_ci],
            "cycles_gm_ci": [round(x, 6) for x in cyc_ci],
            "instructions_gm_ci": [round(x, 6) for x in ins_ci],
            "ipc_base": round(base_inss / base_cycs, 4),
            "ipc_head": round(head_inss / head_cycs, 4),
            "drss_mib_med": round(drss_kib / 1024.0, 3),
            "dcyc_m_med": round(dcyc / 1e6, 2),
            "dins_m_med": round(dins / 1e6, 2),
            "cyc_per_saved_4k_page": round(cyc_per_saved_page, 1)
            if cyc_per_saved_page is not None
            else None,
        }
        if th == 1 and corp in SCALE8_BWT_ROWS:
            bwt_rows = SCALE8_BWT_ROWS[corp]["tot_bwt"]
            entry["extra_insns_per_bwt_row"] = round(dins / bwt_rows, 4)
        cells_out[f"{corp}/{th}"] = entry

    gates_pass = sum(1 for v in summ["gates"].values() if v)
    gates_fail = [k for k, v in summ["gates"].items() if not v]

    return {
        "commit": commit,
        "outcome": outcome,
        "parity_exact": f"{parity_ok}/{len(parity)}",
        "timed_exact": f"{timed_ok}/{len(runs)}",
        "order_balanced": f"{order_ok}/{len(by_cell) * 16}",
        "max_ci_recompute_abs_diff": max_ci_diff,
        "gates_passed": f"{gates_pass}/{len(summ['gates'])}",
        "gates_failed": gates_fail,
        "cells": cells_out,
    }


def random_rows(n: int, m: int) -> list[int]:
    """Exact replica of src/bwt.rs::random_rows."""
    mask = 0xFFFFFFFFFFFFFFFF
    x = (0x2545_F491_4F6C_DD1D ^ n) & mask
    out = []
    for _ in range(m):
        x = (x ^ ((x << 13) & mask)) & mask
        x = (x ^ (x >> 7)) & mask
        x = (x ^ ((x << 17) & mask)) & mask
        out.append(x % n)
    return out


def sim_room_segments(
    mode: str,
    seg_chunk: int = 512,
    n: int = 900_000,
    ns_req: int = 511,
    lanes_n: int = 32,
    tile: int = 256,
) -> dict:
    """Exact discrete replay of src/bwt.rs::room_segments on an n-row cycle."""
    starts = sorted(set(random_rows(n, ns_req) + [0]))
    ns = len(starts)
    seg_lens = [(starts[(i + 1) % ns] - starts[i]) % n for i in range(ns)]
    cap0 = 2 * n // ns + 64
    lanes = []
    queued = 0
    for _ in range(lanes_n):
        sl = seg_lens[queued]
        queued += 1
        lanes.append({"rem": sl - 1, "off": 1, "cap": cap0 if mode == "base" else seg_chunk})

    full_passes = 0
    tile_iters = 0
    flush_calls = 0
    flush_bytes = 0
    grow_calls = 0
    split_flushes = 0
    steps_in_full = 0

    def do_flush(lane: dict, ln: int) -> None:
        nonlocal flush_calls, flush_bytes, grow_calls, split_flushes
        if ln <= 0:
            return
        flush_calls += 1
        flush_bytes += ln
        if mode == "decoupled" and lane["off"] + ln > seg_chunk:
            split_flushes += 1
            grow_calls += 1
            lane["off"] = (lane["off"] + ln) - seg_chunk
        else:
            lane["off"] += ln

    while True:
        full_passes += 1
        if mode in ("base", "head"):
            room = (cap0 if mode == "base" else seg_chunk) - 1
            for lane in lanes:
                if lane["off"] == lane["cap"]:
                    grow_calls += 1
                    if mode == "base":
                        lane["cap"] *= 2
                    else:
                        lane["off"] = 0
                room = min(room, lane["cap"] - lane["off"])
            assert room > 0
        else:
            room = tile

        done = 0
        broken = False
        while done < room:
            w = min(room - done, tile)
            tile_iters += 1
            st = [0] * lanes_n
            for j in range(w):
                marked = []
                for k, lane in enumerate(lanes):
                    if lane["rem"] == 0:
                        marked.append(k)
                    else:
                        lane["rem"] -= 1
                        steps_in_full += 1
                for k in marked:
                    lane = lanes[k]
                    do_flush(lane, j - st[k])
                    if queued == ns:
                        for i, li in enumerate(lanes):
                            if i != k:
                                waiting = i in marked and i > k
                                end_j = j + (0 if waiting else 1)
                                do_flush(li, end_j - st[i])
                        broken = True
                        break
                    sl = seg_lens[queued]
                    queued += 1
                    lane["rem"] = sl - 1
                    lane["off"] = 1
                    lane["cap"] = cap0 if mode == "base" else seg_chunk
                    st[k] = j + 1
                if broken:
                    break
            if broken:
                break
            for k, lane in enumerate(lanes):
                do_flush(lane, w - st[k])
            done += w
        if broken:
            break

    arena_bytes = (ns + n // seg_chunk) * seg_chunk if mode != "base" else None
    return {
        "mode": mode,
        "seg_chunk": seg_chunk if mode != "base" else cap0,
        "full_passes": full_passes,
        "tile_iters": tile_iters,
        "mean_w": round(steps_in_full / (lanes_n * tile_iters), 2),
        "flush_calls": flush_calls,
        "mean_flush_bytes": round(flush_bytes / flush_calls, 2),
        "grow_calls": grow_calls,
        "split_flushes": split_flushes,
        "arena_mib": round(arena_bytes / 1048576.0, 3) if arena_bytes is not None else None,
    }


def check_rle_find_runs() -> dict:
    rle_src = (ROOT / "src/rle.rs").read_text()
    lines = rle_src.splitlines()
    start = next(i for i, l in enumerate(lines) if "unsafe fn find_runs_avx2(" in l)
    snippet = "\n".join(lines[start : start + 26])
    loads = snippet.count("_mm256_loadu_si256")
    return {
        "line_1based": start + 1,
        "avx2_loads_per_iter": loads,
        "four_overlapping_loads_present": loads == 4,
    }


def main() -> int:
    digests = {}
    raw_485 = b""
    for tag, (rev, path) in EVIDENCE_BUNDLES.items():
        sha, raw = verify_bundle(rev, path)
        digests[tag] = {"rev": rev, "path": path, "sha256": sha, "bytes": len(raw)}
        if tag == "485aec45":
            raw_485 = raw

    audit = audit_485aec45(raw_485)
    sim = {
        "base_cap3579": sim_room_segments("base"),
        "head_chunk512_coupled": sim_room_segments("head", 512),
        "head_chunk2048_coupled": sim_room_segments("head", 2048),
        "decoupled_chunk512_tile256": sim_room_segments("decoupled", 512),
    }

    extra_flushes_per_block = (
        sim["head_chunk512_coupled"]["flush_calls"] - sim["base_cap3579"]["flush_calls"]
    )
    insns_per_extra_flush = {}
    for corp, meta in SCALE8_BWT_ROWS.items():
        cell = audit["cells"][f"{corp}/1"]
        block_equiv = meta["tot_bwt"] / 900_000.0
        insns_per_extra_flush[corp] = round(
            (cell["dins_m_med"] * 1e6) / (block_equiv * extra_flushes_per_block), 1
        )

    out = {
        "evidence_bundles": digests,
        "audit_485aec45": audit,
        "scale8_corpus_census": SCALE8_BWT_ROWS,
        "room_segments_replay_900k": sim,
        "extra_flushes_per_900k_block": extra_flushes_per_block,
        "insns_per_extra_flush_by_corpus_1t": insns_per_extra_flush,
        "stlb_4k_page_budget": {
            "comet_lake_l2_stlb_entries": 1536,
            "tt_900k_pages": 879,
            "flat_arena_512_pages": 284,
            "tt_plus_flat_arena_pages": 879 + 284,
            "tt_plus_base_text_8w_pages": 879 + SCALE8_BWT_ROWS["text"]["base_8w_pages"],
            "tt_plus_base_pattern_8w_pages": 879 + SCALE8_BWT_ROWS["pattern"]["base_8w_pages"],
        },
        "rle_find_runs_check": check_rle_find_runs(),
    }

    payload = json.dumps(out, indent=2, sort_keys=False) + "\n"
    if "--check" in sys.argv:
        existing = SUMMARY_PATH.read_text()
        if existing != payload:
            print("MISMATCH: summary.json differs from recomputed output", file=sys.stderr)
            return 1
        print("OK: summary.json matches cold recomputation byte-for-byte")
        return 0

    SUMMARY_PATH.write_text(payload)
    print(f"Wrote {SUMMARY_PATH.relative_to(ROOT)} ({len(payload)} bytes)")
    print(
        f"485aec45 parity={audit['parity_exact']} timed={audit['timed_exact']} max_ci_diff={audit['max_ci_recompute_abs_diff']:.2e}"
    )
    print(
        f"room_segments flushes/900k: base={sim['base_cap3579']['flush_calls']} head={sim['head_chunk512_coupled']['flush_calls']} decoupled={sim['decoupled_chunk512_tile256']['flush_calls']}"
    )
    print(f"insns/extra_flush (1T): {insns_per_extra_flush}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
