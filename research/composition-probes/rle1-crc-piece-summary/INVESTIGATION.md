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
