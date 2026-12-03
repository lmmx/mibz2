# #2396 physical elapsed-wall transfer screen

Frozen prospectively, 3 December 2026. Question: does `P1_full_k8_s32_w8` retain its paid
end-to-end wall advantage over its own `C2_co12_s16_s8` on the physical i9-10900K at
representative concurrency? The historical CPU results remain CPU diagnostics. No physical
wall gain is claimed before this attempt returns. Class C1a diagnostic, not C6 adoption;
PERFORMANCE-POLICY §1–2 production gates remain separate. Budget: one attempt, expected
10–15 minutes including builds, generation, references and checks, hard cap 20 minutes.
No unchanged repeat or extra arm selection after results.

## Source and safety

Both arms link the same repaired source at `c70915b1bb9dd27d294d0d3f9f11f757908f8f00`.
The adapter's final ready commit supplies the executable recipe, not a different decoder.
The executable checks source equality for root `src`, `Cargo.toml`, `Cargo.lock`, `build.rs`,
`examples`, `research/fused-scan-mtf`, `research/parallel-bitstream-scan`, and
`research/composition-probes/packed-word-direct-slab-open` against that pin. It rejects
changed inputs. Rust 1.99.1, release opt-level 3/codegen-units 1, default x86-64 codegen,
no ambient Rust flags; exact toolchain and driver hash go into `meta.json`.

#2404's reviewed absolute capacity repair is included at this pin. This matters even though
#2396 and this adapter forbid unsafe: its ColumnDirect and fallback paths call the shared
AVX2 V2MaximalSink. The prior independent safety and 24-concurrency-parity readback is
`research/composition-probes/packed-word-transfer-review/REPORT.md` at the same source pin.
No unsafe or decoder changes are introduced. #2398 and its separate safety obstruction are
excluded. #2408 covers #2391/#2392, not this pair; do not duplicate an already pending #2396 run.

## Work and parity contract

Use `decode_seq` at 1 thread and `decode_parallel_vec(..., SafeF4)` at 4/8/12. Both arms
materialise an owned complete output Vec. A fresh process reads the compressed bytes before
timing, does one untimed full decode checked for length and SHA-256 against independent Python
libbzip2, drops it, then starts `Instant`, performs a fresh complete decode, consumes the output
with `black_box`, and drops the output before stopping the timer. Thus scanner, construction,
fallback, worker creation/join, allocations, output delivery and destruction are paid. Input I/O,
SHA-256 validation and process launch are excluded equally from the elapsed decode interval.
Every timed decoder checks its stream/block CRC and the adapter rechecks output length.
The warm-up/parity decode also warms the input; this is explicitly a warm-input screen.

Every sample is a fresh process, so `/proc/self/status` VmHWM is an independent high-water RSS
for that arm including compressed input and its parity/timed decodes. It is a resource diagnostic,
not a replacement for wall time. The third label `aa` executes exactly the same C2 control as
`base`; there is no third implementation. No throughput derived from CPU time enters scoring.

## Inputs and schedule

- Primaries: Wikidata x4 and pinned benchmark text, each at 1/4/8/12 threads. The grid covers
  the affected worker-scaling knee without duplicating #2408's independent architectures.
- Wikidata uses the existing `bench/text_knee.py::materialize_wikidata` path and pinned
  `bench/wikidata.json` windows. Compressed x4 SHA-256 must equal
  `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`;
  decoded length is 838,800,784 bytes. Its decoded SHA-256 in `inputs.json` reuses the
  archived `frontier/model/2026-12-02-wikidata-x4-10T-unpinned-i9-scmrd.jsonl` receipt;
  all other input hashes were materialised untimed from the pinned generators.
- Text and guards `records`, `random`, `runs`, `pattern`, `onebyte` come from frozen-source
  `ab gen <dir> 4`; pinned-text provenance is required. These preserve the normal guard panel.
- Additional `rle_dense_open`: #2396's deterministic `build_rle_dense_open_corpus(4_500_000)`.
  All six guards run at 1 and 8 threads. Generator source is frozen with the decoder pin;
  each compressed and independently decoded SHA-256/length must match the frozen
  `inputs.json` manifest before timing. It includes pinned v0.5.22 text (15,875,364 bytes,
  decoded SHA-256 `d28ec6335b295c0d30ce119b3a12d5979c6f14f61e2ee1cdb8fedf399b20d21a`).
- 12 paired rounds in all 20 cells, each with `base`, `cand`, `aa`. The six possible arm
  orders repeat twice, balancing order and position. Cells shuffle at fixed seed 2396.
  A 150 ms settle precedes each process, plus its parity warm-up. All threads unpinned;
  machine checks require i9-10900K, 10 physical cores/20 logical CPUs, full affinity,
  unlimited cgroup quota and clean tracked checkout. The existing workstation runner's
  global flock excludes competing automated benchmarks. Record `ab env --facts`.

## Frozen decision and validity

Reuse the existing reviewed `bench/mtf_fold.py::paired_ratio_ci`: geometric mean of paired
candidate/base elapsed ratios with a two-sided 95% t interval of log ratios. Report absolute
median milliseconds, ratios/intervals, and RSS ratios and KiB for every cell. No new test.
A complete matrix with exactly one row per corpus/thread/round/arm is required. Missing,
duplicate, nonpositive/nonfinite samples, byte/hash mismatch, subprocess failure, changed
source, wrong machine/toolchain or timeout yields VOID. Partial output remains archived.

Per-cell validity additionally requires every arm's IQR/median <= 20%. The A/A control is
invalid if its 95% interval excludes 1 and its geometric mean differs from 1 by more than 2%.
This 2% bound is a measurement-validity check, never a primary-harm allowance. An invalid
cell anywhere, including a guard, prevents TRANSFERS.

For a valid cell: HARM if candidate/base CI low > 1; WIN if CI high < 1; NEUTRAL otherwise.
Apply in order: VOID for the structural failures above; REGRESSES if any valid primary cell
is HARM; INCONCLUSIVE if any cell is invalid; TRANSFERS if at least one primary cell is WIN
and every primary/guard cell is valid with no primary HARM; otherwise NO-TRANSFER. There
is no auxiliary minimum gain and no requirement that all primary cells win. Secondary
losses and memory costs remain visible under PERFORMANCE-POLICY §2; diagnostic transfer
is never production acceptance, especially where a guard or memory limit fails.

TRANSFERS permits proposing a production port subject to all ordinary gates. REGRESSES
blocks porting on presumed benefit; identify the exact failing primary cell. NO-TRANSFER
establishes no gain. INCONCLUSIVE/VOID preserve the cause and exact input pin; choose a
bounded distinct remedy only where justified, never repeat automatically to chase a pass.
Readback verifies the archived bundle SHA-256, meta/source/driver/input pins, complete parity
and raw rows, then records every primary, guard and RSS result and the next engineering action.
Queueing is an asynchronous handoff, not completion of that obligation.
