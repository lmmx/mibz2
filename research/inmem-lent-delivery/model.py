#!/usr/bin/env python3
"""API-specific critical-path model for mibz2 v0.5.42 in-memory Read & lent-buffer APIs.

Anchors strictly to published v0.5.42 i9-10900K measurements:
  - research/cost-map/calibrations/v0.5.42/calibration.json (whole, memory, stream @ x4, 10T)
  - bench/release-in-memory/2026-12-31-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.42/cells.json
  - research/composition-probes/inmem-lifecycle-consolidation/results/gap.md (hash delta +10.05 ms)
  - research/v0541-10gbs/HANDOFF.md (direct-placement warm/fresh references)

No hypothetical free operations are credited: every prospective saving corresponds to a
concrete executable mechanism and is priced with paid overhead where known.
"""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CAL = ROOT / "research/cost-map/calibrations/v0.5.42/calibration.json"
INMEM = ROOT / "bench/release-in-memory/2026-12-31-intel-r-core-tm-i9-10900k-cpu-3-70ghz-0.5.42/cells.json"

BYTES_X4 = 838_800_784
BYTES_X1 = 209_700_196


def load_data():
    cal = json.loads(CAL.read_text())
    inmem = json.loads(INMEM.read_text())
    return cal, inmem


def stage_user_ms(mode_data: dict, name: str) -> float:
    st = mode_data["stages"].get(name)
    if not st:
        return 0.0
    return st["cpu_ms"] - st["kernel_ms"]


def stage_kern_ms(mode_data: dict, name: str) -> float:
    st = mode_data["stages"].get(name)
    if not st:
        return 0.0
    return st["kernel_ms"]


def critical_path_wall(
    decode_cpu_ms: float,
    caller_only_ms: float,
    cores: float,
    startup_tail_ms: float,
) -> dict:
    """Two-station coupled bound on P = cores (e.g., 9 bg + 1 main = 10 cores).

    When caller_only_ms <= decode_cpu_ms / cores, main spends the remainder assisting decode,
    so all P cores contribute: T = decode_cpu / (P - C_call/T) => T = (decode_cpu + C_call)/P.
    When caller_only_ms > decode_cpu_ms / (P - 1), main cannot assist at all and becomes the
    serial bottleneck: T = max(caller_only_ms, decode_cpu_ms / (P - 1)).
    """
    t_pooled = (decode_cpu_ms + caller_only_ms) / cores
    t_bg = decode_cpu_ms / max(cores - 1.0, 1e-9)
    if caller_only_ms >= t_pooled:
        t_work = max(caller_only_ms, t_bg)
        u_main = 0.0
        regime = "caller-bound" if caller_only_ms > t_bg else "bg-worker-bound"
    else:
        t_work = t_pooled
        u_main = max(0.0, 1.0 - caller_only_ms / t_pooled)
        regime = "cooperative-pool"
    t_wall = t_work + startup_tail_ms
    return {
        "t_wall_ms": t_wall,
        "gbps": BYTES_X4 / (t_wall * 1e6),
        "u_main": u_main,
        "eff_decode_cores": (cores - 1.0) + u_main,
        "regime": regime,
        "t_pooled_ms": t_pooled,
        "t_bg_ms": t_bg,
    }


