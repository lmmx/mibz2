# rle1-inplace-shift: the in-place RLE1's up-shift

Investigation `decoder-composition--rle1-inplace-shift` (claude-code, 2 December 2026). Append-only log.

## Question

`src/rle.rs::unrle_in_place` (master `a27014bc`) undoes RLE1 in the inverse BWT's own output buffer. When the output ever gets ahead of the input (`shift > 0`: the largest prefix growth over the runs), it first moves `buf[first..n]` up by `shift` (`copy_within`), then compacts it forward. Does that extra pass cost measurable time on real blocks, and can an exact schedule avoid it without new memory?

## Arms (`src/main.rs`)

All arms share a scalar copy of `find_runs` (timed alone as `find`; production uses an AVX2 one, so `find` is common overhead, not the shipped cost). All keep the shipped 64 KiB CRC tiling.

- `ship`: `unrle_in_place` as written (less the >4 GiB branch).
- `oop`: unchanged when `shift == 0`; otherwise RLE1 undone out of place into `stage` and the buffers swapped. In the decoder `stage` is `s.ll`, which already holds the walk's previous buffer, so no new allocation in the steady state.
- `late`: in place, the up-shift starting only at the first run after which the output is ahead.
- `best`: `late`'s in-place prefix, then the fewer bytes moved of: shifting the rest (`late`), or copying the final prefix to `stage` and writing the rest out of place.
- `crconly` (diagnostic bound, not a decoder arm): the runs found and the output's CRC taken over the input's literal stretches and small fill buffers, moving nothing. `ship - crconly` bounds what any schedule that leaves the expansion to a later copy could remove from the worker.

## Inputs

