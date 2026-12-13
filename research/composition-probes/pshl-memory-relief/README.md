# PSHL memory relief: incremental block discovery and a halved window in the fully paid pool

Investigation `decoder-composition--pshl-memory-relief`. Registered 13 December 2026, **before any
timing**, under the owner's swarm preference (run 20261213T142533Z-574978): carry the recovery
campaigns' constructive gains into fully paid physical i9 decoder improvements against the
strongest fully paid PSHL comparator, including whether reduced worker scratch plus incremental
block discovery jointly relieve PSHL's memory costs. Comparative development only: no
production path, adoption or release gate changes.

## Question

The whole-block pool (`src/pooled.rs`, "PSHL" when built from the shipped decoder) is the best
fully paid architecture on the primary workload: 151.92 ms against the stream decoder's 157.53 ms
on Wikidata ×4 (0.9645 [0.9616, 0.9675], [fully-paid-pool-x4](../fully-paid-pool-x4/README.md)),
but it moves about **1.1 GB more DRAM** a decode. Two of its memory costs are structural:

1. **Up-front discovery.** Before any block is decoded, the finder reads the whole compressed
   input on every worker (47.4 MiB at ×4), and each block's bytes are read again, cold, when a
   worker decodes it.
2. **The window.** A worker may start any candidate up to `4W` past the block being delivered
   (36 at nine workers), so up to 36 finished ~0.9 MiB blocks and their recycled buffers wait for
   ordered delivery.

Does replacing (1) with incremental, stripe-by-stripe discovery (the `CP1_r1` construction of
[simd-cert-adaptive-two-lane-entropy](../simd-cert-adaptive-two-lane-entropy/README.md), #3198:
256 KiB stripes scanned only as decoding needs them) and halving (2) to `2W` reduce the fully
real pool's DRAM traffic and peak RSS **without giving up wall time**, and how much does each
lever contribute when measured together and apart?

**What is new against prior evidence.** The window alone was measured only in the partially
idealised cell, with construction and codes and order supplied
([pool-admission-window](../pool-admission-window/README.md): window 18 against 36, 0.975
[0.930, 1.022], −0.83 GB, unresolved; [pool-contention-combined](../pool-contention-combined/readback.md):
the default excess is eviction plus write-allocate streaming). Neither lever has been measured in
the **fully real** cell, and incremental discovery has never run on the i9. `CP1_r1`'s VM result
(0.968–0.979× the shipped pool at 1–3 workers, a tie at 8, −3.3 to −12.9 MiB peak RSS) is a
2-vCPU diagnostic, not i9 evidence. This is not an unchanged repeat of a scoped negative.

**Scope boundaries.** Reduced per-worker scratch (CompactFlat, the shared-arena paged tour,
`SLF_Pool`, `OT2_U16_OSF`) is the live investigation `decoder-composition--pshl-flat-tour-i9`;
it is not duplicated here. The child below takes any pool function, so the winner of that
investigation composes with this one's winner in a later, separately frozen run. `CP1_r1`'s runt
coalescing, header pre-certification and AVX2 finder are not ported: the stock finder runs in
both discovery modes, so discovery *order* is the only difference.

## Mechanism (src/pooled_inc.rs, research only, `pooled-division` feature)

`decode_pooled_levers(data, threads, workers, Levers { window, incremental }, sink)`, `#![forbid(unsafe_code)]`, no new unsafe and no B5 surface.

- The probe range `(0, last_probe]` is cut into stripes; `find_blocks(data, from, to)` probes
  `(from, to]`, exactly as `block_magics`'s thread stripes, so the candidates are exactly the
  stock finder's. Up-front mode: one stripe a worker, all scanned before any decode (the stock
  order). Incremental mode: 256 KiB stripes; a worker scans the next stripe when no published
  candidate lies within the window, or (bounded lookahead) while the window holds it back and
  fewer than two windows of candidates are known, or while the chain waits for a stripe.
- Finished stripes are published strictly in order, so the candidate list is always an exact
  ascending prefix; the chain looks a candidate up only once the stripe owning its probe offset is
  published. Levels are carried from stream headers in publication order, as the stock pool does.
- Window, buffer recycling (LIFO, at most one buffer a window slot), the chain, CRC checks and the
  fallback (anything the chain does not accept hands the whole input to `decode_parallel`) are the
  stock pool's.

Exactness (`cargo test --features pooled-division --lib pooled_inc`): every lever, stripes of 4
bytes (one stripe per probe), 256 B, 4 KiB and 256 KiB, one to four workers, two streams at
levels 1 and 9, false magics every 97th bit: production's bytes without fallback; truncated and
bit-flipped inputs, empty, header-only and trailing-garbage inputs: production's result, bytes
or error, on every lever.

## Arms

One executable (`real/`, `--locked --release`, fat LTO, the pin's root crate with only
`pooled-division`), a fresh process per child, every delivered byte folded by the same consumer,
nothing copied out. `W = threads − 1` workers beside the calling thread for every pool arm.

