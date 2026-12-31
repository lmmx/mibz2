#!/usr/bin/env python3
"""Storage-effects algebra verifier for streaming buffer reuse and delivery designs.

Implements:
1. The 5-effect quantale (I, K, R, A, F) over states {L < D < X} (Gordon 2018;
   mibz2 docs/site/blog/2026-12-29-pricing-an-implementation-by-following-its-values-through-memory.md),
   checking sequential composition (|>), nondeterministic join (|), and residuals (p \\ t).
2. Relational copy-and-lifetime verification + byte/page-fault traffic accounting
   across all streaming buffer designs (including rare RetryFromRuns / fallback paths).
"""

from __future__ import annotations

import json
import pathlib
from dataclasses import dataclass

# ---------------------------------------------------------------------------
# 1. Five-effect quantale over L(0) < D(1) < X(2)
# ---------------------------------------------------------------------------
L, D, X = 0, 1, 2
EFFECTS: dict[str, tuple[int, int, int]] = {
    "I": (L, D, X),  # untouched
    "K": (D, D, X),  # overwritten (killed)
    "R": (L, X, X),  # read (demanded)
    "A": (D, X, X),  # read then overwritten
    "F": (X, X, X),  # overwritten then read (fault)
}
REV = {v: k for k, v in EFFECTS.items()}


def seq(f: str, g: str) -> str:
    ef, eg = EFFECTS[f], EFFECTS[g]
    return REV[(eg[ef[0]], eg[ef[1]], eg[ef[2]])]


def join(f: str, g: str) -> str:
    ef, eg = EFFECTS[f], EFFECTS[g]
    return REV[(max(ef[0], eg[0]), max(ef[1], eg[1]), max(ef[2], eg[2]))]


def leq(f: str, g: str) -> bool:
    ef, eg = EFFECTS[f], EFFECTS[g]
    return all(a <= b for a, b in zip(ef, eg))


def residual(p: str, t: str) -> str:
    # Largest x such that seq(p, x) <= t
    cands = [x for x in EFFECTS if leq(seq(p, x), t)]
    # Join all legal x (finite quantale -> exact greatest element)
    best = cands[0]
    for x in cands[1:]:
        best = join(best, x)
    assert leq(seq(p, best), t)
    return best


def verify_quantale_laws() -> None:
    names = list(EFFECTS)
    for a in names:
        for b in names:
            for c in names:
                assert seq(seq(a, b), c) == seq(a, seq(b, c)), "associativity"
                assert seq(a, join(b, c)) == join(seq(a, b), seq(a, c)), "left-dist"
                assert seq(join(a, b), c) == join(seq(a, c), seq(b, c)), "right-dist"
    # Residual sanity: K \ A == K (after overwrite, only I or K may follow; never R)
    assert residual("K", "A") == "K"
    assert seq("K", join("I", "R")) == "F"
    assert seq("K", "I") == "K"


# ---------------------------------------------------------------------------
# 2. Streaming pipeline buffer-reuse & copy-cost analysis
# ---------------------------------------------------------------------------
@dataclass(frozen=True)
class BufferDesign:
    name: str
    # Effects on each value across stages:
    # Values tracked: seg_bytes, syms, queues, open_tables, out_block, caller_buf
    effects: dict[str, list[str]]
    # Per-block traffic (bytes) on a full 900 KB Wikidata Open block (n=900_000, syms=240 KB, queues=380 KB, tape=260 KB)
    syms_rw_bytes: int
    queues_write_bytes: int
    queues_read_bytes: int
    out_write_bytes: int
    delivery_copy_rw_bytes: int
    # Steady-state resident working set per worker (KiB) + ready-queue buffers (KiB) for 10 workers
    per_worker_scratch_kib: int
    ready_queue_kib_10w: int
    # Cold fresh-process pages faulted across 10 workers on Wikidata x1 (4 KiB pages)
    first_touch_pages_10w: int
    retry_safe_mechanism: str


def check_design(d: BufferDesign) -> dict:
    verdicts = {}
    all_safe = True
    for val, eff_seq in d.effects.items():
        acc = "I"
        for e in eff_seq:
            acc = seq(acc, e)
        safe = leq(acc, "A")  # from Live, never enters Fault (X)
        verdicts[val] = {"composed": acc, "safe": safe}
        if not safe:
            all_safe = False
    total_rw = (
        d.syms_rw_bytes
        + d.queues_write_bytes
        + d.queues_read_bytes
        + d.out_write_bytes
        + d.delivery_copy_rw_bytes
    )
    total_ws_mib_10w = (10 * d.per_worker_scratch_kib + d.ready_queue_kib_10w) / 1024.0
    return {
        "name": d.name,
        "all_safe": all_safe,
        "value_effects": verdicts,
        "total_block_traffic_kb": round(total_rw / 1024.0, 1),
        "ws_10w_mib": round(total_ws_mib_10w, 2),
        "fits_20mib_l3": total_ws_mib_10w <= 18.0,
        "first_touch_pages_10w": d.first_touch_pages_10w,
        "retry_safe_mechanism": d.retry_safe_mechanism,
    }


