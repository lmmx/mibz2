# The whole-block pool against the shipped `decode_parallel`, on one contract

Investigation `decoder-composition--pool-vs-shipped-decode-parallel` (mechanism
`pool-dispatch-decode-parallel`). Registered 14 December 2026, **before any physical timing**, under
the owner's research-to-production direction of the same day (#3288, `docs/journal/decisions.md`):
threads (b) and (c), a direct benchmark of the improved pool, with OSF, against the current shipped
decoder at matched corpus sizes, timing boundaries, core budgets and output contracts. Research only:
nothing here changes a production default, adoption or release gate.

## Why this comparison, and why now

Every physical pool result so far compares the pool with **itself** or with a streaming path under a
different contract:

- `pshl-flat-tour-i9` (#3213) and OSF's composed run (#3246) measured OSF **inside the pool against
  the pool**: 130.69 against 152.67 ms on Wikidata ×4 at 10 threads (0.8582×, 6.42 GB/s).
- The compact flat run (#3249, pin 35f2ffb7, before OSF was default) measured the pool and the stream
  decoder in one grid, but each delivering blocks by reference (`fill_buf`), not the shipped
  whole-input API: pool 151.89 ms, stream 157.71 ms (0.963×), with the pool moving 2.52 against
  1.37 GB of memory-controller traffic a decode.
- `fully-paid-pool-x4` (#2788) put v0.5.24's lent pool at 0.9297× the shipped `Read` default.
- #2793's STOP (`pooled-division-equal-cores-i9`) measured the older equal-core pool on Wikidata
  **×1** against the shipped plan: 1.138× slower at 10 threads. That configuration is superseded,
  but its input size is a real question for any production route.

Since #3253, OSF is in the **default** decoder, so it now speeds up both sides. In OSF's C6 adoption
run the stream decoder gained only 3–4% at 8–12 threads (and 14.6% at 4), against the pool's 14% at
10. The gap between the pool and the shipped path is therefore likely to have grown, but nobody has
measured it on one contract.

The production question is narrow. The shipped API `decode_parallel(data: &[u8], threads) ->
Vec<u8>` already holds the whole input, which is the pool's one precondition. `decode_pooled` has
exactly that signature and contract (`src/pooled.rs`: "exactly `decode_parallel(data, threads)`'s"):
`#![forbid(unsafe_code)]`, and on anything its chain does not accept it hands the input to
`decode_parallel`, so its errors and bytes are production's. A pool dispatched inside
`decode_parallel`, by input size if necessary, is a production route that needs no new API. This
run decides whether that route is worth porting, and at which input sizes.

## Frozen contract (physical, before data)

Recipe `bench-pool-vs-shipped-i9` (`physical.sh`, `physical.py`). i9-10900K, the baseline codegen
environment, Rust 1.99.1, `--locked --release`, a clean checkout at the ready pin. The child runner,
memory-controller accounting and VOID checks are the compact flat comparison's
(`research/composition-probes/compact-flat-production-port`, itself the fully paid pool comparison's),
with its arms replaced (`real/src/main.rs`). A fresh process per child runs an untimed hashed record
pass (`R`), resets `VmHWM` (`/proc/self/clear_refs` 5), then the timed decode, then an untimed
hashed check pass on the timed arm's own path. Memory-controller bytes and system-wide cycles are
read around the timed decode only.

**One contract for both timed arms.** The compressed file is in memory as one `&'static [u8]`.
The clock covers the API call with `threads` requested, the returned `Vec<u8>` (both APIs reserve
`4 × len`), one fold over every output byte, and the vector's drop.

- `DP`: `mibz2::decode_parallel(data, threads)`, the shipped API.
- `PV`: `mibz2::pooled::decode_pooled(data, threads)`, the pool (`threads − 1` workers and the
  calling thread verifying the chain and appending).
- `R` (reported only): the stream decoder read through `Read::read` into a 256 KiB buffer.

**Core budget.** Both arms are given the same `threads`, the one parameter a caller passes. The
pool spends it as `threads − 1` workers plus the delivering thread. `decode_parallel` spends it as
`StreamDecoder::new` plans it (workers and scanner), plus its feeder thread, which only copies 4 MiB
chunks. Matching the public parameter is the production-relevant budget, and it is stated rather
than hidden.

Two builds of one child source: the pin with `pooled-division` (the pool is compiled only there),
and v0.5.24 (a62c6de6, extracted unmodified) with `pooled-division`, for the released
`decode_parallel`.

| arm | build | corpus | path, threads |
|---|---|---|---|
| `PV10`, `DP10` | pin | Wikidata ×4 | pool / `decode_parallel`, 10 |
| `PV4`, `DP4` | pin | Wikidata ×4 | the same, 4 |
| `PV20`, `DP20` | pin | Wikidata ×4 | the same, 20 |
| `PV10-x1`, `DP10-x1` | pin | Wikidata ×1 | the same, 10 |
| `PV4-x1`, `DP4-x1` | pin | Wikidata ×1 | the same, 4 |
| `PV10-g`, `DP10-g` | pin | guard `g` in text, runs, records | the same, 10 |
| `SDP10` | v0.5.24 | Wikidata ×4 | `decode_parallel`, 10 (reported) |
| `R10` | pin | Wikidata ×4 | `Read` into 256 KiB, 10 (reported) |

Wikidata ×4 is `bench/ideal_screen.py`'s verified corpus (47,419,732 B, 838,800,784 B decoded).
Wikidata ×1 is its first quarter, the bench corpus itself (11,854,933 B, SHA-256 `82f65ace…`,
209,700,196 B decoded), checked before use. Guards:
`research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` (ef63d469…),
`.../runs.bz2` (24141e11…), `research/pooled-division/corpora/records.bz2` (616e54bd…).
12 complete paired rounds, every arm once per round, arm order from
`random.Random(20261213 + round)` (the harness's inherited seed), per-child timeout 180 s, one
attempt.

**VOID** (no verdict, no rerun of the same pin without a recorded cause): an incomplete grid; any
child failing, timing out or delivering bytes whose SHA-256 or count differs from libbzip2's; a pool
arm on either Wikidata corpus whose finder candidates are not exactly the block starts (so its chain
could have fallen back to `decode_parallel`); a timed path other than the arm's; differing decoder
plans within one build and thread count; arms disagreeing on a corpus's block count; the two
children being the same binary; memory-controller counters or package temperature unavailable; any
arm's median package temperature more than 5 °C from `DP10`'s.

## Frozen decision rule (`physical.py score`)

Wall ratios are paired geometric means with 95% t-intervals over the 12 rounds
(`bench/mtf_fold.paired_ratio_ci`), candidate `PV` over control `DP`. The classes are
PERFORMANCE-POLICY §2's: Wikidata and text primary; runs and records secondary.

- **STOP** if any of: the primary `PV10/DP10` interval lies wholly above 1; `PV4/DP4` or
  `PV20/DP20` lies wholly above 1; the text guard lies wholly above 1; a secondary guard's point
  exceeds 1.10 with its interval wholly above 1.
- **ADVANCE** if not STOP, the primary `PV10/DP10` interval lies wholly below 1, and each secondary
  guard's point is at most 1.05.
- **UNRESOLVED** otherwise.

**Peak resident set is weighed, not gated** (owner direction, 14 December 2026: throughput takes
precedence over modest peak-RSS increases; RSS is a resource cost to weigh, the 10% line a trigger
for reporting). The outcome reports the primary pair's timed peak ratio, its absolute change in MiB
and whether §2 rule 4 accepts it by rule. A growth that is not accepted by rule is assessed, with
its absolute cost and allocation scaling, in the C6 registration that an ADVANCE opens. It is never
this run's STOP. Both arms build the same `4 × len` output vector, so the ratio isolates the
pool's worker scratch.

**Input-size readout** (frozen, reported with the verdict; it scopes the production port, never the
verdict): **ALL-SIZES** if neither Wikidata ×1 pair (`PV10-x1/DP10-x1`, `PV4-x1/DP4-x1`) lies
wholly above 1; otherwise **ABOVE-X1**. Under PERFORMANCE-POLICY §2 ("adaptive dispatch is fair")
an ABOVE-X1 port must dispatch on an observed input property such as compressed length or block
count, with its threshold fitted on data other than this run's guards and registered before its own
adoption run.

**Reported, never part of the verdict:** every arm's median, range, throughput, process CPU (a cost
to weigh under §2d, not a veto), timed and process peak resident set, effective clock, package
temperature and memory-controller bytes; `PV10/SDP10` (the pool against the released decoder),
`DP10/SDP10` (master's shipped path against the release) and `DP10/R10` (the whole-output contract
against streaming reads). Memory-controller traffic is reported, not gated: the pool's extra traffic
is a known, measured property (+1.15 GB a decode at 35f2ffb7), §2 gates wall time and peak resident
set, and the 20-thread cell measures the contention it causes where it binds.

## Where the result returns

- **ADVANCE:** a production-port claim for `decode_parallel` dispatching to the pool (at the scope
  the size readout sets), with the pool promoted out of `pooled-division` under ordinary review,
  then a C6 adoption registration against the shipped decoder on the policy's corpora and thread
  counts (including the CI paired bench). The whole-output first-touch candidate 0a276e1a
  (`decoder-composition--whole-output-first-touch-production`) changes `decode_parallel`'s output
  vector, and `decode_pooled` builds the same vector, so the port composes with it rather than
  competing.
- **STOP:** a scoped `dead-ends.tsv` row naming this contract, pin and the failing cell. The pool
  stays research code. A distinct rescue would have to remove the specific cost that failed.
- **UNRESOLVED:** recorded as such, with no repeat of this recipe at the same pin.

**Budget:** one attempt, `expect=15m`, cap 40 minutes (`MEASUREMENT_CAP_S` 2,400 s of measurement
plus two release builds). 18 arms × 12 rounds = 216 children.

## Running it

Workstation: `just submit bench-pool-vs-shipped-i9` at the ready pin. Score offline:
`python3 research/composition-probes/pool-vs-shipped-decode-parallel/physical.py score DIR`.
Cloud smoke (harness check, no physical verdict):
`python3 research/composition-probes/pool-vs-shipped-decode-parallel/physical.py run DIR --smoke`.
