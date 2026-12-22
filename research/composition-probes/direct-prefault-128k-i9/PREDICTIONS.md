# Frozen Predictions: `bench-direct-prefault-128k-i9`

Written **before** any i9 data for `bench-direct-prefault-128k-i9` (and before `#3871`'s i9 readback
exists). Source pin: `v0.5.35` (`de62367f42d7912b58bc93cbffe32e556aa2a11a`).

## Hardware Difference Driving the Hypothesis

- **VM (Phase 1/2 screen):** 4-vCPU Xeon KVM, **2 MiB private L2**, hypervisor `#PF` trap overhead.
  - `mem_model.c` (`T=4`, 838.8 MB): `fresh_write` `213.8 ms`, `mpw_128k` `119.4 ms`, `mpw_880k`
    `131.6 ms`, `mpw_4m` `156.4 ms`.
  - `kernel_probe` (`K1_chunked_mpw_128k / K0_stock`): `wikidata-x4` `0.9337` default / `0.9479`
    jcc32; `wikidata-distinct-1200` `0.9387` default / `0.8931` jcc32.
- **Target i9-10900K:** bare metal (cheaper minor `#PF`), **256 KiB private L2** (8× smaller than
  VM L2), shared 20 MiB L3, 10 physical cores.
  - Whole Wikidata block (~880–900 KiB) exceeds private L2 by **3.5×**.
  - 128 KiB chunk stays inside private L2 alongside `slots`/`widths` (~28 KiB), amortizing 96.9% of
    minor `#PF` traps and PTE-lock acquisitions (1 syscall per 32 pages).

## 1. Registered Timing Predictions (i9-10900K, 10 unrestricted threads, `default` build)

| comparison | corpus | predicted `api_s` ratio (range) | predicted `wall` ratio (range) | peak RSS |
|---|---|---:|---:|---:|
| `direct-mpw-block / direct-plain` | `wikidata-x4` | `0.97` (`0.94–1.00`) | `0.98` (`0.95–1.00`) | `1.00` (`<= 1.01`) |
| `direct-mpw-block / direct-plain` | `wikidata-distinct-1200` | `0.97` (`0.94–1.00`) | `0.98` (`0.95–1.00`) | `1.00` (`<= 1.01`) |
| `direct-mpw-128k / direct-plain` | `wikidata-x4` | `0.94` (`0.90–0.98`) | `0.95` (`0.92–0.99`) | `1.00` (`<= 1.01`) |
| `direct-mpw-128k / direct-plain` | `wikidata-distinct-1200` | `0.94` (`0.90–0.98`) | `0.95` (`0.92–0.99`) | `1.00` (`<= 1.01`) |
| `direct-mpw-128k / direct-mpw-block` | `wikidata-x4` | `0.97` (`0.93–1.00`) | `0.975` (`0.94–1.00`) | `1.00` (`<= 1.01`) |
| `direct-mpw-128k / direct-mpw-block` | `wikidata-distinct-1200` | `0.97` (`0.93–1.00`) | `0.975` (`0.94–1.00`) | `1.00` (`<= 1.01`) |
| both switched / `direct-plain` | `text-x8` | `0.98` (`0.95–1.02`) | `0.99` (`0.96–1.02`) | `1.00` (`<= 1.01`) |
| both switched / `direct-plain` | `text`, `random` (`< 16 MiB`) | `1.00` (`0.98–1.02`) | `1.00` (`0.98–1.02`) | `1.00` (`<= 1.01`) |

`jcc32` is expected to track `default` within `±0.02`.

## 2. Registered RFO / L2 Hardware Counter Predictions (`counters_rfo.py`, unmultiplexed)

Predicted ratios per output byte on `wikidata-x4` and `wikidata-distinct-1200` at 10 threads:

| metric | `block / plain` | `128k / plain` | `128k / block` | mechanism |
|---|---:|---:|---:|---|
| `cycles:k` | `0.70–0.90` | `0.65–0.88` | `0.95–1.08` | Fewer minor `#PF` entries & PTE-lock acquisitions (`128k` trades 7× more syscalls for smaller batch latency) |
| `l2_miss` (`0x24:0x3F`) | `0.95–1.15` | `0.80–0.96` | `0.75–0.93` | `128k` keeps freshly zeroed lines in 256 KiB private L2 until `Program::emit` writes them; `block` evicts them past L2 |
| `l2_rfo_miss` (`0x24:0x22`) | `0.95–1.25` | `0.65–0.90` | `0.60–0.88` | Stores hit warm Modified/Exclusive lines in L2 under `128k` instead of missing L2 after whole-block eviction |
| `l2_all_rfo` (`0x24:0xE2`) | `0.95–1.05` | `0.95–1.05` | `0.97–1.03` | Same output bytes written; total RFO requests should stay ~flat |
| `offcore_demand_rfo` (`0xB0:0x02`) | `0.95–1.20` | `0.65–0.92` | `0.65–0.92` | Lower L2 RFO misses reduce offcore RFO requests to shared L3 / DRAM |
| `llc_misses` (`0x2E:0x41`) | `0.95–1.15` | `0.85–1.00` | `0.85–1.00` | Secondary effect if L3 capacity is pressured by 10 cores writing ~900 KiB each |
| `minor-faults` | `0.98–1.02` | `0.98–1.02` | `0.98–1.02` | Linux counts `MADV_POPULATE_WRITE` pages as minor faults |

## 3. Diagnostic Falsifier Matrix (If VM Gain Fails to Transfer)

| observed i9 outcome | counter signature | diagnosis |
|---|---|---|
| Both `block` and `128k` `>= 1.00` | `cycles:k` down little (`> 0.90`) | Bare-metal `#PF` trap overhead on i9 is too small to repay syscall overhead |
| `block` wins, `128k` ties or loses | `128k/block` `cycles:k > 1.15`, `l2_rfo_miss ~1.0` | 7× extra `madvise` syscall entries outweigh L2 residency (e.g., i9 L3 absorbs 880 KiB cheaply) |
| `128k` beats `block` and `plain` | `128k/block` `l2_rfo_miss < 0.88`, `offcore_demand_rfo < 0.92` | L2-residency mechanism confirmed on 256 KiB Comet Lake L2 |
| `128k` beats `block` only on `distinct-1200` | Larger `l2_rfo_miss` drop on `distinct-1200` | Distinct block size variance amplifies whole-block L2/L3 eviction pressure |
| `api_s` gains, `wall` neutral | `smaps_rollup` + free dominates delta | Provisioning saves inside-call latency, but teardown dominates process wall |

## Note on `#3871` Readback

If `#3871` (`bench-direct-prefault-r2-i9`) returns before this recipe is queued, its readback will
be recorded beside (never overwriting) these predictions in the journal/delta before queueing.