- `wikidata.bz2` (SHA-256 `82f65ace…9915`, rebuilt by `bench/wikidata.py build` from the `bench-data` windows; `bzip2 -dc` stood in for the builder's `lbzip2` cross-check, and the SHA-256 matched).
- Guards made here, not committed (SHA-256 in `data/inputs.sha256`): `text` = the repository's tracked `docs/*.md`, `src/*.rs`, `frontier/*.md` concatenated at `a27014bc` (20.75 MB), `bzip2 -9`; `random` = 8 MB `/dev/urandom`; `runs` = 20 MB of seeded random byte runs (lengths 1..5000), `bzip2 -9`.
- A block's RLE1 input is recovered by canonically re-encoding its decoded bytes (runs of at most 255); every block is checked to round-trip through `mibz2::rle::unrle` and to match its stored CRC.

## Census (bytes moved by the extra up-shift only; the compaction copies are common to all arms)

| corpus | blocks | `shift > 0` | `ship` | `late` | `best` |
|---|---:|---:|---:|---:|---:|
| wikidata | 431 | 59 | 0.238 n | 0.170 n | 0.051 n |
| text | 23 | 16 | 0.657 n | 0.544 n | 0.099 n |
| random | 9 | 0 | 0 | 0 | 0 |
| runs | 1 | 1 (`shift > n`, staged) | — | — | — |

Wikidata blocks have a median of 7 runs: once any run is not neutral (count 1), the compaction moves nearly the whole rest of the block, in every arm.

## Exactness

`exact`: all 431 wikidata blocks and 33 guard blocks, every arm byte- and CRC-exact; 20,000 seeded synthetic run structures (lengths 0..3000, runs 4, 5, 0..300 and 255..265 long) exact in all four arms and refused by all four with an unfinished run appended; `crconly`'s CRC equals the stored CRC on every real block. 0 failures.

## Frozen before timing (2 December, ~17:10Z)

- Cell: this 4-vCPU Xeon @ 2.30 GHz VM, `taskset -c 2`, rustc 1.99.1, release + debuginfo, default target. `REPS = 11` rotating repeats; per repeat and arm, total ns over each corpus's blocks (`Instant` around the arm call only).
- Statistic: median over repeats of the per-repeat ratio arm/`ship` (paired by repeat).
- Rule 1 (local fix worth a production change): `best` (or `oop`) median ratio <= 0.97 on wikidata and on text, and <= 1.01 on random and runs. Otherwise no production change from this route.
- Rule 2 (deferred-expansion prize): report `(ship - crconly) / ship` on wikidata. If it is < 15% of `ship`, the move cost does not justify a delivery-path change and that route is recorded as not worth pursuing from this evidence.
- Budget: this one bench (plus one rerun only if the host is visibly contended, retained either way); no further variants unless Rule 1 passes.

## Run 1 (`data/bench_run1.tsv`, binary SHA-256 `67e7604c…`, loadavg 0.12-0.32): VOID as an instrument

The instrument cannot resolve the frozen 3% rule. On `random`, where no block has `shift > 0` and `ship`, `late` and `best` execute the same path, `best/ship` is 0.785 [0.603..1.010] and `oop/ship` 0.891: order and drift effects of about 20%. And the scalar `find` alone is 0.87 of `ship` on wikidata (production's `find_runs` is AVX2), so the schedule's own cost is a small remainder inside a noisy total; `crconly` even reads below `find`. No rule is judged on run 1; its rows are retained.

## Instrument v2, frozen before its data (2 December, ~17:20Z)

`bench2`: runs found outside the clock (the timed arm does only the moves, fills and CRC); per block, every arm in rotating order on a fresh copy with 4 KiB headroom (production's pooled buffers do not reallocate on wikidata), so drift falls on all arms alike. `REPS = 21`, `taskset -c 2`, same inputs. Rules 1 and 2 above are unchanged, judged on this run, with one addition: an arm/`ship` median on `random` outside [0.98, 1.02] (identical paths) voids the run as an instrument again, and the route is then recorded as unresolved rather than rerun a third time.

## Run v2 result (`data/bench2_run.tsv`, binary SHA-256 `c654f1f4…`, loadavg 0.16-0.29; `python3 data/summarize.py data/bench2_run.tsv`)

Median arm/`ship` ratio over 21 paired repeats (wins = repeats below 1):

| corpus (`ship` median) | `oop` | `late` | `best` | `crconly` |
|---|---:|---:|---:|---:|
| wikidata (11.43 ms) | 1.0608 (0/21) | 0.9936 (14/21) | 1.0441 (1/21) | 0.7596 (21/21) |
| text (1.85 ms) | 1.1038 (6/21) | 0.9857 (15/21) | 1.1024 (3/21) | 1.4261 (0/21) |
| random (0.30 ms) | 1.0573 (7/21) | 1.0097 (8/21) | 1.0048 (9/21) | 0.9913 (13/21) |
| runs (4.18 ms) | 0.8228 (21/21) | 1.2217 (1/21) | 0.8003 (21/21) | 1.6243 (1/21) |

Context (`data/decode_1t.tsv`, same cell): whole single-thread `mibz2::decode` is 505.3 ms on wikidata and 102.4 ms on text (median of 7).

**Instrument check:** `oop/ship` on `random` (identical paths; each block is one CRC of about 0.9 MB, 0.30 ms for the corpus) is 1.0573, outside the frozen [0.98, 1.02]. By the frozen addition this run is not a clean instrument either, and it is not rerun a third time.

**Rule 1: NOT MET (no gain supported).** No arm reaches <= 0.97 on wikidata in any reading: `late` 0.9936 is a tie, while `oop` (1.0608, 0/21) and `best` (1.0441, 1/21) are slower in nearly every repeat. Moving bytes out of place into `stage` costs more than the up-shift saves: the up-shift and the compaction both move bytes within a buffer the walk has just written, and `stage` is colder. On `text`, `oop` and `best` are also slower. They win only on `runs`, whose single 20 MB-output block grows past twice its length and takes the staged path, where nothing about the up-shift applies. This conclusion does not depend on the `random` instrument flag: the wikidata direction is consistent across repeats. No production change follows.

**Rule 2: met nominally, not worth a delivery change.** `(ship - crconly) / ship` on wikidata is 24% (0.7596), above the frozen 15%. In decoder terms that is 2.75 ms of 505 ms, **0.54% of a single-thread wikidata decode**, before the delivery copy pays for expanding the runs. On text, CRC over many short literal stretches and fills is 1.43x `ship`, so a deferred expansion loses there. The whole in-place RLE1 and CRC (`ship` without `find`) is 2.3% of the wikidata decode, and most of it is the CRC. The prior study of deferring RLE1 to the reader (`docs/journal/2026-11-24-algorithm-level/delivery/README.md` option 3b) put the CRC on the serial reader as well, and was dominated for that reason. This run prices the remaining variant (CRC kept on the worker, only the expansion deferred) at under 1% of the worker's decode. It is not worth a delivery-path change on this evidence.

## Disposition

Scoped STOP for `rle1-inplace-upshift-elision`: the up-shift costs an L2-hot memmove that an out-of-place or split schedule does not beat on wikidata or text, and the whole byte-moving share of in-place RLE1 is about 0.5% of a 1T wikidata decode on this VM. Scope: the four schedules here, this VM, these inputs; not i9 evidence. Not reopened by another schedule of the same moves; RLE1 work worth doing is the CRC (the larger share), which other investigations already cover (`word-crc-affine`, `rle1-crc-transfer-summary`).

After the runs, `cargo fmt` and one crate-level `allow(clippy::ptr_arg)` (the arms share one fn signature) were applied; no logic changed, so the committed binary hash differs from the measured `c654f1f4…`.