def main():
    cal, inmem = load_data()
    w = cal["modes"]["whole"]
    m = cal["modes"]["memory"]
    s = cal["modes"]["stream"]

    # 1. Exact v0.5.42 stage decomposition (user vs kernel CPU, x4 = 838.8 MB, 10T)
    w_user = w["cpu_ms"] - sum(d["kernel_ms"] for d in w["stages"].values())
    w_kern = sum(d["kernel_ms"] for d in w["stages"].values())
    m_user = m["cpu_ms"] - sum(d["kernel_ms"] for d in m["stages"].values())
    m_kern = sum(d["kernel_ms"] for d in m["stages"].values())
    s_user = s["cpu_ms"] - sum(d["kernel_ms"] for d in s["stages"].values())
    s_kern = sum(d["kernel_ms"] for d in s["stages"].values())

    # Note: calibration `memory` uses recal_driver.rs `b.iter().step_by(64)` -> stage `driver`!
    m_driver_u = stage_user_ms(m, "driver")
    s_driver_u = stage_user_ms(s, "driver")
    m_decode_u = m_user - m_driver_u

    # Front-end comparison (whole uses joined::Front; memory uses huffman_scan + rank_front)
    w_front = stage_user_ms(w, "joined_front") + stage_user_ms(w, "huffman_scan") + stage_user_ms(w, "rank_front")
    m_front = stage_user_ms(m, "huffman_scan") + stage_user_ms(m, "rank_front")
    front_delta = m_front - w_front

    # Other decode differences (induction, crc, chase, spelling, wiring, mtf_rle2, rle1, pass1)
    other_stages = ["magic_scan", "induction", "wiring", "chase_or_walk", "spelling", "crc", "pass1", "mtf_rle2", "rle1", "fallback_bwt", "libc", "other_overhead"]
    other_delta = sum(stage_user_ms(m, k) - stage_user_ms(w, k) for k in other_stages)

    # Published release-in-memory cells
    def cell(corpus, threads):
        return next(r for r in inmem if r["corpus"] == corpus and r["threads"] == threads)

    x4_10 = cell("wikidata-x4", 10)
    x4_16 = cell("wikidata-x4", 16)
    x4_8 = cell("wikidata-x4", 8)
    x1_10 = cell("wikidata", 10)

    lent10_ms = BYTES_X4 / (x4_10["mbps"]["inmem_lent"] * 1e3)
    lent16_ms = BYTES_X4 / (x4_16["mbps"]["inmem_lent"] * 1e3)
    read10_ms = BYTES_X4 / (x4_10["mbps"]["inmem"] * 1e3)
    read16_ms = BYTES_X4 / (x4_16["mbps"]["inmem"] * 1e3)
    lent8_ms = BYTES_X4 / (x4_8["mbps"]["inmem_lent"] * 1e3)
    read8_ms = BYTES_X4 / (x4_8["mbps"]["inmem"] * 1e3)
    x1_lent10_ms = BYTES_X1 / (x1_10["mbps"]["inmem_lent"] * 1e3)
    x1_read10_ms = BYTES_X1 / (x1_10["mbps"]["inmem"] * 1e3)

    print("=" * 84)
    print("MIBZ2 v0.5.42 IN-MEMORY READ & LENT-BUFFER CRITICAL-PATH MODEL (i9-10900K, 10T)")
    print("=" * 84)
    print(f"Targets: 9 GB/s = {BYTES_X4/9e6:.2f} ms | 10 GB/s = {BYTES_X4/10e6:.2f} ms (x4 = {BYTES_X4:,} B)")
    print(f"Published v0.5.42 release-in-memory (ab, full 64-bit hash, 10T / 16T peak):")
    print(f"  x4 lent (fill_buf): 10T = {lent10_ms:.2f} ms ({x4_10['mbps']['inmem_lent']/1e3:.3f} GB/s) | 16T peak = {lent16_ms:.2f} ms ({x4_16['mbps']['inmem_lent']/1e3:.3f} GB/s)")
    print(f"  x4 Read (4 MiB buf): 10T = {read10_ms:.2f} ms ({x4_10['mbps']['inmem']/1e3:.3f} GB/s) | 16T peak = {read16_ms:.2f} ms ({x4_16['mbps']['inmem']/1e3:.3f} GB/s)")
    print(f"  x4 Read - lent cliff: 8T = {read8_ms-lent8_ms:.2f} ms | 10T = {read10_ms-lent10_ms:.2f} ms")
    print(f"  x1 lent 10T = {x1_lent10_ms:.2f} ms ({x1_10['mbps']['inmem_lent']/1e3:.3f} GB/s) | x1/x4*4 = {x1_lent10_ms*4:.2f} ms (+{x1_lent10_ms*4-lent10_ms:.2f} ms fixed tax)")
    print(f"  x1 Read 10T = {x1_read10_ms:.2f} ms ({x1_10['mbps']['inmem']/1e3:.3f} GB/s) | x1/x4*4 = {x1_read10_ms*4:.2f} ms")

    print("\n--- 1. v0.5.42 Calibration CPU Ledger (x4, 10T, recal_driver step_by(64)) ---")
    print(f"  whole  (placed::contiguous, fresh Vec): wall={w['wall_ms']:.2f} ms, cpu={w['cpu_ms']:.2f} (user={w_user:.2f}, kern={w_kern:.2f}), ghz={w['ghz']:.3f}")
    print(f"  memory (par_fused, recycled Vecs)     : wall={m['wall_ms']:.2f} ms, cpu={m['cpu_ms']:.2f} (user={m_user:.2f}, kern={m_kern:.2f}), ghz={m['ghz']:.3f}")
    print(f"  stream (StreamDecoder, recycled Vecs) : wall={s['wall_ms']:.2f} ms, cpu={s['cpu_ms']:.2f} (user={s_user:.2f}, kern={s_kern:.2f}), ghz={s['ghz']:.3f}")
    print(f"  memory decode-only user CPU (excl. driver): {m_decode_u:.2f} ms (vs whole user {w_user:.2f} ms -> +{m_decode_u - w_user:.2f} ms avoidable!)")

    print("\n--- 2. Exact Attribution of memory vs whole (user ms, 10T x4) ---")
    print(f"  (a) Front-end (huffman_scan + rank_front vs joined_front): {m_front:.2f} vs {w_front:.2f} = {front_delta:+.2f} ms user")
    for k in other_stages:
        dm = stage_user_ms(m, k)
        dw = stage_user_ms(w, k)
        if abs(dm - dw) >= 0.5:
            print(f"  (b) {k:16s}: memory={dm:7.2f} vs whole={dw:7.2f} = {dm-dw:+7.2f} ms user")
    print(f"      subtotal other decode stages: {other_delta:+.2f} ms user")
    print(f"  (c) driver (step_by(64) on main): memory={m_driver_u:.2f} ms (IPC=0.117, 96.5% BE, 16.3 GB/s DRAM!)")
    print(f"                                    stream={s_driver_u:.2f} ms (IPC=0.504, 87.3% BE, 58.4 GB/s L3!)")
    print(f"                                    -> +{m_driver_u - s_driver_u:.2f} ms DRAM-eviction stall on main!")
    print(f"  (d) kernel page faults avoided by recycling: {m_kern:.2f} vs {w_kern:.2f} = {m_kern - w_kern:+.2f} ms kern")
    print(f"  Note: whole clock={w['ghz']:.3f} GHz vs memory clock={m['ghz']:.3f} GHz (memory +2.6% faster clock!).")
    print(f"        Clock-normalized to 5.05 GHz, memory decode user CPU is {m_decode_u * m['ghz'] / w['ghz']:.2f} ms.")

    # Six-dimension critical path breakdown
    # Observed memory calibration wall = 104.15 ms, (m_decode_u + m_driver_u)/10 = 96.85 ms -> startup/tail/sync residual ~7.30 ms
    # (includes double thread-pool spawn/join, magic_scan barrier, last-block tail, condvar wakeup latency, kernel 17.6 ms)
    tail_mem = m["wall_ms"] - (m_decode_u + m_driver_u) / 10.0
    print(f"\n--- 3. Six-Dimension Gap Attribution (7.96 -> 9–10 GB/s) ---")
    print(f"  Observed memory residual (wall - total_user/10): {tail_mem:.2f} ms")
    print(f"    1. Available independent blocks: x4=1724 blocks (~0.48 ms/block/core -> tail ~0.5–1.5 ms);")
    print(f"       x1=431 blocks adds {(x1_lent10_ms*4-lent10_ms)/4:.2f} ms fixed startup/scan/tail per call.")
    print(f"       Small 1–8 block inputs over-spawn 9 bg workers in par_fused.rs:759.")
    print(f"    2. Worker utilisation: P=10 (9 bg + main). In recal_driver, main spends {m_driver_u:.1f} ms")
    print(f"       in driver -> u_main = {1 - m_driver_u/m['wall_ms']:.2f}, eff_cores = {9 + 1 - m_driver_u/m['wall_ms']:.2f}.")
    print(f"       In ab lent+hash (+~10 ms vs decoder-only), main is ~61 ms busy -> eff_cores ~9.4.")
    print(f"       In ab Read+hash (123.8 ms), copy+hash ~100–110 ms -> eff_cores ~9.0 (bg-worker-bound!).")
    print(f"    3. Output-buffer ownership & lifetime: recycling saves {w_kern - m_kern:.1f} ms kernel faults,")
    print(f"       but window=40 / READY_BYTE_CAP=32 MiB / free_cap=40 + ~30 MiB Scratch > 20 MiB L3.")
    print(f"       Ready blocks evicted to DRAM -> driver IPC collapses 0.504 -> 0.117 (+{m_driver_u - s_driver_u:.1f} ms main CPU!).")
    print(f"    4. Copies: Read copies 839 MB into non-'static &mut [u8], adding +18.1 ms at 10T (123.8 vs 105.7 ms).")
    print(f"       At DRAM-evicted speed (~16–20 GB/s), 839 MB copy+hash saturates main; at L3 speed (~40–58 GB/s),")
    print(f"       copy takes ~14–21 ms and stays cooperative!")
    print(f"    5. Handovers: front-end (no joined::Front) costs +{front_delta:.2f} ms user CPU (+{front_delta/10:.2f} ms wall).")
    print(f"       Locking: 4 mutex acquisitions/block + notify_all() thundering herd + double thread spawn/join.")
    print(f"    6. Caller waits: par_fused.rs:824 calls try_claim_work() when Waiting(need_i), decoding a")
    print(f"       distant block j (~1 ms) while need_i finishes in ~0.1 ms (HOL delivery stall + backlog growth).")

    # Priced scenarios (all CPU costs paid; NO free hypotheticals)
    # Note: clock difference between whole (5.05) and memory (5.18) means we report conservative numbers!
    print("\n--- 4. Priced Prospective Scenarios (x4, 10T, i9-10900K, conservative) ---")
    # Baseline model anchor (matches published v0.5.42)
    scenarios = [
        ("v0.5.42 lent (step_by(64) cal)", m_decode_u, m_driver_u, 10.0, tail_mem),
        ("v0.5.42 lent (ab full hash)", m_decode_u, 51.5 + 10.0, 10.0, tail_mem + 1.5),
        ("v0.5.42 Read (ab full hash, 4 MiB)", m_decode_u, 105.0, 10.0, tail_mem + 2.0),
        ("A: joined::Front only (lent+step64)", m_decode_u - front_delta, m_driver_u, 10.0, tail_mem),
        ("B: joined::Front + L3-bound (low)", m_decode_u - front_delta, 30.0, 10.0, tail_mem - 1.0),
        ("B: joined::Front + L3-bound (mid)", m_decode_u - front_delta, 20.0, 10.0, tail_mem - 1.5),
        ("B: joined::Front + ab hash (low)", m_decode_u - front_delta, 40.0, 10.0, tail_mem - 1.0),
        ("B: joined::Front + ab hash (mid)", m_decode_u - front_delta, 30.0, 10.0, tail_mem - 1.5),
        ("B: joined::Front + Read+hash (mid)", m_decode_u - front_delta, 55.0, 10.0, tail_mem - 1.0),
        ("B: joined::Front + Read+hash (hi)", m_decode_u - front_delta, 40.0, 10.0, tail_mem - 1.5),
        ("CEILING: direct-warm (no copy/hash/fault)", w_user, 0.0, 10.0, 5.5),
        ("CEILING: direct-warm + L3 step64", w_user, s_driver_u, 10.0, 5.5),
    ]
    print(f"  {'Scenario':42s} | {'dec_ms':>6s} {'call':>5s} {'tail':>5s} | {'wall':>6s} {'GB/s':>6s} | {'u_main':>6s} {'regime'}")
    print("  " + "-" * 105)
    for name, dec, call, cores, tail in scenarios:
        r = critical_path_wall(dec, call, cores, tail)
        print(f"  {name:42s} | {dec:6.1f} {call:5.1f} {tail:5.1f} | {r['t_wall_ms']:6.2f} {r['gbps']:6.3f} | {r['u_main']:6.2f} {r['regime']}")

    print("\n--- 5. Prospective Gain vs v0.5.42 (checking >= 10% threshold) ---")
    base_lent_hash = critical_path_wall(m_decode_u, 61.5, 10.0, tail_mem + 1.5)["t_wall_ms"]
    base_read_hash = critical_path_wall(m_decode_u, 105.0, 10.0, tail_mem + 2.0)["t_wall_ms"]
    # Conservative: only credit joined_front (-127.4 ms) + zero extra clock bonus + L3 driver relief
    for label, base, dec, call, tail in [
        ("lent+hash (joined only, DRAM driver unchanged)", lent10_ms, m_decode_u - front_delta, 61.5, tail_mem + 1.0),
        ("lent+hash (joined + L3 relief 61.5->40 ms)", lent10_ms, m_decode_u - front_delta, 40.0, tail_mem - 1.0),
        ("lent+hash (joined + L3 relief 61.5->30 ms)", lent10_ms, m_decode_u - front_delta, 30.0, tail_mem - 1.5),
        ("lent dec-only (joined + L3 relief, ref 95 ms)", 95.0, m_decode_u - front_delta, 15.0, tail_mem - 1.5),
        ("Read+hash (joined only, DRAM copy unchanged)", read10_ms, m_decode_u - front_delta, 105.0, tail_mem + 1.0),
        ("Read+hash (joined + L3 relief 105->55 ms)", read10_ms, m_decode_u - front_delta, 55.0, tail_mem - 1.0),
    ]:
        r = critical_path_wall(dec, call, 10.0, tail)
        gain_pct = (base / r["t_wall_ms"] - 1.0) * 100.0
        print(f"  {label:48s}: {r['t_wall_ms']:6.2f} ms ({r['gbps']:.3f} GB/s), +{gain_pct:5.1f}% throughput ({r['regime']})")

    print("\n--- 6. Reconciled Measured Evidence (4-core VM + Cachegrind, cand vs stock v0.5.42) ---")
    print("  Cachegrind (D, 4T, 16 MiB LL):")
    print("    wd-dist-8b: Ir 112,028,164 -> 90,119,377 (-19.6%; beats direct-warm 91,698,891)")
    print("                Bcm 372,424 -> 316,741 (-15.0%), DLmw 230,875 -> 155,810 (-32.5%; -35.8% vs dw)")
    print("    wd-rep-8b : Ir 118,864,831 -> 100,872,716 (-15.1%), Bcm 448,054 -> 369,596 (-17.5%)")
    print("  VM 4T paired D/J ratios (cand / stock, pinned 0-3):")
    print("    wikidata-x4 lent-hash  : D 0.8265 [0.782, 0.874] | J 0.8703 [0.828, 0.915] | RSS 91.5->91.6 MiB")
    print("    wikidata-x4 lent-end   : D 0.8564 [0.784, 0.936] | J 0.8015 [0.748, 0.859] | RSS 91.5->91.6 MiB")
    print("    wikidata-x4 read4m-hash: D 0.8599 [0.791, 0.935] | J 0.8107 [0.675, 0.974] | RSS 91.5->91.7 MiB")
    print("    wd-dist-1724b lent-hash: D 0.7771 | J 0.7804 (CPU -21.6%) | RSS 240.8->240.8 MiB")
    print("  Verdict: conservative i9 lent+hash projection (+13.1% -> ~8.98 GB/s) clears >=10% bar;")
    print("           L3/driver relief on i9 (9.4-9.6 GB/s lent, ~9.2 GB/s Read) requires i9 verification.")


if __name__ == "__main__":
    main()
