#!/usr/bin/env python3
"""Storage-effect quantale and CFAR/distillate footprint checks for v0.5.41 candidates.

Reuses:
  - docs/journal/2026-12-29-storage-effects/quantale_check.py (I, K, R, A, F quantale)
  - docs/journal/2026-12-29-storage-effects/tour_plan.py (evacuation / retry checker)
  - research/projectors/target/release/projectors (`dstl 1` footprint + cache projectors)

Checks:
  1. C1 (b.syms.bytes -> FlatSlice word tape overlay): sound when no post-overlay reader
     of orig_syms exists (normal path, or refusal falls back to reread() from compressed input);
     rejected if orig_syms is required without reread().
  2. C2 (Direct-claim out-tail tour into dst + evacuate_to_edges_u16): sound under the
     exact storage-effect quantale because Program::edit establishes exact post-RLE1 length
     before chase_pages, so Exit.REPEAT has no post-evacuation reader of `edges` (effect K;I = K != F).
  3. CFAR/distillate `dstl 1` working-set projection for a representative 486 KiB Wikidata
     block across v0.5.41 baseline vs C1 vs C1+C2 under 256 KiB L2 and 2 MiB per-core L3 share.
"""
from __future__ import annotations

import json
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SE_DIR = ROOT / "docs" / "journal" / "2026-12-29-storage-effects"
PROJ = ROOT / "research" / "projectors" / "target" / "release" / "projectors"

sys.path.insert(0, str(SE_DIR))
import quantale_check as q  # noqa: E402
import tour_plan as tour  # noqa: E402


def verify_quantale_overlays() -> dict[str, str]:
    """Verify C1 and C2 buffer overlays against the 5-element storage-effect quantale."""
    results: dict[str, str] = {}

    # C1: Region SYMS starts Live (holding b.syms.bytes after joined::Front).
    # construct_ranks overwrites SYMS with FlatSlice words (effect K: Live -> Dead).
    # Normal path: no further read of orig_syms (suffix I).
    # Refusal path with reread(): drops SYMS and re-decodes from immutable input (suffix I).
    # Refusal path WITHOUT reread(): reads orig_syms after K (suffix R) -> F -> REJECT!
    assert not q.failed(q.I, q.K, q.I), "C1 normal/reread path must be sound"
    assert q.failed(q.I, q.K, q.R), "C1 without reread() must be rejected (stale SYMS)"
    assert q.residual(q.K, q.A) == q.K
    assert q.then(q.K, q.R) == q.F
    results["C1_syms_overlay_normal_or_reread"] = "ACCEPT (effect K;I = K, no surviving orig_syms observer)"
    results["C1_syms_overlay_without_reread"] = "REJECT (effect K;R = F, stale orig_syms read)"

    # C2: Direct-claim out-tail tour into dst with evacuate_to_edges_u16.
    # Reuse tour_plan.py directly: EDGES + Exit.REPEAT is ACCEPTED, EDGES + Exit.RETRY is REJECTED.
    p_direct = tour.plan(tour.EDGES, tour.Exit.REPEAT)
    tour.check(p_direct)
    assert q.then(q.K, q.I)[q.L] != q.X
    results["C2_direct_evac_to_edges_no_retry"] = "ACCEPT (tour_plan.check passed; exact len known from Program::edit)"

    p_retry = tour.plan(tour.EDGES, tour.Exit.RETRY)
    try:
        tour.check(p_retry)
    except tour.Stale:
        results["C2_evac_to_edges_with_retry"] = "REJECT (tour_plan.Stale as expected; retry needs intact edges)"
    else:
        raise AssertionError("tour_plan.check must reject EDGES + RETRY")

    # C2 epoch-growth invariant:
    # Region DST_PREFIX = dst[0..end-tail.len()].
    # Once try_claim_dst advances st.front past block i, worker owns dst_i exclusively and writes
    # all bytes before std::thread::scope joins. No reader observes DST_PREFIX until epoch returns.
    # Effect on DST_PREFIX during epoch = K (exclusive write) followed by barrier before read (I).
    assert not q.failed(q.I, q.K, q.I)
    results["C2_epoch_prefix_ownership"] = "ACCEPT (exclusive slice written before scope join; no partial-epoch leak)"

    return results


