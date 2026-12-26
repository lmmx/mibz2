#!/usr/bin/env python3
"""Analyze per-block scratch-materialization JSONL traces emitted by the isolated tracer.

Computes exact allocation vs live vs read bytes, cache-line footprints (64 B),
representation ceilings, dead/redundant bytes, and 10-worker L3-cliff overlaps
with b2v9 (#4106) and the 2 KiB shared frame pool (claude/loving-goodall-dg1hv3).
"""
from __future__ import annotations

import json
import math
import sys
from collections import defaultdict
from pathlib import Path


def pct(vals: list[float], p: float) -> float:
    if not vals:
        return 0.0
    s = sorted(vals)
    k = (len(s) - 1) * p
    f = math.floor(k)
    c = math.ceil(k)
    if f == c:
        return s[f]
    return s[f] + (s[c] - s[f]) * (k - f)


def summ(vals: list[float]) -> dict[str, float]:
    if not vals:
        return {"n": 0, "mean": 0.0, "p50": 0.0, "p90": 0.0, "max": 0.0, "sum": 0.0}
    return {
        "n": len(vals),
        "mean": sum(vals) / len(vals),
        "p50": pct(vals, 0.50),
        "p90": pct(vals, 0.90),
        "max": max(vals),
        "sum": sum(vals),
    }


