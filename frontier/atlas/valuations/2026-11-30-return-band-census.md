# Return-band census disposition: verified obstruction imported as family scope, no current price

- **Date:** 2026-11-30. **Claim:** `permutation-atlas-valuation`.
- **Default baseline:** `origin/master` `f00953991126161ec90019a17ccb906b18b3b7f2`; performance-input fingerprint `68d94c6faf1d6dcad1b4741a99aeb4e7db5d09b5dc4756251fef1b314a8a0add` (unchanged since the [interval-replay disposition](2026-11-30-interval-replay.md)).
- **Catalogue change:** added scoped family entry `labelled-return-bands` in `frontier/atlas/catalog.json` pointing to `05f2c6fc32bb071b5290323907fbca1769fb91aa:frontier/atlas/products/2026-11-30-return-band-census.md`. All four targets (`f1a`, `f1b`, `f4a`, `f3c`) remain `historical` with no prices, online records or untried levers imported.
- **Raw reproduction:** `research/permutation-valuation-probes/2026-11-30-return-band-census-repro/repro.txt`.

## Receipts inspected

### `05f2c6fc32bb071b5290323907fbca1769fb91aa:frontier/atlas/products/2026-11-30-return-band-census.md` — verified; imported as scoped family obstruction (`labelled-return-bands`); no target or price

**Provenance.** On PR #1824 (merged as `05f2c6fc`), the first commit `ddd0ee3c9ba6d813a2b5c56f0a7dcf041a5e7972` (authored 2026-11-30T15:44:55Z) added only `research/permutation-product-probes/return-bands-census/registration.md` (git blob `3a4b8cc1865ca7c2010bc83e2040e251e6e5becc`). The second commit `3518ff1e11ac02ed92ba5522f54c134aac23612e` (authored 15:48:49Z) added the probe, archived data, receipt, dead-end row and delta without modifying `registration.md`, whose blob at `05f2c6fc` is byte-for-byte identical (`3a4b8cc1...`). The receipt cites `5a757dd8` for the registration; that was the pre-rebase SHA before rebasing PR #1824 onto `d91503f8` at 16:49Z. The pre-data freeze is intact.

