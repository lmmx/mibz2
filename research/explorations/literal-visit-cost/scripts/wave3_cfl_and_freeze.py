"""Wave 3:
1. Exact Coffee Lake (e1a43808 sim/tables/cfl.tsv) slot/port/latency pricing of
   the compiled literal-visit inner loops (spell_inline_long_avx2, run_out_u16_const_bits::<17,12>).
2. Reconcile exact visit-count share vs elapsed-time share vs removable-lane share.
3. Evaluate ALL frozen TRAIN/DEV hypotheses and bounds on HELD splits:
   - x1 held (ord >= 117, 116 blocks)
   - distinct held (ord % 50 == 25, 59 blocks)
4. Verify compressed-bit share of stmt_uuid + unique sha1_40 inside wikidata.bz2.
"""
import csv
import os
import re
import sys
from collections import Counter
from multiprocessing import Pool

import numpy as np

SCR = "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch/uc"
CFL_PATH = "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch/cfe-sim/sim/tables/cfl.tsv"
os.environ.setdefault("UC_DATA", f"{SCR}/data")
sys.path.insert(0, f"{SCR}/tools")
import blocks as B  # noqa: E402

sys.path.insert(0, "/home/antigravity/.gemini/jetski/brain/d851db7150dc8b1bdf59a7a7ad9bf24f/scratch")
import wave1_limits_and_lowerbound as W1L  # noqa: E402
import wave2_sandwich_and_bounds as W2S  # noqa: E402


def load_cfl():
    tbl = {}
    with open(CFL_PATH) as f:
        for line in f:
            parts = line.rstrip("\n").split("\t")
            if len(parts) >= 7:
                tbl[parts[0]] = parts[1:]
    return tbl


def price_cfl():
    tbl = load_cfl()
    print("=== e1a43808 Coffee Lake (cfl.tsv) Exact Loop Instruction Pricing ===")
    spell_insns = [
        ("movzx ebx, word [rcx]", "MOVZX (R32, M16)"),
        ("movzx r10d, byte [r13+rbx]", "MOVZX (R32, M8)"),
        ("cmp r10, 0xff + jne", "CMP (R64, I8)"),
        ("shl ebx, 4", "SHL (R32, I8)"),
        ("vmovups xmm0, [r14+rbx]", "VMOVUPS (XMM, M128)"),
        ("vmovups [rax], xmm0", "VMOVUPS (M128, XMM)"),
        ("add rax, r10", "ADD (R64, R64)"),
        ("add rcx, 2", "ADD (R64, I8)"),
        ("cmp rcx, r15 + jae", "CMP (R64, R64)"),
    ]
    print("\n1. spell_inline_long_avx2 (1x literal / short code, 0x5a930..0x5a95d):")
    tot_slots = 0
    for asm, key in spell_insns:
        row = tbl.get(key)
        if row:
            slots, slots_idx, ports, ports_idx, uops, lat = row[0], row[1], row[2], row[3], row[4], row[5]
            use_idx = "+" in asm
            s = int(slots_idx if use_idx else slots)
            p = ports_idx if use_idx else ports
            tot_slots += s
            print(f"   {asm:30s} | {key:22s} | slots={s} ports={p:20s} lat={lat}")
        else:
            print(f"   {asm:30s} | {key:22s} | MISSING")
    print(f"   Total fused issue slots (excl. macro-fused jcc=0): {tot_slots} (note: Jcc takes 0 extra when macro-fused; 4-wide floor = {tot_slots/4:.2f} cyc)")

    chase_insns = [
        ("mov ebp, ebx", "MOV (R32, R32)"),
        ("shr ebp, 17", "SHR (R32, I8)"),
        ("mov word [rsp+r12+0x4a8], bp", "MOV (M16, R16)"),
        ("and ebx, 0x1ffff", "AND (R32, I32)"),
        ("mov ebx, [r13+rbx*4]", "MOV (R32, M32)"),
    ]
    print("\n2. run_out_u16_const_bits::<17, 12> (1 lane-step, 0x2a900..0x2a919):")
    tot_c = 0
    for asm, key in chase_insns:
        row = tbl.get(key)
        if row:
            slots, slots_idx, ports, ports_idx, uops, lat = row[0], row[1], row[2], row[3], row[4], row[5]
            use_idx = "+" in asm
            s = int(slots_idx if use_idx else slots)
            p = ports_idx if use_idx else ports
            tot_c += s
            print(f"   {asm:30s} | {key:22s} | slots={s} ports={p:20s} lat={lat}")
        else:
            print(f"   {asm:30s} | {key:22s} | MISSING")
    print(f"   Total fused issue slots per lane-step: {tot_c} (4-wide floor = {tot_c/4:.2f} cyc; x1.266 drain = {tot_c*1.266:.2f} slots/visit)")
    print()


