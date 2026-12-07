# rle1-crc-piece-summary: an RLE1/CRC delivery that carries only what the consumer lacks

Investigation `decoder-composition--rle1-crc-piece-summary` (claude-code, 7 December 2026). Append-only log.
Lead 7, strand 1 of `frontier/claims/decoder-composition.toml` (delivery-first ideal parts).

## Question

The renewed five-factor screen recorded the RLE1/CRC oracle's room as *unresolved*: its
delivery replays each block's final bytes from a ~200 MiB store (R −0.022 [−0.042, −0.002],
LLC load misses 2.7 M → 10.0 M with R ideal;
`docs/journal/2026-11-24-algorithm-level/ideal-parts/reviews/2026-12-02-renewal-s5-raw-control-review.md`).
That store re-delivers bytes the walk has already emitted. The consumer only lacks
(a) where the RLE1 runs are and (b) the block CRC. Does a delivery carrying just those expose
RLE1/CRC room that the replay hid?

## The delivery (what the consumer is given, and what it still does)

Recorded per block by the oracle during the untimed Record pass:

- the run table `find_runs` would produce on the walk's emitted (inverted) bytes: one
  `(position u32, byte u8, extra u8)` per RLE1 run, in order (`src/rle.rs` `Run`);
- the CRC-32 the oracle computed from the block's decoded output (never the header value).

In Replay the decoder still runs scan, MTF/RLE2, construction and the walk in full, so the
emitted bytes are the real ones in the real buffer. The consumer then expands RLE1 from the
supplied table (no run scan), writing the same final bytes into the same output buffer as the
real path. The CRC mismatch check stays: the supplied CRC is compared with the block header's
and a mismatch is a `BlockCrc` error.

## Arms (one process per arm, same Record pass for all)

- `real`: shipped RLE1 (AVX2 run scan, in-place expansion with the CRC fused on 64 KiB tiles).
- `bytes`: the existing R oracle: final bytes copied from the ~200 MiB store.
- `sumC`: summary delivery, supplied CRC: run scan and CRC fold both skipped.
- `sumR`: summary delivery, CRC computed exactly as `real` does (same tiles on the runs route,
  same whole-output fold on the column route). `real` vs `sumR` holds CRC treatment equal, so
  any budget it shows is earned by RLE1 alone.

## Contract

Every timed decode's output is byte-identical (SHA-256) to the reference; replay coverage is
total (every block replayed in replay arms, none in `real`); malformed input is out of scope of
the oracle (research feature, never in the default build). No unsafe code is added.

## Frozen before timing

Development screen (this VM; provisional, never production or adoption evidence):

- Corpus `corpora/wikidata.bz2` (SHA-256 `82f65ace…9915`) concatenated 4× (Wikidata ×4), the
  ideal screen's cell. Threads 4 (all vCPUs, the shipped plan for 4) and 1.
- 15 rounds per thread count; each round runs all four arms once, order shuffled with
  `random.Random(20261207 * 1000 + round)`. Timed pass only (`Instant` around the decode;
  Record and the hash check outside it).
- Statistic: paired log ratio per round, mean with a Student-t 95% interval (df 14),
  reported as wall ratios.
- Information count: blocks, runs, summary bytes (6 B a run + 4 B a block), against the
  bytes store, on Wikidata ×4.
- Rule S1 (summary reveals room): at 4 threads `sumC/real` interval wholly below 1.
  Rule S2 (RLE1 alone): at 4 threads `sumR/real` interval wholly below 1.
  Rule S3 (the replay hid it): `sumC/bytes` interval wholly below 1.
- Decision: S1 and S3 → register the decisive paired i9 comparison (shipped 8-worker plan,
  DRAM bytes per decode from memory-controller counters beside wall, `real`/`sumR`/`sumC`/
  `bytes`) and hand it off with an exact pin. S1 without S2 → the room is CRC's, not RLE1's;
  record that and do not justify an RLE1 producer from it. Neither → scoped STOP of the summary
  delivery on this cell (wall only; bytes unmeasured here).
- Budget: this screen once (one rerun only if the host is visibly contended, both retained).
  No further delivery variants in this investigation unless S1 passes.

