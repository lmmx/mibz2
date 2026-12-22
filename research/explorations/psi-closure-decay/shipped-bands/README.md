# Shipped-band reconciliation (journal §8)

Exact 0.5.35 inputs (`origin/master` `decf98cffda`, `src` equal to the py-0.5.35 tag), default build, retained-ranks route.

- `instrumentation.patch`: counters at the three `bands.push` sites in `out_scratch_flat.rs`, a per-block log row in `open.rs`, an optional `BANDTIME=1` timing of the shipped `wire_fwd_edges` with and without continuation merging (edges asserted identical), and `examples/bandcount.rs`. Apply to a scratch worktree; it is not for `src/`.
- `bandlog-wikidata-233.tsv`: one row per Open block, Wikidata corpus (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`). Columns: 0 m, 2 bands, 3 literal bands, 4 literal rows, 5 non-literal bands, 6 non-literal rows, 8-19 literal span log2 histogram, 20-26 non-literal span histogram (spans up to 64+), 27 pushes, 28 node starts, 29 bucket-split pushes, 30 literal pushes, 31 literal node starts, 32 literal continuations, 33 equal-code non-literal continuations.
- `bandlog-distinct-2936.tsv.gz`: the same for the distinct corpus (SHA-256 `cfa7f4a454f3a2080f240ef02a989baf57529113d2c02cba9c69e7afb1d92b00`).
- `bandtime-distinct.txt`: timing line for the distinct corpus (Wikidata timing, two runs: 0.2446 → 0.2122 and 0.2215 → 0.1933 ns/row, bands 827,858 → 613,864).
- `replica-band-definitions.txt`: output of the replica run with `BANDLOG=bandlog-wikidata-233.tsv` comparing definitions R, D1, D2 with the shipped counts.