def held_metrics(sset, ids):
    with Pool(4) as p:
        res1 = list(p.map(W1L.one_block, [(sset, i) for i in ids]))
        res2 = list(p.map(W2S.one_block, [(sset, i) for i in ids]))
    N = sum(r["n"] for r in res1)
    M = sum(r["m"] for r in res1)
    LIT = sum(r["lit"] for r in res1)
    nb = len(res1)
    cats = Counter()
    cat_v = Counter()
    uniq_v = Counter()
    for r in res1:
        cats.update(r["cats"])
        cat_v.update(r["cat_visits"])
        for k, v in r["uniq_visits"].items():
            uniq_v[k] += v
    l3 = sum(r["lit_lcp_le3"] for r in res1)
    l4 = sum(r["lit_lcp_le4"] for r in res1)
    l16 = sum(r["lit_lcp_ge16"] for r in res1)
    swi = sum(r2["sw_interior_w3"] for r2 in res2)
    outq_fit = sum(r["outq_payload_kib"] <= 256 for r in res1)
    links_fit = sum(r["links_kib"] <= 256 for r in res1)
    nonlit_fit = sum(r["links_nonlit_kib"] <= 256 for r in res1)
    links_mean = sum(r["links_kib"] for r in res1) / nb
    outq_mean = sum(r["outq_payload_kib"] for r in res1) / nb
    nonlit_mean = sum(r["links_nonlit_kib"] for r in res1) / nb
    return dict(
        nb=nb, n=N, m=M, lit=LIT,
        lit_pct_m=100 * LIT / M,
        lit_pct_n=100 * LIT / N,
        stmt_uuid_streaks=cats["stmt_uuid"],
        stmt_uuid_pct_lit=100 * cat_v["stmt_uuid"] / LIT,
        stmt_uuid_pct_m=100 * cat_v["stmt_uuid"] / M,
        stmt_uuid_uniq_pct=100 * uniq_v["stmt_uuid"] / max(1, cat_v["stmt_uuid"]),
        sha1_streaks=cats["sha1_40"],
        sha1_pct_lit=100 * cat_v["sha1_40"] / LIT,
        sha1_uniq_pct=100 * uniq_v["sha1_40"] / max(1, cat_v["sha1_40"]),
        lcp_le3_pct_lit=100 * l3 / LIT,
        lcp_le4_pct_lit=100 * l4 / LIT,
        lcp_ge16_pct_lit=100 * l16 / LIT,
        lcp_ge16_pct_m=100 * l16 / M,
        swi_pct_lit=100 * swi / LIT,
        swi_pct_m=100 * swi / M,
        swi_total=swi,
        outq_mean=outq_mean, outq_fit=f"{outq_fit}/{nb}",
        links_mean=links_mean, links_fit=f"{links_fit}/{nb}",
        nonlit_mean=nonlit_mean, nonlit_fit=f"{nonlit_fit}/{nb}",
    )


def print_pair(label, d):
    print(f"--- {label} ({d['nb']} blocks, n={d['n']:,}, m={d['m']:,}) ---")
    print(f"  lit: {d['lit']:,} ({d['lit_pct_m']:.2f}% of m, {d['lit_pct_n']:.2f}% of n)")
    print(f"  stmt_uuid: {d['stmt_uuid_streaks']:,} streaks | {d['stmt_uuid_pct_lit']:.2f}% lit ({d['stmt_uuid_pct_m']:.2f}% m) | uniq={d['stmt_uuid_uniq_pct']:.1f}%")
    print(f"  sha1_40:   {d['sha1_streaks']:,} streaks | {d['sha1_pct_lit']:.2f}% lit | uniq={d['sha1_uniq_pct']:.1f}%")
    print(f"  lcp<=3: {d['lcp_le3_pct_lit']:.2f}% lit | lcp<=4: {d['lcp_le4_pct_lit']:.2f}% lit | lcp>=16: {d['lcp_ge16_pct_lit']:.2f}% lit ({d['lcp_ge16_pct_m']:.2f}% m)")
    print(f"  sandwich w>=3 interior (w-2): {d['swi_total']:,} ({d['swi_pct_lit']:.2f}% lit, {d['swi_pct_m']:.2f}% m)")
    print(f"  residency KiB/blk (<=256KiB L2): OutQ16={d['outq_mean']:.1f} ({d['outq_fit']}), links={d['links_mean']:.1f} ({d['links_fit']}), nonlit_links={d['nonlit_mean']:.1f} ({d['nonlit_fit']})")


if __name__ == "__main__":
    price_cfl()
    print("=== TRAIN/DEV vs HELD-OUT REPLICATION CHECK (E0 exact) ===")
    for sset in ("x1", "distinct"):
        tr, he = B.split(sset)
        d_tr = held_metrics(sset, tr)
        d_he = held_metrics(sset, he)
        print_pair(f"{sset} TRAIN/DEV", d_tr)
        print_pair(f"{sset} HELD", d_he)
        if sset == "x1":
            tot_uuid = d_tr["stmt_uuid_streaks"] + d_he["stmt_uuid_streaks"]
            tot_sha_u = d_tr["sha1_streaks"] * d_tr["sha1_uniq_pct"] / 100 + d_he["sha1_streaks"] * d_he["sha1_uniq_pct"] / 100
            bz_bits = os.path.getsize(f"{SCR}/corpora/wikidata.bz2") * 8
            uuid_bits = tot_uuid * 127.6
            sha_bits = tot_sha_u * 159.8
            print(f"\n  [wikidata.bz2 compressed-bit check]")
            print(f"    wikidata.bz2 total: {bz_bits:,} bits ({bz_bits//8:,} B, 431 blocks)")
            print(f"    {tot_uuid:,} stmt_uuid x 127.6 b = {uuid_bits:,.0f} bits ({100*uuid_bits/bz_bits:.1f}% of ENTIRE compressed file!)")
            print(f"    {tot_sha_u:,.0f} uniq sha1_40 x 159.8 b = {sha_bits:,.0f} bits ({100*sha_bits/bz_bits:.1f}% of ENTIRE compressed file!)")
            tot_swi = d_tr["swi_total"] + d_he["swi_total"]
            tot_m = d_tr["m"] + d_he["m"]
            print(f"    FULL x1 (233 Open blocks) sandwich w>=3 interior = {tot_swi:,} / {tot_m:,} ({100*tot_swi/tot_m:.2f}% of m) -> free ceiling at 2.17 ns = {tot_swi*2.17/1e6:.2f} ms x1")
        print()