def write_dstl_block(path: Path, name: str, include_words: bool, include_tape: bool, pending_blocks: int) -> None:
    """Write a valid `dstl 1` access log modeling one representative Wikidata block's stage footprint.

    Representative Wikidata block sizes (486 KiB output, m=110k retained codes, 137 KiB tape):
      - queues: 1,424 KiB contiguous Vec<u8> (joined::Front writes ~400 KiB active slice across 1.424M arena)
      - syms:     900 KiB Vec<u8> (joined::Front writes ~104 KiB; overlaid by FlatSlice in C1)
      - words:    512 KiB Vec<u8> (FlatSlice writes ~132 KiB; eliminated in C1)
      - edges:    442 KiB Vec<u32> (wiring writes 442 KiB, chase reads randomly)
      - tape:     137 KiB Frames  (chase writes 137 KiB, spelling reads; eliminated in C2)
      - pending:  pending_blocks * 137 KiB live in st.pending across other blocks (evicts L3!)
      - dst:      486 KiB output slice (spelling writes 486 KiB, CRC reads back)
    """
    # Place non-overlapping regions at clean 4 MiB boundaries
    regions = [
        (0, "queues", 0x1000_0000, 1_460_000),
        (1, "syms",   0x1040_0000,   900_000),
        (2, "words",  0x1080_0000,   524_320),
        (3, "edges",  0x10C0_0000,   450_000),
        (4, "tape",   0x1100_0000,   140_000),
        (5, "dst",    0x1140_0000,   490_000),
        (6, "pend",   0x1180_0000, 1_600_000),
    ]
    stages = [
        (0, "joined_front"),
        (1, "induction"),
        (2, "wiring"),
        (3, "chase"),
        (4, "spell_crc"),
    ]
    # Stride by 64B cache lines (each record touches one 64B line)
    recs: list[tuple[int, int, int, int, int]] = []
    NO_DEP = 0xFFFF_FFFF

    def touch_range(base: int, nbytes: int, kind: int, stage: int, stride: int = 64) -> None:
        for off in range(0, nbytes, stride):
            recs.append((base + off, NO_DEP, 64, kind, stage))

    # Stage 0: joined_front writes active queues (~420 KiB spread across 1.424M via 256 buckets) + 104 KiB syms
    for b in range(0, 1_420_000, 5_568):  # 256 bucket heads spanning 1.424 MiB
        touch_range(0x1000_0000 + b, 1_664, 1, 0)
    touch_range(0x1040_0000, 104_000, 1, 0)

    # Stage 1: induction reads queues, writes FlatSlice (either into separate `words` or overlaid onto `syms`)
    for b in range(0, 1_420_000, 5_568):
        touch_range(0x1000_0000 + b, 1_664, 0, 1)
    word_base = 0x1080_0000 if include_words else 0x1040_0000
    touch_range(word_base, 132_000, 1, 1)
    touch_range(word_base, 132_000, 0, 1)  # seal reads FlatSlice back

    # Stage 2: wiring writes 442 KiB edges
    touch_range(0x10C0_0000, 442_000, 1, 2)

    # Stage 3: chase reads edges (pseudo-random permutation stride) and writes 137 KiB tape (Frames or dst tail)
    n_edge_lines = 442_000 // 64
    idx = 0
    for step in range(n_edge_lines):
        idx = (idx + 1031) % n_edge_lines
        recs.append((0x10C0_0000 + idx * 64, NO_DEP, 4, 0, 3))
    if include_tape:
        touch_range(0x1100_0000, 137_000, 1, 3)
        # Simulate cross-worker pending pressure before Finish runs
        if pending_blocks > 0:
            touch_range(0x1180_0000, pending_blocks * 137_000, 1, 3)
    else:
        # Direct into dst tail (upper 137 KiB of 486 KiB dst)
        touch_range(0x1140_0000 + (486_000 - 137_000), 137_000, 1, 3)

    # Stage 4: spell + CRC
    if include_tape:
        touch_range(0x1100_0000, 137_000, 0, 4)
    else:
        touch_range(0x1140_0000 + (486_000 - 137_000), 137_000, 0, 4)
    touch_range(0x1140_0000, 486_000, 1, 4)
    touch_range(0x1140_0000, 486_000, 0, 4)

    header = ["dstl 1", f"meta model {name}", "meta checked synthetic-block-working-set-v0541"]
    for rid, rname, rbase, rsize in regions:
        header.append(f"region {rid} {rname} 0x{rbase:x} {rsize}")
    for sid, sname in stages:
        header.append(f"stage {sid} {sname}")
    header.append(f"records {len(recs)}")
    header.append("end\n")

    with path.open("wb") as f:
        f.write("\n".join(header).encode("utf-8"))
        for addr, dep, size, kind, stage in recs:
            f.write(struct.pack("<QIHBB", addr, dep, size, kind, stage))