| arm | path | discovery | window |
|---|---|---|---|
| `SHL` | stream decoder, lent through `fill_buf` (context) | serial scanner | production's |
| `PSHL` | stock pool, `pooled::decode_pooled_with_reuse(affinity = false)` (**comparator**) | up front | `4W` |
| `PL4` | `pooled_inc`, both levers off (the factorial origin) | up front | `4W` |
| `PW2` | `pooled_inc` | up front | `2W` |
| `PI4` | `pooled_inc` | incremental | `4W` |
| `PI2` | `pooled_inc` (**candidate**) | incremental | `2W` |

Cells, in registered order: Wikidata ×4 at 10 requested threads (**primary**), Wikidata ×4 at 6
threads (**worker scaling**), and the guards text, records and random at 10 threads (corpora and
SHA-256 as `bench-pool-direct-placement-i9`).

## Frozen contract

i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`, clean checkout at the
ready pin; each corpus checked against libbzip2 (`bz2`, exact size and SHA-256; Wikidata ×4 to
838,800,784 bytes). Per child: the timed decode first (after reading the input whole), then an
untimed hashed record pass on the stream decoder and an untimed hashed check pass on the arm's own
path whose fold must equal the timed fold (a record pass run first left ~10 MiB of
process-to-process variation in retained memory on the VM, hiding the timed decode's own peak); outside the clock, every block start found by walking the streams' items must be a finder
candidate. Memory-controller bytes (`uncore_imc/data_reads`, `data_writes`, idle-corrected by a
0.25 s idle reading just before each child) and system-wide cycles and reference cycles around the
timed decode only; process CPU (user + system) from the child's rusage; peak RSS of the timed
decode itself (`VmHWM` read right after it, reset through `/proc/self/clear_refs` just before it;
the child's whole rusage peak and the resident size at the reset are reported beside it). 12 complete
paired rounds; within each round and cell, arm order from `random.Random(20261213 + 1000·round +
cell)`; per-child timeout 180 s. **One attempt; measurement cap 2,700 s.** Budget: one ready tag,
about 35 minutes of workstation time.

## Frozen decision rule (`physical.py score`)

**VOID** on an incomplete grid, a failed or timed-out child, output different from libbzip2, an
invalid wall, a child whose timed peak RSS was not isolated, a pool arm that fell back to the stream decoder, ran a window other than its
registered multiple of `W` or whose timed path is not `W` pool workers, differing stream plans
within a cell, arms disagreeing on a corpus's block count, an unreadable package temperature, or
an arm whose median package temperature in a cell differs from `PSHL`'s by more than 5 °C.

**Primary verdict** (Wikidata ×4 at 10 threads), `PI2` against `PSHL`: wall as a paired ratio with
its 95% interval, DRAM as a paired difference with its 95% interval, peak RSS as a paired ratio.
"Less memory" means the DRAM interval is wholly below 0 **or** the RSS interval wholly below 1
(should the memory-controller counters be unavailable, peak RSS alone, and the outcome reads
`DRAM n/a`).

- **RELIEF-FASTER**: wall interval wholly below 1, and less memory;
- **RELIEF**: wall upper bound at most 1.01 (non-inferior within 1%), and less memory;
- **SLOWER**: wall interval wholly above 1 (and not RELIEF);
- **TRADE**: less memory but neither of the above;
- **NO-RELIEF**: otherwise.

**Scaling verdict:** the same rule at 6 threads. **Guards:** each guard's median paired wall
ratio `PI2/PSHL` at most 1.03 (`GUARDS-PASS`), else `GUARDS-FAIL`, which bars advancing the
candidate whatever the primary verdict. **Origin check:** `PL4/PSHL`'s wall interval inside
[0.99, 1.01] (`REPRODUCES`), else `DIFFERS`, in which case the factorial ratios below describe the
levers module only and the primary verdict still compares with `PSHL` directly.

**Reported, never a verdict, never summed:** each arm's medians (wall, CPU, peak RSS, DRAM, clock,
lookahead scans); the factorial ratios `PW2/PL4`, `PI4/PL4`, `PI2/PL4` and the wall interaction
`(PI2/PL4) / ((PW2/PL4)·(PI4/PL4))` in every cell; every arm against `PSHL`; `SHL` for context.

**What follows from the verdict.** RELIEF-FASTER or RELIEF with GUARDS-PASS at both thread counts:
the levers advance toward a production candidate for the pool (`pooled.rs` taking the winning
discovery order and window), composed with the Flat/Tour investigation's winner in a separately
frozen fully paid run, and only then a C6 transfer confirmation. TRADE, NO-RELIEF or SLOWER: a
scoped result for the lever(s) the factorial shows responsible; no unchanged repeat.

## Running it

Workstation: `just submit bench-pshl-memory-relief` at the ready pin (`physical.sh`; one bundle
under `target/pshl-memory-relief/`). Local smoke:
`python3 research/composition-probes/pshl-memory-relief/physical.py run DIR --smoke`.
Scorer tests: `python3 -m pytest research/composition-probes/pshl-memory-relief/test_physical.py`.

## VM diagnostic before the run (not evidence)

`vm_screen.tsv`: the child on a 4-vCPU cloud VM, Wikidata ×4, 4 requested threads, 3 rounds. Every
arm byte-exact on all 1,724 blocks with no fallback (incremental arms: 181 stripes). Two harness
defects were found and fixed here before any i9 data: the child's rusage peak spanned the untimed
record pass (31 MiB for every arm in the smoke run), and a record pass run before the timed
decode left 104–114 MiB resident from process to process. With the timed decode first and
`VmHWM` reset before it, the resident size before it is a constant 47.5 MiB (the input) and timed
peaks repeat within 0.6 MiB. Indicatively, the 2W arms peak about 5 MiB lower than PSHL at three
workers while running slower on this VM; the i9 rule decides.

## i9 result (readback, 13 December 2026)

**VALID. Primary (Wikidata ×4, 10 threads): TRADE. Scaling (6 threads): SLOWER. Guards: PASS. Origin: DIFFERS.**
One attempt at the ready pin `fdf19612`, 15:20:26–15:31:07Z, exit 0 (receipts
`receipts/bench-pshl-memory-relief/20261213T152026Z-fdf19612af85/`). The bundle
`pshl-memory-relief/run-20261213T152030Z.tar.gz` (evidence commit `8b21db6e`) matches its receipt's
SHA-256 `6f77141b…a9569d`. The frozen `physical.py score` at the pin reproduces `outcome.txt` and
`score.json` byte for byte ([results/i9/](results/i9/)). No rerun.

Medians, Wikidata ×4 at 10 threads (paired ratios and differences with 95% intervals from
`score.json`; DRAM is memory-controller bytes per decode):

| Arm | Wall ms | Peak RSS MiB | DRAM GB | Against `PSHL`: wall / RSS / ΔDRAM |
|---|---:|---:|---:|---|
| `SHL` (stream) | 160.79 | 103.3 | 1.69 | 1.020 / 1.073 / −1.25 GB |
| `PSHL` (stock pool) | 158.20 | 97.0 | 2.90 | — |
| `PL4` (module, levers off) | 156.00 | 96.7 | 2.74 | 0.980 [0.960, 1.000] / 0.995 / −0.23 [−0.52, +0.06] |
| `PW2` (2W window) | 165.72 | 81.6 | 2.65 | 1.058 [1.038, 1.078] / 0.842 / −0.16 [−0.32, −0.01] |
| `PI4` (incremental discovery) | 155.89 | 96.1 | 2.80 | 0.986 [0.964, 1.008] / 0.990 / −0.18 [−0.47, +0.12] |
| `PI2` (both, candidate) | 161.38 | 81.5 | 2.54 | 1.025 [0.987, 1.064] / 0.842 / −0.39 [−0.67, −0.11] |

At 6 threads `PI2/PSHL` is 1.0255 [1.0196, 1.0314] (SLOWER), RSS 0.897, DRAM −0.14 [−0.25, −0.04] GB.
Guards at 10 threads (`PI2/PSHL` median wall): text 0.910, records 0.944, random 1.022, all within 1.03.

**What the factorial attributes, read on the levers module (`PL4`), never summed.**
- **The 2W window buys the peak-RSS relief and pays the wall.** `PW2/PL4` is 1.080 [1.054, 1.106] at
  10 threads and 1.040 at 6, with peak RSS 0.846. Halving the look-ahead removes about 15 MiB of
  resident decoded blocks and costs workers stalls.
- **Incremental discovery alone is wall-neutral and memory-neutral.** `PI4/PL4` is 1.006
  [0.995, 1.017] in wall, 0.995 in RSS and +0.05 [−0.04, +0.14] GB in DRAM. The up-front whole-input
  scan is not where PSHL's peak memory or its extra DRAM lives.
- **The two interact.** The wall interaction is 0.963: with incremental discovery the window costs
  4.6% (`PI2/PL4` 1.046) instead of 8.0%. DRAM falls only when both are on (`PI2−PL4` −0.16
  [−0.25, −0.08] GB, where each lever alone is +0.05 and +0.06). Even so, `PI2` removes about 0.39 of
  the 1.25 GB a decode that `PSHL` moves beyond the stream decoder.
- **Origin DIFFERS** (`PL4/PSHL` 0.980, interval touching 1.000), so these ratios describe the
  levers module, and the verdicts compare `PI2` with `PSHL` directly, as frozen.

**What follows (frozen rule): TRADE and SLOWER make this a scoped result.** The levers do not advance
toward `pooled.rs`, and no composition is licensed by this rule. The responsible lever is the 2W window
(wall), and incremental discovery is neutral. Do not repeat this grid unchanged. Answer to the preference's
joint question, as far as this run goes: reduced look-ahead plus incremental discovery do jointly
reduce PSHL's peak RSS (−16%) and DRAM (−0.39 GB), but not for free in wall time. The 10-thread cost
is unresolved and the 6-thread cost is resolved at about 2.5%. Reduced *worker scratch*, which this run did not
vary, is the separate `pshl-flat-tour-i9` question. There `OSF` cut DRAM 9.7% at 0.856× wall. These
are different runs against different PSHL baselines, and they are not to be added.