**Independent reproduction.** Rebuilt `wikidata.bz2` from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, 12 windows) via `bench/wikidata.py build` and `examples/windows` (431 blocks, 209,700,196 decoded bytes, 0 windows failed, verified identical against `libbzip2`, `lbzip2` and all `mibz2` decoders; SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`). Built `research/permutation-product-probes/return-bands-census` with `cargo +stable build --release --locked` (`rustc 1.100.0`, 2-vCPU Haswell Xeon @ 2.30 GHz KVM VM, `CARGO_TARGET_DIR` outside the checkout; deterministic integer census, no timings) and ran it on the rebuilt corpus. Output matches the archived files byte for byte (zero-byte `diff -u`):

- `data/census.tsv`: SHA-256 `c70e5a7d545d389ed1d238807fbe39b8dd2b0c863a6f9b3ce0fd32a36da69ac0` (2,586 block-width rows; 0 bound violations `B <= min(m, a+d+e)`; 0 mismatches on `d = r - 1`).
- `data/summary.txt`: SHA-256 `3b5c1e3892adc6ff35f3b37d6b391e89a09624badea5484f98156b3e8034baa5`.

**Contract and population comparability against #992 (`943abeb5`).**

1. **Exact block and anchor match on `wikidata.bz2`.** Although the probe used the `1/64 <= r/n < 0.21` proxy rather than `OpenCells::cap` (`within_cap` on `[0.10, 0.21)`), on `wikidata.bz2` it selects the exact same 233 admitted blocks as #992 (`117` train: `105,298,817` rows, `m = 13,042,101`; `116` held-out: `104,398,845` rows, `m = 13,525,480`) and the exact same `A16` pre-RePair anchor counts (`4m = 54,101,920 B = 455.5 KiB/blk` on held-out, matching `ctrl_shipped_fwd` in `results.md`).
2. **Held-out split matches the full-population OBSTRUCTION.** Splitting the 233 primary blocks at `w = 16` into #992's train/held-out sets confirms the obstruction holds across both halves:

| subset (`w <= 16`) | blocks | `m` | `B` | `B/m` (min / med / max) | `B/r` | `4m` (B) | `12B` (`×4m`) | `16B` (`×4m`) |
|---|---:|---:|---:|---|---:|---:|---:|---:|
| all primary | 233 | 26,567,581 | 14,438,638 | 0.5435 (0.4359 / 0.5254 / 0.9013) | 0.9536 | 106,270,324 | 173,263,656 (`1.630×`) | 231,018,208 (`2.174×`) |
| train | 117 | 13,042,101 | 7,282,713 | 0.5584 (0.4481 / 0.5547 / 0.7655) | 0.9541 | 52,168,404 | 87,392,556 (`1.675×`) | 116,523,408 (`2.234×`) |
| held-out | 116 | 13,525,480 | 7,155,925 | 0.5291 (0.4359 / 0.5021 / 0.9013) | 0.9530 | 54,101,920 | 85,871,100 (`1.587×`) | 114,494,800 (`2.116×`) |

3. **Dictionary accounting note.** `dict_bytes` sums raw distinct word payload lengths (`len >= 2`: `7,498,088 B` across 233 primary blocks; `3,842,478 B = 32.35 KiB/blk` on 116 held-out), omitting per-word table offsets and metadata included in #992's `62.5 KiB/blk` `dict` column. Because both the edge table and the band table reference the exact same word set, that cancels cleanly from the frozen edge-vs-band verdict; future byte budgets comparing against #992's packed `dict` must keep the distinction explicit.
4. **Proof and retrospective mixed-table cross-check.** The receipt's proof that `d = r - 1` on a BWT is sound (`FL[x] = FL[x-1] + 1` with `F[x] = F[x-1]` holds iff adjacent F-rows map to adjacent L-positions in the same L-run, giving `(n - 1) - (n - r) = r - 1`). Recomputing the retrospective mixed-table bound in `32fb2b27:frontier/deltas/2026-11-30-synthesise-51.md` from `census.tsv` and `summary.txt` matches exactly: `18,839,540..22,364,636 B` gross saving for `w >= 5` on 233 primary blocks (`17.7–21.0%` of `4m`), exceeded by a full-row bitmap (`26,212,225 B` byte-rounded per block) and leaving room only for a retained-anchor bitmap (`3,321,050 B`) plus full destination-lookup indexing.

**Why imported as a family scope, not a target or price.** The receipt is a diagnostic size census with no prebuilt consumer timing, constructor timing or matched decoder price, so it cannot create a `targets` row or `prices` row in `catalog.json`. Importing it as a `families` scope entry (`labelled-return-bands`) makes the verified OBSTRUCTION visible in `brief` alongside `labelled-contraction`, preserving its exact scope (full edge-table replacement on width-rule anchors `A_w`, `w = 2..64`; does not affect `F1a`/`F1b`/`F4a` witnesses, run-aligned anchor sets, retained-coordinate mixed tables or a dense move-structure FL).

### `2c681a60731ed6ec9ec286009ea31bb750c4459d:frontier/atlas/products/2026-11-30-labelled-return-bands.md` — revisited; verified; superseded on width-rule table replacement

The [first disposition](2026-11-30-first-disposition.md) marked this structural bound receipt `pending` until a real-coordinate band census charged singleton words and lookup metadata. `05f2c6fc` delivered that census, confirmed the bound `B <= min(|A|, a+d+e)` on all 2,586 real cells and established `d = r - 1`, closing the width-rule table-replacement question with a scoped OBSTRUCTION. Disposition: **verified; superseded by `05f2c6fc` for width-rule anchor table replacement** (the bound itself remains valid for any future run-aligned or dense-anchor product).

### Prior unpriced constructor receipts — unchanged

- `a515fb33c16c2e16a16d2897d72a6398ca3dfb85:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md`: remains **verified, unpriced** ([first disposition](2026-11-30-first-disposition.md)).
- `64a625193fdcaace4a074219ce91e5e7f1926776:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md`: remains **verified, unpriced** ([interval-replay disposition](2026-11-30-interval-replay.md)).

## Current price status and minimal next acquisition

No current matched `C0`/`E0`/`E`/`g` price exists for `f1a`, `f1b`, `f4a` or `f3c` at `f0095399` (fingerprint `68d94c6f...`):

- `src/open.rs` and `src/ideal/construction.rs` are unchanged since `d025effb` (#1775). `Mode::Replay` still emits through `walk_slices` rather than `lanes::walk`, and no production per-block `C0`/`E0` counters exist.
- `research/ideal-screen` (`2413f875`) ports the 11-arm S/M/R/D screen through the public planner; it does not add per-block construction/walk counters or four-lane C replay.
- `src/open.rs` remains inside `v0.5.23` candidate validation (`c0e9725a`) and live hold `lane-walk-text-regression-repair` (PR #1837), whose routing decision may also move `Kernel::walk` before pricing.

**Smallest next acquisition:** `construction-oracle-lanes-replay` merged once `v0.5.23` publishes and `Kernel::walk` routing settles, or another production per-block `C0`/`E0` timer on `master`, followed by the matched consumer measurement audited in [2026-11-30-f4a-consumer-contract.md](2026-11-30-f4a-consumer-contract.md). Next valuation trigger: `construction-oracle-lanes-replay` merged, a new product/constructor receipt, or a performance-input fingerprint change.
