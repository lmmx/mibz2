#!/usr/bin/env python3
"""CFAR/Projectors 10-core streaming residency model for the i9-10900K (20 MiB L3).

Generates dstl 1 memory access logs representing the block-level working-set and
delivery traffic of 10 workers + consumer on Wikidata Open blocks, and projects them
through `research/projectors/target/release/projectors` on the `i9` cache hierarchy
(32 KiB 8-way L1d, 256 KiB 4-way L2, 20 MiB 16-way inclusive L3).

Compares four streaming buffer architectures:
  A. par_fused_0541_read: separate syms (60 KB compressed->480 KB syms) + q.queues (1160 KB)
     + open_state (950 KB) + out (486 KB) rotated across WINDOW=40 slots + consumer copy+hash
  B. par_fused_0541_lent: same as A without consumer copy_from_slice into buf
  C. joined_tight_window: joined::Front (no separate syms materialization on dense blocks),
     separate q.queues, WINDOW=14 (ready_cap ~6 MiB) + consumer copy+hash
  D. joined_overlay_tight: joined::Front + storage-effects overlay (recycled `out` serves as
     queues -> queues+tape -> decoded output, eliminating 1.16 MiB/worker separate q.queues),
     WINDOW=14 (ready_cap ~6 MiB) + consumer copy+hash
"""

from __future__ import annotations

import pathlib
import struct
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[3]
PROJECTORS = ROOT / "research" / "projectors" / "target" / "release" / "projectors"
OUT_DIR = pathlib.Path(__file__).resolve().parent / "results" / "dstl"

# Wikidata Open-block means from research/cost-map/results/i9-prices.json:
# 233 Open blocks: n_mean = 900_000 (output ~486_543 B avg across 431 blocks, 900 KB for full Open blocks),
# m_mean = 114_024 retained rows, strips_mean = 3_240, syms_mean = 107_171.
# We model full 900 KB Open blocks (the dominant working-set blocks on Wikidata, 233/431 = 54% of blocks,
# >99% of bytes: 209.69 MB of 209.70 MB!).
# Strided line-level model (1 record per 64 B line touched, scaled uniformly by 1/4 in time so
# 10-core replay runs in <2 seconds while preserving exact working-set sizes in bytes!).

LINE = 64
NO_DEP = 0xFFFFFFFF


def write_dstl(
    path: pathlib.Path,
    regions: list[tuple[int, str, int, int]],
    stages: list[tuple[int, str]],
    records: list[tuple[int, int, int, int, int]],
    meta: dict[str, str],
) -> None:
    lines = ["dstl 1"]
    for k, v in meta.items():
        lines.append(f"meta {k} {v}")
    for rid, name, base, size in regions:
        lines.append(f"region {rid} {name} 0x{base:x} {size}")
    for sid, name in stages:
        lines.append(f"stage {sid} {name}")
    lines.append(f"records {len(records)}")
    lines.append("end")
    header = ("\n".join(lines) + "\n").encode("utf-8")
    buf = bytearray(header)
    pack = struct.Struct("<QIHBB").pack
    for addr, dep, size, kind, stage in records:
        buf.extend(pack(addr, dep, size, kind, stage))
    path.write_bytes(buf)


