# The whole-block pool with OSF against the shipped decoder

Investigation `decoder-composition--pool-osf-vs-shipped` (mechanism `pool-osf-vs-shipped-matched`).
Owner direction, 14 December 2026 (#3288, `docs/journal/decisions.md`): establish the production
route for the improved PSHL whole-block pool with OSF behind #3246's fully paid 6.42 GB/s, distinct
from the configuration STOPped in #2793, through a comparison against the shipped decoder with
matched corpus sizes, timing boundaries, core budgets and output contracts.

## Why this measurement, and why now

Every positive figure for the pool with OSF is relative to the stock pool, not to the decoder
that ships:

| record | comparison | Wikidata, 10 threads |
|---|---|---|
| `fully-paid-pool-x4` (8 Dec, #2793's successor framing) | v0.5.24 pool lent / v0.5.24 stream lent (`PSHL/SHL`) | 0.9645 [0.9616, 0.9675], ×4 |
| same | v0.5.24 pool lent / v0.5.24 shipped `Read` (`PSHL/SH`) | 0.9297 [0.9023, 0.9579], ×4 |
| `osf-production-port/composed` (#3246) | pool with OSF / stock pool (`OSF/S`) | 0.8582 [0.8457, 0.8708], ×4 |
| `osf-production-port/adopt` (#3269) | shipped `BzReader` with OSF / without | 0.963–0.969 at 8–12 threads, ×4 |
| `pooled-division-equal-cores-i9` (#2793, STOP) | `mibz2-pooled` / `mibz2` | 1.138 [1.132, 1.145], **×1** |

Since #3253, OSF is in the shipped default too, and it helps the stream decoder much less at 10
threads (about 3.5%) than the pool (about 14%). So the pool's advantage over what ships is
unknown. Chaining the ratios suggests about 0.86 on ×4 at 10 threads, but they come from
different runs, builds and decoder versions, and the ×1 STOP says corpus size matters.
Chained ratios are not evidence (frontier/CAPABILITIES.md: compare real combined execution).
This run measures it directly.

**Distinct from #2793.** #2793 measured `mibz2-pooled` (`pooled-division`, its 8 December decoder,
no OSF) through `ab` on Wikidata ×1 only. This measures the pool on today's decoder with OSF
compiled in, on ×4 and ×1, against the stream decoder built from the same source in the same
binary. #2793's verdict stands; its ×1 cells are covered here as a dispatch question, not re-scored.

## Arms (one child, `real/`, copied unchanged from `fully-paid-pool-x4/real` at d36ed797)

| arm | build | timed path | output contract |
|---|---|---|---|
| `SH` | pin | `BzReader::parallel(data, threads)` through `Read::read` into 256 KiB: **the shipped default** | every byte copied out, folded |
| `SHL` | pin | the same stream decoder, each block lent through `fill_buf` | every byte folded where the decoder holds it |
| `PL` | pin | `pooled::decode_pooled_with(data, threads, threads − 1, …)`: the whole-block pool | every byte folded where the pool holds it |
| `R24` | v0.5.24 | as `SH`, on the release users have now (reported only) | as `SH` |

- **The pin** is master after #3253 (`out-scratch-flat` default). The child builds it with
  `pooled-division` added and default features kept. The harness resolves features with
  `cargo tree --locked` and refuses to run unless both are on. So `SH`, `SHL` and `PL` are one
  binary decoding with the same kernels, OSF included.
- **Matched output contract:** `PL` against `SHL`. Both lend each decoded block to the same
  consumer (a wrapping 8-byte fold), and neither copies. `PL/SH` is the pool against what a
  `Read` user gets.
- **Matched timing boundary:** input already in memory, so I/O is outside the clock, as in every
  arm. The clock covers the whole decode, including the pool's discovery and the stream decoder's
  scanner and plan, and stops at the last delivered byte.
- **Matched core budget:** the same requested thread count, as a user passes it. The pool runs
  `threads − 1` workers plus the delivering caller; the stream decoder runs its own plan for
  `threads`, recorded per child (`threads`, `window`, `lazy`, `service`, `pipelined`). VOID if
  the plan differs between children of one cell.
- **Matched corpus sizes:** every arm decodes the same file in each cell.
- **The pool ran as the pool:** outside the clock, each `PL` child requires the pool finder's
  candidates to be exactly the block starts found by walking every stream's items. So the chain
  cannot have fallen back to the stream decoder (`fully-paid-pool-x4`'s proof, unchanged).
- **Exactness:** every child hashes an untimed record pass, and its arm's own path in an untimed
  check pass, against libbzip2's output (SHA-256). Its timed fold must equal the check pass's.

## Cells and grid

Corpora: Wikidata ×4, verified by the shared helper; and Wikidata ×1, its first quarter, checked to
be one of four identical copies and decoded by libbzip2. Cells, with the first primary:

| cell | why |
|---|---|
| ×4, 10 threads | #3246's primary cell |
| ×4, 4 threads | OSF's largest stream gain (0.8536) |
| ×4, 20 threads | oversubscription, where the pool's window matters (#3246) |
| ×1, 10 threads | #2793's STOP cell (size dispatch) |
| ×1, 4 threads | size dispatch at the low count |

- 12 rounds. Each round visits every cell in a seeded order (`random.Random(20261214 + round)`)
  and every arm once per cell in a seeded order: 240 children.
- A fresh process per child, timeout 180 s.
- Memory-controller bytes and clock around the timed decode only (as `fully-paid-pool-x4`).
- Measurement cap 3,000 s (expected about 25 minutes).
- One attempt; no unchanged rerun of a VALID result.

## Frozen decision rule (`physical.py score`; frozen 14 December 2026, before any data)

**VOID** on any of these:
- an incomplete grid, or a failed or timed-out child;
- output different from libbzip2;
- an invalid wall;
- a pool child whose timed path is not `threads − 1` pool workers, or whose candidates are not the blocks;
- a wrong copy-out count for the arm;
- a child from the wrong build, or a pin child without OSF and `pooled-division`;
- differing plans within one build and cell;
- arms disagreeing on a corpus's block count;
- unreadable package temperature;
- an arm whose median package temperature in a cell differs from `SHL`'s by more than 5 C.

**Per cell:** `PL/SHL`, the paired ratio of walls with its 95% interval: **POOL-FASTER** if wholly
below 1, **POOL-SLOWER** if wholly above, else **POOL-UNRESOLVED**.

**Production route** (`decide`), from `PL/SHL`'s interval `[lo, hi]` on the primary cell:
- **NO-PORT** if `hi ≥ 1`: the pool is not faster than the shipped decoder beyond noise, where it
  was built to win. This is the evidence-based reason not to ship it, recorded with its scope.
- **PORT-WITH-DISPATCH(threads)** if `hi < 1` and ×4 at 4 or 20 threads is POOL-SLOWER, and
  **PORT-WITH-DISPATCH(size)** if some ×1 cell is; **(threads,size)** for both. A production
  port is justified within a dispatch scope: thread count, input size or both are observed call
  inputs, so this is §2's fair adaptive dispatch. The dispatch is fitted to measured cost and
  registered before the port's own adoption run.
- **PORT** if `hi < 1` and no cell is POOL-SLOWER.
- There is no minimum effect: a primary gain beyond noise needs none (PERFORMANCE-POLICY §2b). A
  small gain is reported as measured, and the port's integrating author weighs it under §2
  against the port's cost (B5, C6).
- A PORT verdict carries **+RSS-WEIGH** when the pool's median peak RSS on the primary cell is
  above 1.10× `SHL`'s. The port's own adoption must then weigh it under §2 rule 4.

**Reported, never a verdict:** per cell and arm, the median, range and throughput; CPU, peak RSS,
clock and DRAM bytes per decode. Paired ratios and millisecond and DRAM differences for `PL/SHL`,
`PL/SH`, `SH/SHL` (lending's value on today's decoder), `SH/R24` (what 0.5.25 gives a `Read` user
over 0.5.24) and `PL/R24`.

**Prediction (not part of the rule):** `PL/SHL` near 0.86 on ×4 at 10 threads, from the chained
ratios above; ×1 unknown.

## What each verdict leads to

- **PORT / PORT-WITH-DISPATCH:** open a production claim to port the pool behind the shipped API.
  It owns `src/pooled.rs`'s threading, a public entry (`decode_parallel` and `BzReader::parallel`
  are the candidates), B5 for any new `unsafe`, and a C6 adoption registration against the
  shipped decoder. Where #3246 justifies it, thread-dependent window tuning goes in that claim.
- **NO-PORT:** a scoped dead-ends row, plus the owner-visible reason in the delta.
  The pool's components already shipped (OSF, #3253) remain shipped.

**Amendment before data (14 December 2026, review 6323299956, instance d73c413dda7f0dff):** the
registered draft at 24c4c616 had a 0.95 port bound (MARGINAL between 0.95 and 1) and marked a ×4
loss at 4 or 20 threads MARGINAL. Both are removed. The bound was a locally invented minimum
effect deciding production, which §2b forbids, and a thread-count loss scopes the route by
dispatch instead of withholding it. No harness, arm, cell or VOID condition changed.

## Cloud screen (14 December, before registration review; not evidence)

A 4-vCPU session VM, the pin's child as built here, the real Wikidata ×4 (SHA-verified by the shared
helper) and its ×1 slice (209,700,196 decoded bytes, libbzip2-checked). Three rounds at 4 threads, no
perf, no pinning. It checks the harness's corpus path and the child's arms on the real corpus; it
decides nothing. Median walls (ms):

| corpus | `SH` | `SHL` | `PL` |
|---|---|---|---|
| ×4 | 548.8 | 554.9 | 443.0 |
| ×1 | 145.6 | 160.9 | 131.6 |

The rounds are noisy (`PL` ×4 ranged 408.6 to 524.4). The direction agrees with the chained
estimate, and nothing here moves the frozen rule.

## Running it

Workstation: `just bench-pool-osf-vs-shipped` (physical.sh) at the ready pin. Local smoke
(harness check only; no physical verdict):
`python3 research/composition-probes/pool-osf-vs-shipped/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/pool-osf-vs-shipped/test_physical.py`.
