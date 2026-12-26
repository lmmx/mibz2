#!/usr/bin/env python3
"""Analyze wt-census JSONL output:
1. Per-block heterogeneity (Open vs small, route counts, sizes, tail/stragglers)
2. Exact OutQ16 chunk-occupancy histogram and two-tier (first-chunk, overflow-chunk) footprint savings
3. 10-worker pool handoff stats (p2f_diff, pending residency, direct_front hits, waits, wakeups)
4. Analytical 10-worker shared 20 MiB L3 residency model across base, A2, C1, C2, and OutQ16 variants
"""
import argparse, json, statistics, sys
from pathlib import Path

def ceil_div(a, b):
    return (a + b - 1) // b

def analyze_one(path: Path, label: str):
    lines = path.read_text().splitlines()
    summary = json.loads(lines[0])
    blocks = [json.loads(l) for l in lines[1:]]
    open_b = [b for b in blocks if b["route"] == 1]
    prog_b = [b for b in blocks if b["route"] == 2]
    fb_b   = [b for b in blocks if b["route"] == 3]
    sm_b   = [b for b in blocks if b["route"] == 0]

    print(f"\n=== {label} ({path}) ===")
    print(f"Summary: c1={summary['c1']} window={summary['window']} workers={summary['workers']} blocks={summary['blocks']}")
    print(f"  Routes: rank_prog={len(open_b)} prog={len(prog_b)} fallback={len(fb_b)} small={len(sm_b)}")
    print(f"  Sync:   waits={summary['waits']} notify_all={summary['notify_all']} notify_one={summary['notify_one']} direct_front_hits={summary['direct_front_hits']}")
    print(f"  Peak:   pending={summary['peak_pending']} pending_live={summary['peak_pending_live']/1e6:.2f} MB pending_cap={summary['peak_pending_cap']/1e6:.2f} MB free={summary['peak_free']}")

    # Handoff locality
    p2f_all = sum(1 for b in blocks if b["pw"] != b["fw"])
    p2f_open = sum(1 for b in open_b if b["pw"] != b["fw"])
    p2f_tape_live = sum(b["tape_len"] for b in blocks if b["pw"] != b["fw"])
    p2f_tape_cap  = sum(b["tape_cap"] for b in blocks if b["pw"] != b["fw"])
    df_elig = sum(1 for b in blocks if b["df"] == 1)
    print(f"  Handoff: p2f_diff={p2f_all}/{len(blocks)} ({100*p2f_all/len(blocks):.1f}%), open={p2f_open}/{len(open_b)} ({100*p2f_open/max(1,len(open_b)):.1f}%)")
    print(f"           p2f_diff tape_live={p2f_tape_live/1e6:.2f} MB, tape_cap={p2f_tape_cap/1e6:.2f} MB, direct_front_eligible={df_elig}")

    # Heterogeneity
    if open_b:
        outs = sorted(b["out"] for b in open_b)
        pus  = sorted(b["pu"] for b in open_b)
        fus  = sorted(b["fu"] for b in open_b)
        ms   = sorted(b["m"] for b in open_b)
        nss  = sorted(b["ns"] for b in open_b)
        syms = sorted(b["syms_len"] for b in open_b)
        rles = sorted(b["rle_len"] for b in open_b)
        tapes = sorted(b["tape_len"] for b in open_b)
        print(f"  Open block stats (n={len(open_b)}):")
        print(f"    out_bytes: min={outs[0]:,} med={outs[len(outs)//2]:,} max={outs[-1]:,} sum={sum(outs)/1e6:.2f} MB")
        print(f"    m (rows):  min={ms[0]:,} med={ms[len(ms)//2]:,} max={ms[-1]:,}")
        print(f"    ns (strips): min={nss[0]:,} med={nss[len(nss)//2]:,} max={nss[-1]:,}")
        print(f"    syms_len:  med={syms[len(syms)//2]/1024:.1f} KiB max={syms[-1]/1024:.1f} KiB")
        print(f"    rle_len:   med={rles[len(rles)//2]/1024:.1f} KiB max={rles[-1]/1024:.1f} KiB")
        print(f"    tape_len:  med={tapes[len(tapes)//2]/1024:.1f} KiB max={tapes[-1]/1024:.1f} KiB")
        print(f"    plan_us:   med={pus[len(pus)//2]} p90={pus[int(len(pus)*0.9)]} max={pus[-1]} (CV={statistics.pstdev(pus)/max(1,statistics.mean(pus)):.2f})")
        print(f"    finish_us: med={fus[len(fus)//2]} p90={fus[int(len(fus)*0.9)]} max={fus[-1]} (CV={statistics.pstdev(fus)/max(1,statistics.mean(fus)):.2f})")
        # Small block share
        sm_out = sum(b["out"] for b in sm_b)
        sm_tape_cap = sum(b["tape_cap"] for b in sm_b)
        print(f"  Small blocks (n={len(sm_b)}): total_out={sm_out:,} B ({100*sm_out/max(1,sum(b['out'] for b in blocks)):.4f}%), total_tape_cap={sm_tape_cap/1e6:.2f} MB")

        # OutQ16 chunk-occupancy histogram (per distinct active byte across all Open blocks)
        bins = {"1..=16": 0, "17..=32": 0, "33..=64": 0, "65..=128": 0, "129..=256": 0, "257..=512": 0, "513..=1008": 0}
        total_chunks_1008 = 0
        total_payload_ranks = 0
        active_bytes_sum = 0
        first_only = 0
        # Two-tier model: first chunk size C1 (bytes = 2*S1), overflow chunks 1008/1024 (2048 B)
        tier_bytes = {64: 0, 128: 0, 256: 0, 512: 0}
        for b in open_b:
            thin = b["thin"]
            active_bytes_sum += len(thin)
            for cnt in thin:
                total_payload_ranks += cnt
                ch = ceil_div(cnt, 1008)
                total_chunks_1008 += ch
                if ch == 1:
                    first_only += 1
                rem = ((cnt - 1) % 1008) + 1
                if rem <= 16: bins["1..=16"] += 1
                elif rem <= 32: bins["17..=32"] += 1
                elif rem <= 64: bins["33..=64"] += 1
                elif rem <= 128: bins["65..=128"] += 1
                elif rem <= 256: bins["129..=256"] += 1
                elif rem <= 512: bins["257..=512"] += 1
                else: bins["513..=1008"] += 1
                for s1 in tier_bytes:
                    c1 = s1 - 16
                    if cnt <= c1:
                        tier_bytes[s1] += 2 * s1
                    else:
                        tier_bytes[s1] += 2 * s1 + ceil_div(cnt - c1, 1008) * 2048
        # Also uniform chunk sizes (C = S - 16)
        unif_bytes = {}
        for s in (128, 256, 512, 1024):
            c = s - 16
            unif_bytes[s] = sum(ceil_div(cnt, c) * 2 * s for b in open_b for cnt in b["thin"])
        # Exact flat (no chunks, 16 guard ranks per active byte)
        flat_bytes = (total_payload_ranks + 16 * active_bytes_sum) * 2
        alloc_1008 = total_chunks_1008 * 2048
        payload_b = total_payload_ranks * 2
        nb = len(open_b)
        print(f"\n  OutQ16 chunk occupancy ({nb} Open blocks, avg {active_bytes_sum/nb:.1f} active bytes/blk):")
        print(f"    Shipped (1008/1024): {total_chunks_1008:,} chunks ({total_chunks_1008/nb:.1f}/blk), "
              f"{alloc_1008/1e6:.2f} MB alloc ({alloc_1008/nb/1024:.1f} KiB/blk) vs {payload_b/1e6:.2f} MB payload ({payload_b/nb/1024:.1f} KiB/blk) -> {alloc_1008/payload_b:.3f}x")
        print(f"    Single-chunk active bytes: {first_only:,}/{active_bytes_sum:,} ({100*first_only/active_bytes_sum:.1f}%)")
        print(f"    Last-chunk occupancy hist: {bins}")
        print(f"    Uniform stride bytes (per Open blk / total MB):")
        for s, tot in unif_bytes.items():
            ovf = sum(max(0, ceil_div(cnt, s-16) - 1) for b in open_b for cnt in b["thin"])
            print(f"      {s-16:4d}/{s:4d} ({2*s:4d} B): {tot/nb/1024:6.1f} KiB/blk ({tot/1e6:6.2f} MB, {(tot-alloc_1008)/nb/1024:+6.1f} KiB/blk), refills={ovf:,}")
        print(f"    Two-tier (1st chunk S1, rest 1008/1024):")
        for s1, tot in tier_bytes.items():
            c1 = s1 - 16
            extra_refills = sum(1 for b in open_b for cnt in b["thin"] if c1 < cnt <= 1008)
            print(f"      1st {c1:3d}/{s1:3d} ({2*s1:4d} B) + 1008/1024: {tot/nb/1024:6.1f} KiB/blk ({tot/1e6:6.2f} MB, {(tot-alloc_1008)/nb/1024:+6.1f} KiB/blk), extra_refills={extra_refills:,}")
        print(f"    FlatQ16 exact (+16 guard/byte): {flat_bytes/nb/1024:6.1f} KiB/blk ({flat_bytes/1e6:6.2f} MB, {(flat_bytes-alloc_1008)/nb/1024:+6.1f} KiB/blk), refills=0")

        # Per-worker active working set estimate during Plan + Finish
        # Using real block averages from this census:
        mean_syms = statistics.mean(b["syms_len"] for b in open_b)
        mean_outq = alloc_1008 / nb
        mean_edges = statistics.mean(max(4 * b["m"], 4 * (5 * b["ns"] + 4 * (3 * b["ns"] + 3))) for b in open_b)
        mean_tape = statistics.mean(b["tape_len"] for b in open_b)
        mean_dst = statistics.mean(b["out"] for b in open_b)
        mean_flat = 138.2 * 1024  # from LEDGER.md exact FlatSlice write
        mean_meta = (26.0 + 37.9 + 27.7 + 26.7 + 1.7 + 35.1) * 1024
        ws_plan = mean_syms + mean_outq + mean_flat + mean_edges + mean_tape + mean_meta
        print(f"\n  Mean per-worker active footprint (Open block, KiB):")
        print(f"    syms={mean_syms/1024:.1f}  OutQ16={mean_outq/1024:.1f}  FlatSlice~={mean_flat/1024:.1f}  edges={mean_edges/1024:.1f}  tape={mean_tape/1024:.1f}  other={mean_meta/1024:.1f}")
        print(f"    Plan active = {ws_plan/1024:.1f} KiB ({ws_plan/1048576:.2f} MiB)")
        print(f"    + plain dst = {mean_dst/1024:.1f} KiB -> TOTAL = {(ws_plan+mean_dst)/1048576:.2f} MiB/worker (vs 2.00 MiB/w @ 10W, 2.50 MiB/w @ 8W!)")
        print(f"    + C2 32 KiB =   32.0 KiB -> TOTAL = {(ws_plan+32768)/1048576:.2f} MiB/worker (HEADROOM: {(2097152-(ws_plan+32768))/1024:+.1f} KiB/w!)")

def main():
    for p in sys.argv[1:]:
        analyze_one(Path(p), Path(p).stem)

if __name__ == "__main__":
    main()
