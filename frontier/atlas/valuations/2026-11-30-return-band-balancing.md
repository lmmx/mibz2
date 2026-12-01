# Return-band `d`-balancing & `v4` bipartite-wiring disposition: balanced structural witness imported as family scope, `v4` verified unpriced, no current price

- **Date:** 2026-11-30. **Claim:** `permutation-atlas-valuation`.
- **Default baseline:** `origin/master` `801445faaff5bd37c8982dca9bf1ce259f122f6a`; performance-input fingerprint `68d94c6faf1d6dcad1b4741a99aeb4e7db5d09b5dc4756251fef1b314a8a0add` (unchanged since the [return-band alignment disposition](2026-11-30-return-band-alignment.md)).
- **Catalogue change:** added scoped family entry `labelled-return-bands-balanced` in `frontier/atlas/catalog.json` pointing to `e08939aca23bf0dae06fe1f9903cf7c11949a13f:frontier/atlas/products/2026-11-30-return-band-balancing.md`, preserving `labelled-contraction`, `labelled-return-bands` (`05f2c6fc`), and `labelled-return-bands-aligned` (`b8d1122b`) untouched. All four targets (`f1a`, `f1b`, `f4a`, `f3c`) remain `historical` with no prices, online records or untried levers imported.
- **Raw reproduction:** `research/permutation-valuation-probes/2026-11-30-return-band-balancing-repro/repro.txt`.

## Receipts inspected

### `e08939aca23bf0dae06fe1f9903cf7c11949a13f:frontier/atlas/products/2026-11-30-return-band-balancing.md` — verified; imported as scoped family witness (`labelled-return-bands-balanced`); no target or price

**Provenance.** On PR #1900 (squash-merged as `e08939ac` at `2026-11-30T20:08:13Z`), commit `d30d4eee77cc7463f67a78e830cd84594065a217` (authored `2026-11-30T18:42:43Z`) added only `research/permutation-product-probes/return-bands-balanced/registration.md` (blob `9dcdbccea926e58c073ffc1492a84787e28a475e`). Commit `a2e74906f44173d2d2b8d2cb00f2742f2b9a5e63` (`19:13:02Z`) added the finite checker, standalone Rust probe, archived data, product receipt and delta without touching `registration.md`, whose blob at `e08939ac` is byte-for-byte identical (`9dcdbcce...`). The pre-data freeze is intact.

**Proof audit and cold finite reproduction.** The Part A proof is sound: because each output interval `J_j = [L_j, R_j) ⊆ A` is a gap-free contiguous sub-interval of `A` and input bands partition `A`, `span(J_j) = 1 + c(J_j)` and worst-case fast-forward equals `c(J_j)` exactly, while none of the `a(A)` component starts of `A` can lie strictly inside any `J_j` (`S_0 <= B_0 - a(A)`). Splitting a heavy band (`c >= 2d + 1`) at `p = q_{d+1} - delta_j` removes `q_{d+1}` from `S`, adds `p` to at most one open output interval (`S <= S_0`), leaves the left child with `d` (or `d + 1 <= 2d` if `p` lands inside `J_left`, never heavy) and the right child with `>= d` interior starts, and strictly increases `N_{>= d}` by `>= +1` from `>= 1` on every split—proving `T = 0` for `S_0 < 2d + 1` and `T <= max(0, floor(S_0/d) - 1)` for any split order, with `c_max <= 2d` and strict dictionary invariance. Running `check_finite.py` cold reproduces `data/finite_check.txt` byte for byte (`diff -u` exit 0, 0 bytes; SHA-256 `c7d0546ee3377acabfff8cb21ed3995ff31dcb55a0c0680d33e78dcbeb102f2e`): all `86,870` binary BWTs (`n = 1..=8`, `d ∈ {1, 2}`), `54,894` ternary BWTs (`n = 1..=6`, `d ∈ {1, 2}`), `125,162` general `(p, L, A)` cases (`n = 1..=5`, `d = 1`, 3 orders), `4,800` seeded general/multicycle runs (`400 × 4 d × 3 orders`), and the explicit `n = 16, d = 1` cascade witness pass with `0` failures.

