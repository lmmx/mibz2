# The whole-block pool through a public reader

Investigation `decoder-composition--pool-lent-bzreader` (mechanism `pool-lent-bzreader-public`).
It serves strand 1 of the owner's 14 December 2026 campaign (`docs/journal/decisions.md`, #3350):
cross 6 GB/s on Wikidata through a genuine public production API, with distinct mechanisms from
the two failed whole-output pool adoptions (#3317, #3340), whose frozen verdicts stand.

## Why this mechanism

The research figure and the production figure come from different contracts:

| record | contract | Wikidata, 10 threads, i9 |
|---|---|---|
| #3296 `bench-pool-osf-vs-shipped` (VALID, PORT-WITH-DISPATCH) | the pool's blocks lent (`PL`) | ×4 6.36 GB/s, ×1 6.01 GB/s; `PL/SHL` 0.8445 [0.8316, 0.8577] ×4, 0.8051 ×1 |
| same | the shipped reader's blocks lent (`SHL`) | ×4 5.41 GB/s (155.0 ms) |
| 0.5.26 release scaling | `BzReader::parallel` through `Read::read` | ×1 4.69 GB/s |
| #3317, #3340 (BLOCK) | whole output: `decode_parallel` returns one `Vec` | about 2.4 GB/s either way |

#3340's readback found that under the whole-`Vec` contract, wall time is bound by producing 210 MB
of fresh output (91 ms whichever decoder runs), not by decoding. It named lent delivery through
`BzReader` as a distinct route, never a rerun. #3296 measured the pool lent, but only through a
research function (`pooled::decode_pooled_with`, a push callback). No public API could reach it.

This investigation builds that public reader and measures it under the same contracts the shipped
reader has.

## The candidate: `BzReader::parallel_in_memory(data, threads)`

On the research branch `research/pool-lent-bzreader` (src at 2e6aa481 and later):

- **Signature.** `impl<T: AsRef<[u8]> + Send + Sync + 'static> BzReader<io::Cursor<T>>`,
  `parallel_in_memory(data: T, threads)`. It is additive: nothing that exists changes.
- **Contract.** It gives the same bytes, and the same errors at the same place, as
  `BzReader::parallel(io::Cursor::new(data), threads)`, through `Read`, `BufRead` (`fill_buf` lends
  each block) and `read_to_end`.
- **Dispatch.** It runs the whole-block pool exactly where `parallel` would build the measured
  unpinned cell from ten threads asked, which is eight lazy workers and a scanner thread. The pool
  there has nine workers (`parallel::pool_workers`, the predicate #3317 wrote from #3296's
  evidence). Everywhere else it *is* `parallel`. That covers pinned runs, runs below ten threads,
  a CPU quota, missing kernels, a forced plan, and machines that are not the measured i9.
- **Pull mode.** The pool (`pooled::Lent`) owns its input through an `Arc` and is driven by the
  reader one block at a time. Its workers decode whole blocks ahead of the chain, as `pooled`'s
  push mode does. The reading thread follows the chain inside `fill_buf`. A lent block's buffer
  goes back to the workers when the next block is asked for. The memory bound is unchanged:
  results and free buffers stay within the window, four blocks a worker.
- **Fallback.** Anything the chain does not accept as it stands is handed over at the byte the
  pool reached. That includes malformed or truncated input, trailing bytes, a wrong level guess
  and an empty input. The hand-over target is `BzReader::parallel` on the whole input, past the
  bytes already delivered, so the rest and any error are production's own. Dropping the reader
  stops the workers and joins them.
- **Safety.** `src/pooled.rs` stays `#![forbid(unsafe_code)]`. No unsafe code is added anywhere,
  so B5 does not apply.
- **Tests** (`read::in_memory_tests`) force the pool with 1, 3 and 9 workers at 2 and 10 threads.
  Through `read` at four step sizes, `fill_buf` and `read_to_end`, every byte and every error
  matches `parallel` on whole, two-stream, mixed-level, trailing-garbage, trailing-header,
  truncated, cut-in-a-block, empty, header-only, empty-stream and four bit-flipped inputs. Further
  tests cover dropping the reader mid-stream and the off-cell identity.

## Arms (one child, `real/`, derived from `pool-osf-vs-shipped/real`)

All arms come from one binary built at the pin with **default features only**: the production
build, OSF on and no research feature (VOID otherwise).

| arm | timed path | output contract |
|---|---|---|
| `SH` | `BzReader::parallel(Cursor::new(data), T)` through `Read::read` into 256 KiB: **the shipped default** | every byte copied out, folded |
| `SHL` | the same reader, each block lent through `fill_buf` | every byte folded where the decoder holds it |
| `IM` | `BzReader::parallel_in_memory(data, T)` through `Read::read` into 256 KiB | as `SH` |
| `IML` | the same, each block lent through `fill_buf` | as `SHL` |
| `PL` | `pooled::decode_pooled_with(data, T, 9 or T−1, fold)`: the push-mode pool (reported only) | as `SHL` |

- **Matched contracts.** `IM` is measured against `SH` and `IML` against `SHL`. `IML/PL` reads what
  pull mode costs against #3296's push mode.
- **Matched timing boundary.** The input is in memory before the clock starts, in every arm. The
  clock covers the reader's construction, including the pool's candidate finder and the stream
  decoder's scanner and plan. It stops at the last delivered byte, after the reader is dropped.
  Output verification (SHA-256 of every byte) runs in two untimed passes, a record pass on `SH`
  and a check pass on the timed arm's own path. The timed fold must equal the check pass's. No
  real production cost is left outside the clock: decoding, delivery and the consumer's read of
  every byte are all inside it.
- **Matched core budget.** Every arm gets the same requested thread count. At ten threads and up,
  the stream decoder runs eight workers and a scanner, and the pool runs nine workers and the
  reading thread.
- **The dispatch ran as registered (VOID otherwise).** At 10 and 20 threads `IM` and `IML` must
  report the in-memory pool, and the pool's candidates must be exactly the block starts found by
  walking every stream's items, so no fallback was possible. At 4 threads they must report the
  stream decoder.

## Cells, rounds, budget

Cells are Wikidata ×4 at 10 threads (primary), ×1 at 10, ×4 at 20, ×1 at 20, ×4 at 4 (the A/A
control, where the dispatch does not run), and `text` at 10 and 20: the guard where the pool's
extra CPU on text is the known risk (#3317, #3340). The corpora are `corpora/wikidata.bz2` (×4 is
four copies, verified) and `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`
(sha256 `ef63d469…`). The run is 12 seeded interleaved rounds, with every arm once per cell per
round, a fresh process per child and unpinned threads. That is 420 children under a 3000 s
measurement cap, about 20 minutes at #3296's rate. It records wall time, process CPU, peak RSS,
package temperature, and memory-controller bytes where readable. The run is one attempt; a VOID
attempt is reported, not rerun silently.

## Decision rule (frozen before data)

All ratios are paired wall-time ratios with 95% intervals (`mtf_fold.paired_ratio_ci`).

1. **Advance per contract.** For each pair (`IM/SH`, `IML/SHL`), the candidate does **NOT
   ADVANCE** if the primary cell (×4 at 10 threads) is not faster beyond noise (upper end ≥ 1).
   Otherwise, PERFORMANCE-POLICY §2 rule 2's single definition (`bench/primary_tradeoff.assess`)
   is applied over every dispatched cell: Wikidata ×1 and ×4 at 10 and 20, and `text` at 10 and
   20. The pair **ADVANCES** if the status is `none` or `delegated` and no Wikidata cell is slower
   beyond noise. It is **OWNER-RESERVED** otherwise, which means Louis's decision, recorded in
   `needs_louis`.
2. **The objective, reported.** A cell "crosses 6 GB/s" for `IM` or `IML` if its median output
   rate (decoded bytes over median wall) is at least 6.0 GB/s. This is reported for every
   Wikidata cell. It is a fact about the run, not a gate.
3. **Flags, reported.** `RSS-WEIGH` is set if the candidate's median peak RSS is more than 1.10×
   the shipped reader's in any cell (§2 rule 4, weighed at adoption). `CONTROL-DIFFERS` is set if
   the 4-thread A/A cell, which runs identical code, differs beyond noise. The control drifts by
   chance about one time in twenty, so this flag is not a verdict. `IML/PL` and CPU ratios are
   reported.

**What a result means.** ADVANCE on `IML/SHL`, `IM/SH` or both opens a production claim. Its scope
is the public constructor (an additive API: the owner sees it in the claim before integration),
`pooled` compiled by default, CI's paired bench, an independent C6 review, and the release notes.
NOT ADVANCE records why the pool does not pay through a reader, and it is never rerun unchanged.
OWNER-RESERVED goes to Louis with the figures.

## Harness

- `physical.py`, `physical.sh`: derived from `pool-osf-vs-shipped` at 652a222d. The process,
  temperature, memory-controller and clock helpers are unchanged.
- `real/`: the child.
- `test_physical.py`: 9 scorer cases on synthetic rows.

A local smoke run on a 4-vCPU VM (2 rounds, smoke corpus) checks the harness end to end and is not
evidence; the dispatch cannot run there.

## Status

Registered, unqueued. Next: an independent exact-head review of the recipe and the src change
(`take-review`), then a ready tag and one queue row, then the readback against this frozen rule.
