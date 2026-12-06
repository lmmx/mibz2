# u10-sequential-attribution: frozen protocol

Investigation `decoder-composition--u10-sequential-attribution` (programme `decoder-composition`),
drawing on `decoder-composition--u9-u10-i9-transfer` (i9 readback, 6 December 2026) and
`decoder-composition--zero-memset-clamped-direct-open` (#2499, the U9/U10 probe). Frozen before
any timing; exactness was checked first (below). Any change to arms, corpora, rounds or rules is
a new registration.

## Question

The i9 readback found U10's sequential decode 0.777x [0.766, 0.789] of shipped `BzReader::new`
wall on Wikidata at one thread with 0.67x peak RSS, 0.88x on the runs guard and neutral on text
(1.022 [0.990, 1.055]). Which steps between the shipped decoder and U10 carry that gap, and what
is the smallest component set worth porting into the shipped decoder under shipped scheduling?

Comparative development only: no default, port or adoption follows from this record. VM wall
is a diagnostic; transfer to the i9 remains a physical question.

## Arms (one binary, `src/main.rs`; all decode on the calling thread into a streaming sink)

| step | arm | what it is |
|---|---|---|
| S0 | `ship_reader` | shipped `BzReader::new` (the i9's `mibz2-b3` at T = 1): Seq(Cells) |
| S1 | `ship_cells` | shipped `stream::Scanner` + `decode_block::<Cells>`, output buffer reused per block |
| S2 | `ship_open` | as S1 with `decode_block::<OpenCells>` (shipped Open kernel at one thread) |
| P1 | `C1_2391` | #2499 probe pipeline (fused front end), #2391 Open configuration |
| P2 | `C2_2483_hdr` | + #2483 header routing, Slot4 no-clear OutQ |
| P3 | `C3_2485_m3_ovl` | #2485 overlay u16 OutQ, Aos6 DirectP32, pow2 chase |
| P4 | `C4_2487_v7_smart` | #2487 NoClearSmart OutQ, Direct12 chase |
| P5 | `A2_stride_clamp_k8` | C4 + M2 Stride256Clamped8 chase |
| P6 | `A3b_u128_aos4` | C4 + M2 + M3 u128 Aos4 |
| P7 | `U6_unified_aos4_smart_L16` | M2 + M3 Aos4 + header routing + sandwich, NoClearSmart OutQ |
| P8 | `U9_ovl_clamped_aos6_L16` | U9 |
| P9 | `U10_ovl_clamped_aos4_L16` | U10 (the i9's `zmcd-u10` at T = 1) |

Wall is timed from before reading the file to the last byte hashed (the i9 harness also reads
the file whole for the probe arms; `ship_reader` reads the same in-memory buffer). Peak RSS is
the process's `VmHWM`.

## Corpora

`wikidata.bz2` (SHA-256 `82f65ace…c29915`, rebuilt from `bench-data` `a0692452` with
`bench/wikidata.py`), and the i9 panels' `text.bz2` and `runs.bz2` from
`bench/u9-u10-transfer` (`research/composition-probes/u9-u10-i9-transfer/corpora/`).

## Exactness (before timing)

Every arm on every corpus, SHA-256 of the full output: all 12 equal per corpus and equal to the
registered digests (`3f075e30…` wikidata 209,700,196 B; `d28ec633…` text; `6969ab7d…` runs).
`data/parity.txt`.

## Procedure

- Machine: this 4-vCPU KVM Xeon container (record `environment.txt`), baseline x86-64 build
  (no `target-cpu`), runtime kernel detection; each process pinned with `taskset -c 2`.
- Rounds: wikidata 7, text 7, runs 15. Each round runs every arm once as a separate process,
  in an order rotated by one each round. One untimed warm-up round first (discarded).
- Raw rows: `data/<corpus>.tsv` (round, position, arm, bytes, wall_ns, hash, vmhwm_kib).
- Deterministic counts: `valgrind --tool=callgrind` instruction counts (`Ir`) for S0, S2, P1, P9
  on `text.bz2` and on wikidata (all four, no cache simulation), recorded once.

## Analysis and decision rule (frozen)

- Per corpus and arm pair, the paired ratio per round (same round), median and a bootstrap 95%
  interval over rounds (10,000 resamples, seed 1).
- A cell is **VOID** if the A/A proxy fails: `ship_reader` vs `ship_cells` rounds whose ratio
  spread (max/min) exceeds 1.25 on that corpus. A VOID corpus contributes no attribution.
- Step attribution on wikidata: the total log gap `ln(U10/S0)` split into consecutive
  steps (S0→S1 reader, S1→S2 Cells→Open, S2→P1 probe front end and pipeline vs shipped Open,
  P1→P9 probe Open-kernel mechanisms). A step is **material** if its paired interval excludes
  1 and its median moves wall by at least 2%.
- Port recommendation: the smallest set of consecutive material steps covering at least 80%
  of the total log gap on wikidata, provided the same steps do not slow text by more than 2%
  (median) with an interval excluding 1. If no such set exists, record which step blocks it.
- RSS: report each step's VmHWM ratio; attribute the i9's 0.67x by the same steps.
- Budget: at most 90 minutes of machine time for timing and Callgrind together. Nothing is
  rerun to change a verdict; a VOID corpus is reported as VOID.
