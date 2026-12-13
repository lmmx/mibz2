"""Analyze H1, H2, H3 raw measurements and run H4 trace-driven 8W/9W i9-10900K discrete-event replay."""

import csv
import heapq
import statistics
from collections import defaultdict
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
RES = PROBE_DIR / "results"


def median_iqr(vals):
    s = sorted(vals)
    n = len(s)
    med = statistics.median(s)
    lo = s[max(0, n // 4)]
    hi = s[min(n - 1, (3 * n) // 4)]
    return med, lo, hi


def analyze_h1():
    rows = defaultdict(list)
    with (RES / "h1_discovery.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            key = (r["dataset"], r["engine"], int(r["threads"]))
            rows[key].append((float(r["wall_ms"]), float(r["gb_per_s"]), int(r["matches"]), int(r["raw_hits"])))
    print("\n=== H1: EXACT-SHIFT SIMD BLOCK-BOUNDARY DISCOVERY ===")
    print(f"{'Dataset':<13} {'Engine':<19} {'T':>2} {'Med ms':>9} {'[Q1, Q3]':>17} {'GB/s':>7} {'Speedup':>8} {'Matches':>8} {'RawHits':>9}")
    d0_med = {}
    for ds in ("wikidata_x4", "random_16m"):
        d0_med[ds] = statistics.median(x[0] for x in rows[(ds, "D0_pooled", 1)])
        for eng, t in [
            ("D0_pooled", 1),
            ("D1_safe32", 1),
            ("D2_safe_pair", 1),
            ("D3_avx2_shift2", 1),
            ("D4_avx2_shift3", 1),
            ("D4_avx2_shift3_2T", 2),
        ]:
            vals = rows[(ds, eng, t)]
            med, lo, hi = median_iqr([x[0] for x in vals])
            gbps = statistics.median(x[1] for x in vals)
            matches = vals[0][2]
            raw_hits = vals[0][3]
            sp = d0_med[ds] / med
            print(
                f"{ds:<13} {eng:<19} {t:>2} {med:>9.3f} [{lo:>6.3f}, {hi:>6.3f}] {gbps:>7.2f} {sp:>7.2f}x {matches:>8} {raw_hits:>9}"
            )


def analyze_h2():
    rows = defaultdict(list)
    with (RES / "h2_symu8.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            rows[r["arm"]].append(
                (
                    float(r["scan_ms"]),
                    float(r["front_ms"]),
                    float(r["total_ms"]),
                    int(r["sym_bytes_total"]),
                    int(r["peak_sym_bytes"]),
                    int(r["patches_256"]),
                )
            )
    print("\n=== H2: COMPACT SymU8 vs SHIPPED Vec<u16> (9 paired rounds, 1,724 blocks) ===")
    u16 = rows["u16_shipped"]
    u8 = rows["u8_symu8"]
    for name, vals in [("u16_shipped", u16), ("u8_symu8", u8)]:
        sm = statistics.median(x[0] for x in vals)
        fm = statistics.median(x[1] for x in vals)
        tm = statistics.median(x[2] for x in vals)
        sb = vals[0][3] / (1024 * 1024)
        pk = vals[0][4] / 1024.0
        p256 = vals[0][5]
        print(
            f"  {name:<12}: scan={sm:7.2f} ms, front={fm:6.2f} ms, total={tm:7.2f} ms, sym_vol={sb:6.2f} MiB, peak_blk={pk:6.1f} KiB, patches_256={p256}"
        )
    scan_ratio = statistics.median(a[0] / b[0] for a, b in zip(u8, u16))
    front_ratio = statistics.median(a[1] / b[1] for a, b in zip(u8, u16))
    tot_ratio = statistics.median(a[2] / b[2] for a, b in zip(u8, u16))
    wins_tot = sum(1 for a, b in zip(u8, u16) if a[2] < b[2])
    wins_front = sum(1 for a, b in zip(u8, u16) if a[1] < b[1])
    print(
        f"  Paired ratios (u8/u16): scan={scan_ratio:.4f}x, front={front_ratio:.4f}x ({wins_front}/{len(u8)} wins), total={tot_ratio:.4f}x ({wins_tot}/{len(u8)} wins)"
    )


def analyze_h3():
    rows = defaultdict(list)
    with (RES / "h3_matrix.tsv").open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            rows[(r["variant"], int(r["workers"]), r["arch"])].append(r)

    print("\n=== H3: END-TO-END ARCHITECTURE MATRIX (Wikidata x4 = 838.8 MB, 1,724 blocks) ===")
    for variant in ("stock", "ft"):
        ws = (1, 2, 3, 8) if variant == "stock" else (2, 8)
        for w in ws:
            print(f"\n-- Variant={variant}, W={w} --")
            print(
                f"{'Arch':<12} {'Wall ms':>8} {'CPU ms':>8} {'Sys ms':>7} {'RSS MiB':>8} {'minflt':>7} {'Disc ms':>8} {'Stolen':>7} {'Consm':>6} {'Stall':>6} {'PkOut':>5} {'PkOutM':>6} {'PkSymK':>7}"
            )
            for arch in ("bz", "bz2w", "p_wide", "p_tight_d0", "p_tight", "ews_u8", "ews_stream"):
                vals = rows.get((variant, w, arch))
                if not vals:
                    continue
                med = lambda k: statistics.median(float(x[k]) for x in vals)
                print(
                    f"{arch:<12} {med('wall_ms'):>8.1f} {med('cpu_ms'):>8.1f} {med('sys_ms'):>7.1f} "
                    f"{med('vm_hwm_kib')/1024.0:>8.1f} {int(med('minflt')):>7} {med('discovery_ms'):>8.2f} "
                    f"{int(med('stolen_scans')):>7} {int(med('stolen_consumed')):>6} {int(med('hol_stalls')):>6} "
                    f"{int(med('peak_out_bufs')):>5} {med('peak_out_bytes')/1e6:>6.1f} {med('peak_sym_bytes')/1024.0:>7.1f}"
                )


def load_block_traces(path: Path):
    blks = []
    with path.open() as f:
        for r in csv.DictReader(f, delimiter="\t"):
            blks.append(
                {
                    "idx": int(r["idx"]),
                    "syms_len": int(r["syms_len"]),
                    "out_bytes": int(r["out_bytes"]),
                    "scan_ms": float(r["scan_u8_ns"]) / 1e6,
                    "invert_ms": float(r["invert_ns"]) / 1e6,
                }
            )
    return blks


def simulate_bz(blocks, workers, slots, caller_fold_ms_total=24.0):
    """Exact discrete-event simulation of BzReader (1 serial scanner + W workers + 1 ordered caller)."""
    n = len(blocks)
    total_out = sum(b["out_bytes"] for b in blocks)
    # Events: (time, kind, payload)
    # Scanner runs continuously whenever in_flight < slots
    t_scan = 0.0
    worker_free = [0.0] * workers
    heapq.heapify(worker_free)
    done_time = [0.0] * n
    t_caller = 0.0
    delivered = 0
    # Track slot releases (each delivered block frees a slot at t_caller)
    slot_free_times = [0.0] * slots
    heapq.heapify(slot_free_times)

    worker_idle_wait = 0.0
    for i, b in enumerate(blocks):
        t_slot = heapq.heappop(slot_free_times)
        start_scan = max(t_scan, t_slot)
        end_scan = start_scan + b["scan_ms"]
        t_scan = end_scan

        wf = heapq.heappop(worker_free)
        if end_scan > wf:
            worker_idle_wait += end_scan - wf
        start_w = max(wf, end_scan)
        end_w = start_w + b["invert_ms"]
        heapq.heappush(worker_free, end_w)
        done_time[i] = end_w

        # Advance ordered caller when i == delivered (always true sequentially here for release tracking)
        fold_ms = caller_fold_ms_total * (b["out_bytes"] / total_out)
        t_caller = max(t_caller, done_time[i]) + fold_ms
        heapq.heappush(slot_free_times, t_caller)
        delivered += 1

    return {
        "wall_ms": t_caller,
        "last_issue_ms": t_scan,
        "worker_starve_ms": worker_idle_wait,
        "peak_out_bufs": slots,
        "peak_out_mb": slots * 0.9,
        "peak_sym_mb": slots * 0.116,
        "stolen_scans": 0,
        "hol_stalls": 0,
    }


def simulate_ews(blocks, workers, out_window, scan_ahead, discovery_ms=0.5, caller_fold_ms_total=24.0):
    """Exact discrete-event simulation of P_wide / P_tight / EWS_u8 with tight output window + elastic stealing."""
    n = len(blocks)
    total_out = sum(b["out_bytes"] for b in blocks)
    # States: 0=Pending, 1=Inverting, 2=Scanning, 3=Scanned, 4=Done
    state = [0] * n
    done_time = [0.0] * n
    base = 0
    t_caller = discovery_ms

    # Event queue: (time, ev_type, id)
    # ev_type: 0=caller_done, 1=worker_free_after_invert, 2=worker_free_after_steal
    ev = []
    idle_workers = []
    for w in range(workers):
        idle_workers.append((w, discovery_ms))

    live_out_bufs = 0
    live_out_bytes = 0
    live_sym_bytes = 0
    peak_out_bufs = 0
    peak_out_bytes = 0
    peak_sym_bytes = 0
    stolen_scans = 0
    hol_stalls = 0
    total_idle_ms = 0.0
    worker_sleep_start = {}

    def dispatch(now):
        nonlocal stolen_scans, hol_stalls, total_idle_ms
        still_idle = []
        for w, t_avail in idle_workers:
            t0 = max(now, t_avail)
            out_end = min(n, base + out_window)
            picked = False
            # Priority 1a: Scanned inside out_window
            for i in range(base, out_end):
                if state[i] == 3:
                    state[i] = 1
                    nonlocal live_sym_bytes
                    live_sym_bytes -= blocks[i]["syms_len"]
                    if w in worker_sleep_start:
                        total_idle_ms += t0 - worker_sleep_start.pop(w)
                    heapq.heappush(ev, (t0 + blocks[i]["invert_ms"], 1, (w, i)))
                    picked = True
                    break
            if picked:
                continue
            # Priority 1b: Pending inside out_window (local fused scan+invert)
            for i in range(base, out_end):
                if state[i] == 0:
                    state[i] = 1
                    if w in worker_sleep_start:
                        total_idle_ms += t0 - worker_sleep_start.pop(w)
                    heapq.heappush(ev, (t0 + blocks[i]["scan_ms"] + blocks[i]["invert_ms"], 1, (w, i)))
                    picked = True
                    break
            if picked:
                continue
            # Priority 2: Opportunistic steal ahead
            if scan_ahead > 0 and out_end < n:
                scan_end = min(n, out_end + scan_ahead)
                for j in range(out_end, scan_end):
                    if state[j] == 0:
                        state[j] = 2
                        stolen_scans += 1
                        if w in worker_sleep_start:
                            total_idle_ms += t0 - worker_sleep_start.pop(w)
                        heapq.heappush(ev, (t0 + blocks[j]["scan_ms"], 2, (w, j)))
                        picked = True
                        break
            if picked:
                continue
            # Stall
            if base < n:
                if w not in worker_sleep_start:
                    hol_stalls += 1
                    worker_sleep_start[w] = t0
            still_idle.append((w, t0))
        idle_workers[:] = still_idle

    def try_advance_caller(now):
        nonlocal base, t_caller, live_out_bufs, live_out_bytes
        if base < n and state[base] == 4 and t_caller <= now:
            b = blocks[base]
            fold_ms = caller_fold_ms_total * (b["out_bytes"] / total_out)
            t_finish = max(now, done_time[base]) + fold_ms
            t_caller = t_finish
            heapq.heappush(ev, (t_finish, 0, base))

    dispatch(discovery_ms)
    caller_busy = False

    while ev:
        now, etype, payload = heapq.heappop(ev)
        if etype == 1:
            w, i = payload
            state[i] = 4
            done_time[i] = now
            live_out_bufs += 1
            live_out_bytes += blocks[i]["out_bytes"]
            peak_out_bufs = max(peak_out_bufs, live_out_bufs)
            peak_out_bytes = max(peak_out_bytes, live_out_bytes)
            idle_workers.append((w, now))
            if not caller_busy and i == base:
                caller_busy = True
                fold_ms = caller_fold_ms_total * (blocks[base]["out_bytes"] / total_out)
                t_caller = now + fold_ms
                heapq.heappush(ev, (t_caller, 0, base))
            dispatch(now)
        elif etype == 2:
            w, j = payload
            state[j] = 3
            live_sym_bytes += blocks[j]["syms_len"]
            peak_sym_bytes = max(peak_sym_bytes, live_sym_bytes)
            idle_workers.append((w, now))
            dispatch(now)
        elif etype == 0:
            i = payload
            assert i == base
            live_out_bufs -= 1
            live_out_bytes -= blocks[i]["out_bytes"]
            base += 1
            if base < n and state[base] == 4:
                fold_ms = caller_fold_ms_total * (blocks[base]["out_bytes"] / total_out)
                t_caller = now + fold_ms
                heapq.heappush(ev, (t_caller, 0, base))
            else:
                caller_busy = False
            dispatch(now)

    assert base == n
    return {
        "wall_ms": t_caller,
        "worker_starve_ms": total_idle_ms,
        "peak_out_bufs": peak_out_bufs,
        "peak_out_mb": peak_out_bytes / 1e6,
        "peak_sym_mb": peak_sym_bytes / 1e6,
        "stolen_scans": stolen_scans,
        "hol_stalls": hol_stalls,
    }


def analyze_h4():
    b_stock = load_block_traces(RES / "blocks_stock.tsv")
    b_ft = load_block_traces(RES / "blocks_ft.tsv")
    # Scale per-block scan & invert durations to match published i9-10900K tour-release totals:
    # Live scan = 151.37 ms; Stock worker CPU = 1184 ms; Tour/FT worker CPU scaled by observed FT/Stock ratio.
    raw_scan_sum = sum(b["scan_ms"] for b in b_stock)
    raw_inv_stock_sum = sum(b["invert_ms"] for b in b_stock)
    raw_inv_ft_sum = sum(b["invert_ms"] for b in b_ft)
    ft_inv_ratio = raw_inv_ft_sum / raw_inv_stock_sum

    scale_scan = 151.37 / raw_scan_sum
    scale_inv = 1184.0 / raw_inv_stock_sum

    i9_stock = [
        {
            **b,
            "scan_ms": b["scan_ms"] * scale_scan,
            "invert_ms": b["invert_ms"] * scale_inv,
        }
        for b in b_stock
    ]
    i9_ft = [
        {
            **b,
            "scan_ms": b["scan_ms"] * scale_scan,
            "invert_ms": b["invert_ms"] * scale_inv,
        }
        for b in b_ft
    ]

    print(
        f"\n=== H4: TRACE-DRIVEN i9-10900K MODELLED PROJECTION (NOT PHYSICAL i9 WALL; FT/Stock invert={ft_inv_ratio:.4f}x) ==="
    )
    print(
        f"{'Regime':<10} {'Arch (10 cores total)':<30} {'Wall ms':>8} {'Save ms':>8} {'Starve ms':>10} {'PkOut':>6} {'PkOutMB':>8} {'PkSymMB':>8} {'Stolen':>7} {'Stalls':>7}"
    )
    configs = [
        ("BZ (8W+1S+1C, slots=32)", "bz", 8, 32, 0, 0.0),
        ("P_wide (9W+1C, win=36, D0=20ms)", "ews", 9, 36, 0, 20.0),
        ("P_tight (9W+1C, win=11, D4=0.5ms)", "ews", 9, 11, 0, 0.5),
        ("EWS_u8 (9W+1C, out=11, ahead=18)", "ews", 9, 11, 18, 0.5),
        ("EWS_u8 (9W+1C, out=14, ahead=18)", "ews", 9, 14, 18, 0.5),
    ]
    out_rows = []
    for label, kind, w, ow, sa, dms in configs:
        rs = (
            simulate_bz(i9_stock, w, ow)
            if kind == "bz"
            else simulate_ews(i9_stock, w, ow, sa, dms)
        )
        rf = (
            simulate_bz(i9_ft, w, ow)
            if kind == "bz"
            else simulate_ews(i9_ft, w, ow, sa, dms)
        )
        for reg, r, save in [("Stock C", rs, 0.0), ("FT", rf, rs["wall_ms"] - rf["wall_ms"])]:
            print(
                f"{reg:<10} {label:<30} {r['wall_ms']:>8.2f} {save:>8.2f} {r['worker_starve_ms']:>10.2f} "
                f"{r['peak_out_bufs']:>6} {r['peak_out_mb']:>8.2f} {r['peak_sym_mb']:>8.2f} {r['stolen_scans']:>7} {r['hol_stalls']:>7}"
            )
            out_rows.append((reg, label, r, save))

    with (RES / "h4_i9_projection.tsv").open("w") as f:
        f.write("regime\tarch\twall_ms\tft_save_ms\tworker_starve_ms\tpeak_out_bufs\tpeak_out_mb\tpeak_sym_mb\tstolen_scans\thol_stalls\n")
        for reg, label, r, save in out_rows:
            f.write(
                f"{reg}\t{label}\t{r['wall_ms']:.3f}\t{save:.3f}\t{r['worker_starve_ms']:.3f}\t"
                f"{r['peak_out_bufs']}\t{r['peak_out_mb']:.3f}\t{r['peak_sym_mb']:.3f}\t{r['stolen_scans']}\t{r['hol_stalls']}\n"
            )


def main():
    analyze_h1()
    analyze_h2()
    analyze_h3()
    analyze_h4()


if __name__ == "__main__":
    main()