def build_worker_log(
    path: pathlib.Path,
    worker_id: int,
    *,
    has_syms_pass: bool,
    overlay_queues_in_out: bool,
    blocks_per_worker: int,
    ring_slots_per_worker: int,
    include_consumer_copy: bool,
    include_consumer_hash: bool,
) -> None:
    # Distinct virtual address spaces per worker, non-overlapping regions
    wbase = 0x1000_0000 + worker_id * 0x0400_0000
    syms_sz = 900 * 1024
    queues_sz = 1160 * 1024
    open_sz = 960 * 1024  # edges (456 KB) + inline16 (300 KB) + spelling (204 KB)
    out_slot_sz = 960 * 1024
    out_ring_sz = out_slot_sz * ring_slots_per_worker
    cbuf_sz = 960 * 1024  # caller's Read buf[0..900KB]

    r_syms = (0, "syms", wbase + 0x0000_0000, syms_sz)
    r_queues = (1, "queues", wbase + 0x0020_0000, queues_sz)
    r_open = (2, "open_tables", wbase + 0x0040_0000, open_sz)
    r_out = (3, "out_ring", wbase + 0x0060_0000, out_ring_sz)
    r_cbuf = (4, "caller_buf", 0x0800_0000, cbuf_sz)  # shared caller buf address

    regions = [r_syms, r_queues, r_open, r_out, r_cbuf]
    stages = [
        (0, "front"),
        (1, "construct"),
        (2, "walk_settle"),
        (3, "deliver_copy"),
        (4, "deliver_hash"),
    ]

    recs: list[tuple[int, int, int, int, int]] = []
    # Sample every 4th cache line (stride 256B) for fast multi-core simulation while
    # touching every 4 KiB page and matching exact capacity footprint proportions?
    # Better: touch EVERY 64B cache line for 1 block per slot (exact set-associative footprint!).
    # 1 block of 900 KB = 14,062 lines; 3 blocks/worker × 10 workers = ~1.5M records total (~3s in Rust!).
    used_queues = 380 * 1024  # typical used queues bytes on Wikidata Open block
    used_tape = 260 * 1024    # typical elimination tape bytes
    used_syms = 240 * 1024    # ~107k symbols × ~2 B
    used_out = 900 * 1024     # full Open block output

    for b in range(blocks_per_worker):
        slot = b % ring_slots_per_worker
        out_base = r_out[2] + slot * out_slot_sz
        q_base = out_base if overlay_queues_in_out else r_queues[2]

        # Stage 0: front (Huffman -> syms -> queues, or joined::Front -> queues directly)
        if has_syms_pass:
            for off in range(0, used_syms, LINE):
                recs.append((r_syms[2] + off, NO_DEP, 64, 1, 0))  # write syms
            for off in range(0, used_syms, LINE):
                recs.append((r_syms[2] + off, NO_DEP, 64, 0, 0))  # read syms
        # Write rank queues (and touch tape tail once on first use if un-overlaid)
        for off in range(0, used_queues, LINE):
            recs.append((q_base + off, NO_DEP, 64, 1, 0))

        # Stage 1: construct (read queues, write+read tape, write open_tables)
        for off in range(0, used_queues, LINE):
            recs.append((q_base + off, NO_DEP, 64, 0, 1))
        for off in range(used_queues, used_queues + used_tape, LINE):
            recs.append((q_base + off, NO_DEP, 64, 1, 1))
        for off in range(0, open_sz, LINE):
            recs.append((r_open[2] + off, NO_DEP, 64, 1, 1))

        # Stage 2: walk_settle (read open_tables, write out)
        # Interleave open_table reads and output writes
        n_out_lines = used_out // LINE
        n_open_lines = open_sz // LINE
        for i in range(n_out_lines):
            # pseudo-random lookup in open_tables (edges/spelling)
            o_idx = ((i * 2654435761) >> 16) % n_open_lines
            recs.append((r_open[2] + o_idx * LINE, NO_DEP, 64, 0, 2))
            recs.append((out_base + i * LINE, NO_DEP, 64, 1, 2))

        # Stage 3 & 4: ordered delivery (delayed by ring_slots_per_worker - 1 blocks!)
        if b >= ring_slots_per_worker - 1:
            del_slot = (b - (ring_slots_per_worker - 1)) % ring_slots_per_worker
            del_base = r_out[2] + del_slot * out_slot_sz
            if include_consumer_copy:
                for off in range(0, used_out, LINE):
                    recs.append((del_base + off, NO_DEP, 64, 0, 3))
                    recs.append((r_cbuf[2] + off, NO_DEP, 64, 1, 3))
                if include_consumer_hash:
                    for off in range(0, used_out, LINE):
                        recs.append((r_cbuf[2] + off, NO_DEP, 64, 0, 4))
            elif include_consumer_hash:
                for off in range(0, used_out, LINE):
                    recs.append((del_base + off, NO_DEP, 64, 0, 4))

    write_dstl(
        path,
        regions,
        stages,
        recs,
        {
            "model": "streaming-8gbs-residency",
            "worker": str(worker_id),
            "overlay": str(overlay_queues_in_out),
            "ring_slots_per_worker": str(ring_slots_per_worker),
        },
    )


def run_scenario(name: str, **kwargs) -> str:
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    logs = []
    for w in range(10):
        p = OUT_DIR / f"{name}_w{w}.dstl"
        build_worker_log(p, w, **kwargs)
        logs.append(str(p))
    cmd = [str(PROJECTORS), "cache", "--machine", "i9", "--stagger", *logs]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    return res.stdout


def main() -> int:
    scenarios = [
        ("A_par_fused_0541_read_W40", dict(
            has_syms_pass=True, overlay_queues_in_out=False,
            blocks_per_worker=6, ring_slots_per_worker=4,
            include_consumer_copy=True, include_consumer_hash=True,
        )),
        ("B_par_fused_0541_lent_W40", dict(
            has_syms_pass=True, overlay_queues_in_out=False,
            blocks_per_worker=6, ring_slots_per_worker=4,
            include_consumer_copy=False, include_consumer_hash=True,
        )),
        ("C_joined_tight_W15_read", dict(
            has_syms_pass=False, overlay_queues_in_out=False,
            blocks_per_worker=6, ring_slots_per_worker=2,
            include_consumer_copy=True, include_consumer_hash=True,
        )),
        ("D_joined_overlay_W15_read", dict(
            has_syms_pass=False, overlay_queues_in_out=True,
            blocks_per_worker=6, ring_slots_per_worker=2,
            include_consumer_copy=True, include_consumer_hash=True,
        )),
        ("E_joined_overlay_W10_read", dict(
            has_syms_pass=False, overlay_queues_in_out=True,
            blocks_per_worker=6, ring_slots_per_worker=1,
            include_consumer_copy=True, include_consumer_hash=True,
        )),
    ]
    out_lines = []
    for name, kw in scenarios:
        print(f"=== Scenario {name} ===")
        txt = run_scenario(name, **kw)
        print(txt)
        out_lines.append(f"=== Scenario {name} ===\n{txt}")
    (OUT_DIR.parent / "cfar-residency-i9.txt").write_text("\n".join(out_lines))
    return 0


if __name__ == "__main__":
    sys.exit(main())