def main() -> None:
    if len(sys.argv) < 2:
        print("usage: analyze_trace.py TRACE.jsonl [LABEL]", file=sys.stderr)
        sys.exit(2)
    path = Path(sys.argv[1])
    label = sys.argv[2] if len(sys.argv) > 2 else path.stem
    rows = []
    with path.open() as f:
        for line in f:
            line = line.strip()
            if line:
                rows.append(json.loads(line))
    progs = [r for r in rows if r.get("kind") == "program"]
    fallbacks = [r for r in rows if r.get("kind") == "fallback"]
    print(f"=== {label}: total={len(rows)} program={len(progs)} fallback={len(fallbacks)} ===")
    if not progs:
        return

    fields = [
        ("n", "raw rows n"),
        ("m", "retained rows m"),
        ("ns", "thick strips ns"),
        ("dict_len", "dict len (post-RLE)"),
        ("dict_pre_rle", "dict len (pre-RLE)"),
        ("num_pages", "tape pages written"),
        ("max_pages", "tape max_pages alloc"),
        ("total_codes", "tape total codes"),
        ("tape_bytes_u16", "tape u16 bytes"),
        ("tape_bytes_alloc", "tape alloc bytes"),
        ("tape_bytes_bit_u16", "tape 1b-tag+u8+u16 bytes"),
        ("tape_bytes_bit_var", "tape 1b-tag+u8+var(1/2)B"),
        ("tape_bytes_2b_tag", "tape 2b-tag(0=lit,1=u8,2=u16)"),
        ("tape_bytes_esc_u8", "tape rare-esc-u8+u16"),
        ("tape_bytes_esc_var", "tape rare-esc-u8+var(1/2)B"),
        ("tape_bytes_fixed_bits", "tape fixed ceil(log2 D) B"),
        ("tape_bytes_u8_hi_split", "tape split u8-low + comp hi"),
        ("tape_lines_u16", "tape u16 64B lines"),
        ("tape_lines_bit_u16", "tape 1b-tag+u8+u16 64B lines"),
        ("tape_lines_esc_u8", "tape rare-esc-u8+u16 64B lines"),
        ("tape_lines_esc_var", "tape rare-esc-u8+var 64B lines"),
        ("lit_pct", "codes <256 (%)"),
        ("c256_511_pct", "codes 256..511 (%)"),
        ("c512_4095_pct", "codes 512..4095 (%)"),
        ("c4096_plus_pct", "codes >=4096 (%)"),
        ("lit_pages_pct", "pure-lit 256-code pages (%)"),
        ("inline16_bytes_used", "inline16 used (16*D)"),
        ("inline16_bytes_cap", "inline16 cap (16*cap)"),
        ("inline16_payload_bytes", "short words true bytes"),
        ("inline16_dead_bytes", "inline16 dead+pad+lit+longptr B"),
        ("inline16_unreach_codes", "unreferenced dict codes"),
        ("inline16_unreach_bytes", "unreferenced inline16 B"),
        ("lens_bytes_used", "lens used (1*D)"),
        ("lens_bytes_cap", "lens cap"),
        ("spelling_len", "spelling len (post-RLE)"),
        ("spelling_cap", "spelling cap"),
        ("spelling_pre_rle", "spelling len (pre-RLE)"),
        ("spelling_rle_added", "spelling bytes added by RLE"),
        ("spelling_unreach_bytes", "spelling unreferenced bytes"),
        ("spelling_single_use_bytes", "spelling single-use LONG B"),
        ("spelling_multi_use_bytes", "spelling multi-use LONG B"),
        ("dict_ship_bytes", "dict ship (17*D + S)"),
        ("dict_inline8_bytes", "dict inline8 (9*D + S_gt8)"),
        ("dict_inline4_bytes", "dict inline4 (5*D + S_gt4)"),
        ("dict_compact_arena_bytes", "dict u32-desc + packed bytes (no lit)"),
        ("dict_compact_live_bytes", "dict u32-desc + live packed (no lit)"),
        ("dict_live_inline16_bytes", "dict live-only 16B+1B+S_live"),
        ("dict_lines_ship_touched", "dict ship 64B lines read in emit"),
        ("dict_lines_inline16_read", "inline16 64B lines read"),
        ("dict_lines_lens_read", "lens 64B lines read"),
        ("dict_lines_spelling_read", "spelling 64B lines read"),
        ("rle_hits", "RLE1 hits"),
        ("rle_edited_codes", "RLE1 edited codes"),
        ("rle_orig_now_dead", "RLE1 orig codes made dead"),
        ("outq_chunks_used", "OutQ16 chunks used"),
        ("outq_bytes_used", "OutQ16 bytes used (chunks*2K)"),
        ("outq_rank_bytes", "OutQ16 true rank bytes (2*m)"),
        ("outq_slack_bytes", "OutQ16 chunk slack bytes"),
        ("flat_stop", "FlatSlice peak stop B"),
        ("flat_live_bytes", "FlatSlice live word bytes at seal"),
        ("flat_limit", "FlatSlice limit B"),
        ("edges_ship_bytes", "edges ship max(17*ns+12, m)*4"),
        ("edges_no_strip_copy_bytes", "edges no-strip-copy max(14*ns+12,m)*4"),
        ("edges_no_hdr_bytes", "edges no-hdr max(12*ns+12,m)*4"),
        ("edges_min_m_bytes", "edges m*4"),
        ("edges_live_node_bytes", "edges live node bytes (4*nodes*4)"),
        ("strips_bytes", "r.strips bytes (12*ns)"),
        ("strips_cap_bytes", "r.strips cap bytes"),
        ("strips_u8_width_pct", "strips width<=255 (%)"),
        ("strips_u16_width_pct", "strips width<=65535 (%)"),
        ("bands_bytes", "o.bands bytes (8*bands)"),
        ("syms_bytes", "b.syms len B"),
        ("lit_one_bytes", "r.lit + r.one len B"),
        ("next_page_bytes", "arena.next_page bytes (2*pages)"),
        ("segments_bytes", "segments bytes (6*96)"),
        ("rle_meta_bytes", "rle_meta live bytes"),
    ]

    def enrich(r: dict) -> dict:
        tc = max(r["total_codes"], 1)
        d = max(r["dict_len"], 1)
        r = dict(r)
        r["lit_pct"] = 100.0 * r["codes_lit"] / tc
        r["c256_511_pct"] = 100.0 * r["codes_256_511"] / tc
        r["c512_4095_pct"] = 100.0 * (r["codes_512_1023"] + r["codes_1024_2047"] + r["codes_2048_4095"]) / tc
        r["c4096_plus_pct"] = 100.0 * (r["codes_4096_8191"] + r["codes_8192_plus"]) / tc
        r["lit_pages_pct"] = 100.0 * r["pure_lit_pages"] / max(r["num_pages"], 1)
        r["strips_u8_width_pct"] = 100.0 * r["strips_w_le_255"] / max(r["ns"], 1)
        r["strips_u16_width_pct"] = 100.0 * r["strips_w_le_65535"] / max(r["ns"], 1)
        return r

    ep = [enrich(r) for r in progs]
    print(f"{'metric':<42} {'mean':>10} {'p50':>10} {'p90':>10} {'max':>10} {'sum':>14}")
    print("-" * 100)
    for k, desc in fields:
        if k not in ep[0]:
            continue
        s = summ([float(r[k]) for r in ep])
        print(f"{desc:<42} {s['mean']:>10.1f} {s['p50']:>10.1f} {s['p90']:>10.1f} {s['max']:>10.1f} {s['sum']:>14.0f}")

    # Word length histogram aggregate
    print("\n--- Dictionary word length histogram (codes >= 256, aggregated) ---")
    wh = defaultdict(lambda: [0, 0])
    for r in progs:
        for bkt, pair in r.get("word_len_hist", {}).items():
            wh[bkt][0] += pair[0]
            wh[bkt][1] += pair[1]
    order = ["2", "3", "4", "5..8", "9..16", "17..32", "33..64", "65..128", "129..256", "257+"]
    for bkt in order:
        cnt, byt = wh[bkt]
        avg = byt / cnt if cnt else 0.0
        print(f"  {bkt:<10} codes={cnt:>9}  payload_bytes={byt:>12}  avg_len={avg:>6.1f}  slot16_bytes={cnt*16:>12}")

    # Emit-read histograms
    if "dict_emit_inline_bytes" in progs[0]:
        print("\n--- Live/read summary ---")
        for k in ("dict_emit_inline_bytes", "dict_emit_long_bytes", "long_codes_total", "long_codes_unreach", "long_codes_single_use"):
            if k in progs[0]:
                s = summ([float(r[k]) for r in progs])
                print(f"  {k:<30} mean={s['mean']:>10.1f} sum={s['sum']:>14.0f}")


if __name__ == "__main__":
    main()
