claim: decoder-composition--residual-visit-contraction
by: antigravity
outcome: done
evidence: research/composition-probes/residual-visit-contraction/RESULTS.md; research/composition-probes/residual-visit-contraction/findings.tsv; research/composition-probes/residual-visit-contraction/data/MANIFEST.sha256

# Residual-visit contraction & exact band-level marginal shortcut accounting

- **Question:** (Q0) exact band-level marginal visit accounting without `edges[0..m]`?
  (Q1) does residual-visit ranking break `#2297`'s `0.812x` floor? (Q2) can pre-wire
  residual-byte elimination beat `OpenCells + RLE1 + CRC32`?
- **Changed:** standalone `#![forbid(unsafe_code)]` probe (`src/marginal.rs`,
  `src/residual_oracle.rs`, `src/open/prewire.rs`), frozen protocol (`d691b9ad`),
  frozen Stage 3 binaries (`9d1ed114`), 25 verified data files; zero `src/` edits.
- **Result (Q0 & Q1 PASS):** Model A shortcuts are non-additive/non-monotone (`CE1` 2->1,
  `CE2` 7->1, `CE3` 11->1, `CE4` width-1000 stride fold exact=499 in 3 ops); `47.0%–66.9%`
  bypassed on Wikidata (`1.89x–3.02x` overcount). Model B has `0%` bypass and shrinks bands
  `0.829x–0.611x`. `50.59%` of `OpenCells(L=16)` visits are `'0'..'9'` (`1.80` rows/band,
  `42.5%` `w=1`). Held-out `F1_res_k3_t2_d4k` hits `0.5179x` visits (`83 KiB/blk`) vs `F0`
  `0.6136x` (`317 KiB/blk`); `F1_lit_k2_t2_d1k` cuts `37.6%` (`0.6244x`) in `2.0 KiB/blk`, `0` new `LONG`.
- **Cost boundary (Q2 SCOPED OBSTRUCTION):** `F2` in `induced` explodes `ns` `14.9x`. Compact
  `V1` cuts `edges` `-45.8%` and `walk` `-44.4%` but loses `1.34x–1.54x` CPU (`popcnt` remap +
  `LONG` copies). Zero-remap `V3` (adaptive 32-row probe, zero-branch `row_codes`, 8-way MLP,
  `24 KiB` scratch) cuts overhead `>15x` to `1.0390x–1.0480x` prod (`1.0230x–1.0266x` ctrl) across
  `6/6` `VALID` `{baseline,native,jcc32}×{warm,cold64m}` cells, sealing a random-load conservation
  wall (`1` pre-wire random load cannot beat `1` 4-lane walk load at `1.80` rows/band).
- **Validation:** `5,913` exhaustive (`n=1..=7`) + `500` random (`n=8..=128`) + `2,335` Wikidata
  oracle runs (`0` violations/mismatches); `699/699` Wikidata + `96/96` forced-Open guard + `4/4`
  malformed `ErrorKind` parity per frozen binary; `6/6` `VALID` cells (`prod_spread = 1.0315–1.1027`).
- **Next:** future residual contraction must pay `<1` random load per `>=2` saved hops without
  `O(m)` remapping or target workloads with residual band width `>>1`.
- **Incidents:** none
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** uncovering the `50.6%` `'0'..'9'` residual anatomy and squeezing V1's `+54%`
  CPU overhead down to `+2.3%–2.6%` to isolate the exact load-conservation floor.
- **Friction:** VM wall time had ~4x throttling; controlled cleanly via pinned thread-CPU timing.
- **Utility:** 3 — settles both owner-commissioned offshoots (`#2297`/journal §4) with exact
  band-space accounting, oracle headroom proof, and sealed paid cost wall.