def main() -> None:
    verify_quantale_laws()
    print("5-effect quantale laws: VERIFIED (125/125 triples, K\\A = K)")

    designs = [
        BufferDesign(
            name="0.5.41 StreamDecoder (serial scan + 6W settled-ranks + Read)",
            effects={
                "seg_bytes": ["R", "I", "I"],
                "syms": ["I", "R", "I"],        # created by scanner, read by worker
                "queues": ["I", "R", join("I", "R")],  # created by front, read by construct, RetryFromRuns may read
                "open_tables": ["I", "R", "I"],
                "out_block": ["I", "I", "R"],   # created by walk_settle, read by Read::read copy
                "caller_buf": ["I", "I", "R"],  # written by Read::read, read by Hash
            },
            syms_rw_bytes=2 * 240_000,
            queues_write_bytes=380_000 + 260_000,
            queues_read_bytes=380_000,
            out_write_bytes=900_000,
            delivery_copy_rw_bytes=2 * 900_000,
            per_worker_scratch_kib=900 + 1160 + 960,  # syms + q.queues + open
            ready_queue_kib_10w=16 * 960,             # 24-slot window (6W)
            first_touch_pages_10w=7200,
            retry_safe_mechanism="separate q.queues survives RetryFromRuns (R |> (I|R) = R <= A)",
        ),
        BufferDesign(
            name="0.5.41 par_fused (10C in-memory, W=40, separate q.queues, Read)",
            effects={
                "seg_bytes": ["R", "I", "I"],
                "syms": ["I", "R", "I"],
                "queues": ["I", "R", join("I", "R")],
                "open_tables": ["I", "R", "I"],
                "out_block": ["I", "I", "R"],
                "caller_buf": ["I", "I", "R"],
            },
            syms_rw_bytes=2 * 240_000,
            queues_write_bytes=380_000 + 260_000,
            queues_read_bytes=380_000,
            out_write_bytes=900_000,
            delivery_copy_rw_bytes=2 * 900_000,
            per_worker_scratch_kib=900 + 1160 + 960,
            ready_queue_kib_10w=32 * 960,  # READY_BYTE_CAP=32 MiB
            first_touch_pages_10w=12500,
            retry_safe_mechanism="separate q.queues survives RetryFromRuns (R <= A)",
        ),
        BufferDesign(
            name="INVALID_naive_overlay_with_RetryFromRuns_reading_queues",
            effects={
                "queues": ["R", "K", join("I", "R")],  # construct reads (R), walk_settle overwrites (K), RetryFromRuns reads queues -> F!
            },
            syms_rw_bytes=0,
            queues_write_bytes=380_000 + 260_000,
            queues_read_bytes=380_000,
            out_write_bytes=900_000,
            delivery_copy_rw_bytes=2 * 900_000,
            per_worker_scratch_kib=960,
            ready_queue_kib_10w=14 * 960,
            first_touch_pages_10w=6500,
            retry_safe_mechanism="UNSAFE: R |> K |> (I|R) = F (stale read of overwritten queues on RetryFromRuns)",
        ),
        BufferDesign(
            name="Candidate_S1: Unified StreamPool + joined::Front + queues-in-out overlay + tight W=14",
            effects={
                "seg_bytes": ["R", "I", join("I", "R")],  # immutable Arc<Segment> survives for rare RetryFromRuns fallback!
                "syms": ["I", "I", "I"],                  # joined::Front dense path skips separate syms reread
                "queues": ["R", "K", "I"],                # construct reads queues (R), try_walk_settle overwrites out (K), RetryFromRuns restarts from seg_bytes (I on queues)!
                "open_tables": ["I", "R", "I"],
                "out_block": ["I", "I", "R"],             # same recycled Vec<u8> as queues, copied to caller_buf & recycled immediately
                "caller_buf": ["I", "I", "R"],
            },
            syms_rw_bytes=0,
            queues_write_bytes=380_000 + 260_000,
            queues_read_bytes=380_000,
            out_write_bytes=900_000,
            delivery_copy_rw_bytes=2 * 900_000,
            per_worker_scratch_kib=960 + 200,  # open_tables + joined Front trees/dense (NO 1160 KB q.queues, NO 900 KB active syms!)
            ready_queue_kib_10w=6 * 1024,      # READY_BYTE_CAP=6 MiB -> fits comfortably in 20 MiB L3!
            first_touch_pages_10w=5400,
            retry_safe_mechanism="LEGAL (R|>K|>I = A <= A): on RetryFromRuns (0/431 Wikidata), re-decode from immutable Arc<Segment> via plain decode_owned",
        ),
        BufferDesign(
            name="Candidate_S2: S1 + direct-into-buf decode when frontier claimed by caller",
            effects={
                "seg_bytes": ["R", "I", join("I", "R")],
                "syms": ["I", "I", "I"],
                "queues": ["R", "K", "I"],
                "open_tables": ["I", "R", "I"],
                "out_block": ["I", "I", "I"],             # caller-decoded frontier block skips out_block entirely
                "caller_buf": ["I", "I", "R"],            # written directly by try_walk_settle, then read by Hash
            },
            syms_rw_bytes=0,
            queues_write_bytes=380_000 + 260_000,
            queues_read_bytes=380_000,
            out_write_bytes=900_000,
            delivery_copy_rw_bytes=0,  # for blocks decoded directly into caller_buf (~10-20% of blocks)
            per_worker_scratch_kib=960 + 200,
            ready_queue_kib_10w=6 * 1024,
            first_touch_pages_10w=5200,
            retry_safe_mechanism="LEGAL (R|>K|>I = A <= A): caller_buf returned only on verified CRC; fallback re-decodes cleanly",
        ),
    ]

    results = [check_design(d) for d in designs]
    out_path = pathlib.Path(__file__).resolve().parent / "results" / "storage-effects.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(results, indent=2) + "\n")
    for r in results:
        status = "ACCEPT (SAFE)" if r["all_safe"] else "REJECT (FAULT)"
        print(
            f"  [{status:14s}] {r['name']}\n"
            f"      traffic={r['total_block_traffic_kb']:6.1f} KB/blk  "
            f"10w_ws={r['ws_10w_mib']:5.2f} MiB (L3_fit={r['fits_20mib_l3']})  "
            f"minflt_10w={r['first_touch_pages_10w']}  | {r['retry_safe_mechanism']}"
        )


if __name__ == "__main__":
    main()