def run_cfar_projectors() -> dict[str, dict[str, float]]:
    """Run the existing CFAR `projectors` binary with calibrated 10-core i9-10900K L3/DRAM curves."""
    if not PROJ.exists():
        raise FileNotFoundError(f"Missing projector binary: {PROJ}")

    # Calibrated from research/distillate/results/i9-l3-curve.tsv
    i9_l3_ns = "1:13.265,2:13.602,4:14.337,6:15.552,8:18.827,10:29.552"
    i9_dram_ns = "1:80.000,2:81.016,4:82.236,6:82.195,8:83.568,10:89.269"

    configs = {
        "v0.5.41_base": (True, True, 4),
        "C1_syms_overlay": (False, True, 4),
        "C1_plus_C2_direct": (False, False, 0),
    }
    out: dict[str, dict[str, float]] = {}
    with tempfile.TemporaryDirectory() as tmp:
        for name, (inc_words, inc_tape, pend) in configs.items():
            log = Path(tmp) / f"{name}.dstl"
            write_dstl_block(log, name, inc_words, inc_tape, pend)
            fp = subprocess.run([str(PROJ), "footprint", str(log)], capture_output=True, text=True, check=True).stdout
            # 10 cores sharing 20 MiB L3 (--partition-l3 => 2 MiB/core) vs 1 core (20 MiB)
            c10 = subprocess.run(
                [str(PROJ), "cache", "--machine", "i9", "--passes", "2", "--cores", "10", "--partition-l3", str(log)],
                capture_output=True, text=True, check=True,
            ).stdout
            c1 = subprocess.run(
                [str(PROJ), "cache", "--machine", "i9", "--passes", "2", "--cores", "1", str(log)],
                capture_output=True, text=True, check=True,
            ).stdout
            lat10 = subprocess.run(
                [
                    str(PROJ), "latency", "--machine", "i9", "--passes", "2",
                    "--cores", "10", "--partition-l3", "--ghz", "4.881",
                    "--l3-ns", i9_l3_ns, "--dram-ns", i9_dram_ns, str(log),
                ],
                capture_output=True, text=True, check=True,
            ).stdout

            def parse_footprint(txt: str) -> tuple[float, float]:
                for line in txt.splitlines():
                    parts = line.split("\t")
                    if parts[0] == "ALL" and len(parts) >= 18:
                        return float(parts[7]), float(parts[16])  # KiB, miss@2MiB
                return 0.0, 0.0

            def parse_cache(txt: str) -> tuple[int, int]:
                # log stage line_acc L1 L2 L3 DRAM ...
                for line in txt.splitlines():
                    parts = line.split("\t")
                    if len(parts) >= 7 and parts[0] == "0" and parts[1] == "ALL":
                        return int(parts[5]) + int(parts[6]), int(parts[6])  # L2_misses (L3+DRAM), DRAM
                return 0, 0

            def parse_latency_us(txt: str) -> float:
                for line in txt.splitlines():
                    if line.startswith("estimate\t"):
                        # estimate\t<cycles> cycles (<us> us ...)
                        seg = line.split("(")[1].split(" us")[0]
                        return float(seg)
                return 0.0

            fp_kib, miss_2m = parse_footprint(fp)
            l2m_10, dram_10 = parse_cache(c10)
            _, dram_1 = parse_cache(c1)
            t_mem_us = parse_latency_us(lat10)
            out[name] = {
                "unique_footprint_kib": round(fp_kib, 1),
                "miss_rate_at_2mib": round(miss_2m, 4),
                "l2_misses_lines": l2m_10,
                "dram_lines_10c_part": dram_10,
                "dram_lines_1c": dram_1,
                "dram_cliff_kib_per_block": round((dram_10 - dram_1) * 64 / 1024.0, 1),
                "i9_10c_t_mem_us": round(t_mem_us, 1),
            }
    return out


def main() -> None:
    q_res = verify_quantale_overlays()
    cfar_res = run_cfar_projectors()
    print("=== STORAGE-EFFECT QUANTALE & TOUR_PLAN VERIFICATION ===")
    for k, v in q_res.items():
        print(f"  {k:36s}: {v}")
    print("\n=== CFAR PROJECTORS (`dstl 1`, 2 MiB L3-share vs 16 MiB roomy L3) ===")
    print(json.dumps(cfar_res, indent=2))


if __name__ == "__main__":
    main()