## Implementation (timed at pin `7b4a96002756081ee3b6aab0363fbcad615929dd`; later commits only reformat the harness and replace one `match` with `?`, re-checked exact)

- `src/ideal/rle1.rs` (`ideal-rle1` only, safe Rust): `Delivery` (`Bytes`, `SummarySuppliedCrc`,
  `SummaryComputedCrc`), a summary store recorded alongside the bytes store, and two consumers:
  `summary_in_place` (the runs route: `rle::unrle_in_place` with the run scan replaced by the
  table, the CRC on the same 64 KiB tiles when computed) and `summary_append` (the column route:
  literal stretches copied, runs filled, the CRC over the appended output when computed).
  A table that does not fit the block is not delivered (the real path runs instead).
- `src/lib.rs`: the two existing `ideal-rle1` hook sites call them in Replay and record the
  summary in Record (the runs route reuses the `rle_runs` the real `find_runs` filled; the
  column route records from a scalar finder outside any timed pass).
- Exactness: `ideal::rle1::summary_tests` (20,000 seeded inverted blocks with literals, runs
  with counts 0/1/255/random, back-to-back runs and runs-only blocks that take the staged path;
  both consumers byte- and CRC-exact against `rle::unrle` + `crc::crc32`; an unfinished run and
  ill-fitting tables refused). Every timed arm's output re-checked by SHA-256 in a separate pass
  under the same arm, with total replay coverage asserted (`src/main.rs`).

## Information count (Wikidata ×4, every arm's Record pass)

| delivery | what it carries | bytes |
|---|---|---:|
| bytes store | 431 distinct final blocks (1,724 indexed) | 209,707,092 |
| summary | 48,116 runs × 6 B + 1,724 blocks × 4 B | 295,592 |
| mandatory output (not oracle traffic) | | 838,800,784 |

The summary is 0.14% of the bytes store: about 28 runs a block (12,029 per Wikidata copy).

## Screen result (`data/screen-t4.jsonl`, `data/screen-t1.jsonl`, `data/score.txt`)

Host `data/env.txt`: 4-vCPU Xeon @ 2.10 GHz VM, rustc 1.99.1, harness SHA-256 `5e6e2891…021c`.
Every one of 120 timed runs byte-exact (`02949df2…77bf`), full coverage. Load average 1.25–4.59
(this screen's own threads); no rerun.

| threads | median wall ms real / bytes / sumC / sumR | sumC/real | sumR/real | sumC/bytes |
|---|---|---|---|---|
| 4 | 659.4 / 672.3 / 664.2 / 665.9 | 0.9862 [0.9452, 1.0289] | 0.9968 [0.9557, 1.0396] | 0.9845 [0.9437, 1.0270] |
| 1 | 1836.2 / 1831.6 / 1792.8 / 1837.3 | 0.9687 [0.9289, 1.0103] | 1.0045 [0.9656, 1.0450] | 0.9919 [0.9429, 1.0433] |

**Verdict under the frozen rules: S1 FAIL, S2 FAIL, S3 FAIL → scoped STOP of the summary
delivery on this cell (VM wall only; DRAM bytes not measured here).** No i9 registration
follows from this screen.

Reading, not a verdict: the instrument resolves about ±4% per contrast, and RLE1+CRC is a
few percent of a decode, so the screen cannot see a room of that size either way. The point
estimates say where any room would lie: with the CRC held equal (`sumR`), removing the run
scan buys nothing measurable (0.997 at 4 threads, 1.005 at 1); what `sumC` gains over `real`
(1.4% and 3.1%) tracks `sumC/sumR` (0.989, 0.964), that is, the CRC fold. By the lead's own
guard, an RLE1 producer is not justified by a CRC saving. A 700-fold smaller store is not
itself a result (the lead says so); DRAM bytes per decode were not measured here.

## Next eligible action

None owed. Anyone with a reason to spend i9 time on RLE1/CRC can reuse this delivery at the
pin above (the four arms, the store sizes and the exactness checks are already in the
harness); the decisive cell would add memory-controller bytes per decode (`bench/imc.py`'s
method) beside wall at the shipped 8-worker plan. The CRC half has its own scoped history
(`single-pass-rle1-crc`, the code-keyed census's executed CRC half): read those first.