**Independent real-block reproduction.** Rebuilt `wikidata.bz2` from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, 12 windows) via `bench/wikidata.py build` and `examples/windows` (`431` blocks, `209,700,196` decoded bytes, `11,854,933` compressed bytes, 0 windows failed, identical across `libbzip2`, `lbzip2` and all `mibz2` decoders; SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`). Built `research/permutation-product-probes/return-bands-balanced` with `cargo build --release --locked` (`rustc 1.99.1`, 2-vCPU Xeon @ 2.30 GHz KVM VM, isolated `CARGO_TARGET_DIR`; deterministic integer census, no timings) and ran it on the rebuilt corpus. Both outputs match the archived files byte for byte (`diff -u` exit 0, 0 bytes):

- `data/census.tsv`: SHA-256 `f95e5bcc355ed3a0c9bd2392819cf289b5768b974035c22168e97b986ce2af5c` (`6,896` block-cell rows; `0` invariant errors across `visits == m`, `B_bal == B_0 + splits`, `S_fin <= S_0 <= B_0 - a`, `c_max <= 2d`, `ff_max <= 2d`, `T <= max(0, floor(S_0/d) - 1)`, and cross-`d` `dict_bytes`/`W_dist` invariance; `0` diffs against `return-bands-alignment` across all `d = inf` shared cells).
- `data/summary.txt`: SHA-256 `f5b4f8cf6d5b9937455f5d3777e9e794b65df0652bfc671388b77428968d0d11`.

**Comparability, `#992` split stability, per-block gates, and cache-footprint audit.**

1. **All four passing sparse cells (`{fbucket_top1, prefix_12pct} × {d = 2, 4}`) hold stably across `#992`'s exact 117 train / 116 held-out split and on `232–233/233` individual primary blocks:**

| family / `d` | subset | `B_bal/B_0` | `B_bal/r` | `B_bal/m` | `tot4` (MB, mean KiB/b) | `tot8` (MB, mean KiB/b) | `ff/vis` (`ff_max`) | indiv. pass (233) |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `l_le_16` (`inf`) | primary / held | `1.000×` | 0.9536 | 0.5435 | `4m+d`: 113.77 (476.8) / 57.94 (487.8) | `+d8`: 115.26 / 58.73 | 0.2126 (15) | control |
| `fbucket_top1` `d=2` | primary (233) | `1.3216×` | 0.1626 | 0.0780 | 66.82 (280.1) | 69.88 (292.9) | 0.8821 (4) | **233/233** |
| `fbucket_top1` `d=2` | held-out (116) | `1.3203×` | 0.1627 | 0.0780 | 33.34 (280.6) | 34.84 (293.3) | 0.8834 (4) | — |
| `fbucket_top1` `d=4` | primary (233) | `1.1568×` | 0.1423 | 0.0683 | 61.91 (259.5) | 64.97 (272.3) | 1.5462 (8) | **233/233** |
| `fbucket_top1` `d=4` | held-out (116) | `1.1552×` | 0.1423 | 0.0682 | 30.89 (260.1) | 32.39 (272.7) | 1.5478 (8) | — |
| `prefix_12pct` `d=2` | primary (233) | `1.2731×` | 0.1749 | 0.1010 | 68.51 (287.1) | 72.21 (302.7) | 0.8175 (4) | **232/233** (blk 383 `B/r=0.2538`) |
| `prefix_12pct` `d=2` | held-out (116) | `1.2683×` | 0.1764 | 0.1015 | 34.16 (287.6) | 36.01 (303.1) | 0.8265 (4) | — |
| `prefix_12pct` `d=4` | primary (233) | `1.1339×` | 0.1558 | 0.0900 | 63.87 (267.7) | 67.58 (283.2) | 1.3954 (8) | **233/233** |
| `prefix_12pct` `d=4` | held-out (116) | `1.1308×` | 0.1572 | 0.0905 | 31.87 (268.3) | 33.71 (283.8) | 1.3928 (8) | — |
| `fbucket_top1` `d=8` | primary (233) | `1.0748×` | 0.1322 | 0.0634 | 59.47 (249.2) | 62.52 (262.0) | 2.3465 (16) | 7/233 (`nav` FAIL) |
| `prefix_12pct` `d=8` | primary (233) | `1.0639×` | 0.1462 | 0.0844 | 61.55 (258.0) | 65.25 (273.5) | 2.2585 (16) | 18/233 (`nav` FAIL) |
| `all_rows` `d=1/2` | primary / held | `1.087×` / `1.037×` | 1.087 / 1.037 | 0.0785 / 0.0749 | 263.42 / 251.24 (1104 / 1053) | same (0 dict) | 0.384 / 0.596 (2 / 4) | dense endpoint |

2. **Cache-footprint nuance (median vs mean/p95) and field-width headroom.** While *median* `tot4` (`232.0–250.5 KiB/blk` at `d ∈ {2, 4}`) fits inside `256 KiB` L2, *mean* `tot4` (`259.5–287.1 KiB/blk` primary, `260.1–287.6 KiB/blk` held-out) and *p95* `tot4` (`451.6–506.8 KiB/blk`) exceed `256 KiB` L2 and spill into L3 (even as the reused dictionary core—`21.7` / `20.2 KiB/blk`, serving `98.15%` / `97.54%` of visits—fits inside `32 KiB` L1d). Every block at `d = 2` satisfies `dict_bytes <= 225,097 B`, `W_dist <= 8,716`, and `B_bal <= 24,424`, so `u32` fields in `16 B/band` + `dir4` have zero overflow risk (and `u16` `dst_band`/`word_id` would even allow a `12 B/band` packed layout on blocks with `B_bal < 65,536` and `W_dist < 65,280`).
3. **Not interchangeable with `#992`'s `F1a`/`F1b`/`F4a` consumer witnesses.** Held-out visits (`15.67 M` / `13.05 M`) remain `2.9–5.6×` `F1a`/`F1b`/`F4a` (`4.53 M` / `2.78 M`), and no consumer or constructor timings exist yet. On the 198 non-primary tiny blocks (`n = 8,895`), `B_bal/m = 0.904–0.925`, confirming the witness is scoped to admitted primary blocks (`1/64 <= r/n < 0.21`).
4. **Why imported as a family scope, not a target or price.** The receipt carries no timings or matched decoder price, so it cannot enter `targets` or `prices`. Adding `labelled-return-bands-balanced` to `families` alongside `labelled-return-bands` and `labelled-return-bands-aligned` records the verified balanced structural witness and its justified next falsifier (a matched prebuilt consumer benchmark) without altering prior scopes.

### `23338ce3c705bef1f6da58c4810182c3dfefc123:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v4-bipartite-wiring.md` — verified, unpriced (no catalogue import)

**Provenance & raw-log check.** Commit `4582d352000afdde7e8a659f4c86c9a155c10aff` (`2026-11-30T18:33:53Z`) froze only `protocol-v4.md` (blob `3fec1b43d1e5ff98e3a2380afb27715f0e0438ca`, identical at merged `23338ce3`). Spot-checking `exact_v4.txt` (both baseline and native: `5,039/5,039` exhaustive `n <= 6`, `234/234` synthetic, `432/432` guards, `4,194/4,194` admitted + `3,564/3,564` forced Wikidata exact, `0` one-use violations), `heldout_v4_baseline.txt`, and `heldout_v4_native.txt` confirms every reported table entry and strict C2 disposition:

- **Rule 1 (`wire` falsifier): PASS** (`-73.2%/-73.3%` baseline COLD, `-61.5%/-61.4%` native COLD vs matched `v3`, reaching `32.6–35.2 ms`).
- **Rule 2 (cross-build new record): NOT ESTABLISHED cross-build** (beats `v2` cleanly in both builds and `v3` on baseline COLD with `-483 KiB` / `-401 KiB` lower peak scratch, but overlaps `v3` on native COLD by `1.28 ms` on `B4` [`404.62..416.32` vs `415.04..426.58`] and `6.33 ms` on `B2` [`468.96..489.08` vs `482.75..497.50`]).
- **Rule 3 (guards): MIXED** (`guard_random` repaired to `8/8` fallback and `0` one-use visits; `guard_runs` fails `+5%` `C` clause at `+8.2..+10.3%`).
- **Comparability & extrema gap:** `BandBipartite` constructs the single-round disjoint-class product (`10.082–10.883 M` visits, `416.7–434.6 KiB/blk`), not `#992`'s RePair `f1a` (`4.534 M`, `270.7 KiB/blk`), so it is not imported into `f1a`'s `records`. In the archived 7-repeat COLD cells, the smallest `v4` constructor time (`390.30 ms` baseline, `402.58 ms` native) still exceeds the largest `ctrl_fwd_4lane` `C+E` (`257.82 ms` baseline, `264.13 ms` native) by `+132.5` / `+138.5 ms`. Kept **verified, unpriced**.

### Prior receipts — unchanged

- `b8d1122b787abfe385fb716fcd9b067404160646:frontier/atlas/products/2026-11-30-return-band-alignment.md`: remains **verified, imported** as `labelled-return-bands-aligned` ([previous disposition](2026-11-30-return-band-alignment.md)).
- `05f2c6fc32bb071b5290323907fbca1769fb91aa:frontier/atlas/products/2026-11-30-return-band-census.md`: remains **verified, imported** as `labelled-return-bands` ([census disposition](2026-11-30-return-band-census.md)).
- `2c681a60731ed6ec9ec286009ea31bb750c4459d:frontier/atlas/products/2026-11-30-labelled-return-bands.md`: remains **verified; superseded on width-rule table replacement**.
- `a515fb33c16c2e16a16d2897d72a6398ca3dfb85:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md`: remains **verified, unpriced** ([first disposition](2026-11-30-first-disposition.md)).
- `64a625193fdcaace4a074219ce91e5e7f1926776:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md`: remains **verified, unpriced** ([interval-replay disposition](2026-11-30-interval-replay.md)).

## Current price status and minimal next acquisition

No current matched `C0`/`E0`/`E`/`g` price exists for `f1a`, `f1b`, `f4a` or `f3c` at `801445fa` (fingerprint `68d94c6f...`):

- `src/open.rs` and `src/ideal/construction.rs` are unchanged since `d025effb` (#1775). `construction-oracle-lanes-replay` was admitted (#1875) and is currently held in progress; `v0.5.23` r2 preflight passed and `release-0-5-23` is reopened for publication.
- **Smallest next acquisition:** `construction-oracle-lanes-replay` merged once `v0.5.23` publishes (giving consumer-faithful four-lane `C` replay and per-block `C0`/`E0` counters), followed by the matched consumer measurement in [2026-11-30-f4a-consumer-contract.md](2026-11-30-f4a-consumer-contract.md). Next valuation trigger: `construction-oracle-lanes-replay` merged, a prebuilt consumer benchmark receipt for `d`-balanced sparse bands (or a new constructor receipt), or a performance-input fingerprint change.
