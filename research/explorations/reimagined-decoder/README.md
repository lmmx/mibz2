# Reimagined decoder (research only)

Three from-scratch decoder shapes (P places first, Q phrases first, S settled pieces), their
tiny-block reference, real-block censuses and paired VM kernels. All three were killed; see
`docs/journal/2026-12-22-reimagined-decoder.md`.

- `reference.py`: toy encoder plus today/P/Q/S decoders on small blocks, including the periodic
  counterexample (`python3 -I reference.py`, prints `ALL EXACT`).
- `src/main.rs`: census (n, m, piece lengths, P row-order L1/L2 misses, page switches).
- `src/bin/streams.rs`: replays every load and store of the T and P kernels through an
  i9-geometry L1/L2 (`STREAMS_L2=KiB,ways` overrides L2).
- `src/bin/price.rs` (rounds 1–2), `phases.rs`, `slots.rs` (round 3), `layout.rs` (round 4,
  production per-row layout): paired timings, validated byte-for-byte and by CRC first.
- `results/`: every output quoted in the journal. Run binaries from the repository root
  (they read `research/cost-map/results/block-costs.tsv`).
