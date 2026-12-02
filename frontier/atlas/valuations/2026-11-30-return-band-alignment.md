# Return-band alignment disposition: verified structural witness imported as family scope, no current price

- **Date:** 2026-11-30. **Claim:** `permutation-atlas-valuation`.
- **Default baseline:** `origin/master` `f657bfdeacef9f165391ddcfaf933546ec76c4c6`; performance-input fingerprint `68d94c6faf1d6dcad1b4741a99aeb4e7db5d09b5dc4756251fef1b314a8a0add` (unchanged since the [return-band census disposition](2026-11-30-return-band-census.md)).
- **Catalogue change:** added scoped family entry `labelled-return-bands-aligned` in `frontier/atlas/catalog.json` pointing to `b8d1122b787abfe385fb716fcd9b067404160646:frontier/atlas/products/2026-11-30-return-band-alignment.md`, preserving `labelled-return-bands` (`05f2c6fc`) unchanged. All four targets (`f1a`, `f1b`, `f4a`, `f3c`) remain `historical` with no prices, online records or untried levers imported.
- **Raw reproduction:** `research/permutation-valuation-probes/2026-11-30-return-band-alignment-repro/repro.txt`.

## Receipts inspected

### `b8d1122b787abfe385fb716fcd9b067404160646:frontier/atlas/products/2026-11-30-return-band-alignment.md` — verified; imported as scoped family witness (`labelled-return-bands-aligned`); no target or price

**Provenance.** On PR #1863 (merged as `b8d1122b`), the first commit `c781d21c1c0a2a0d8e79d00024657331a431294e` (authored `2026-11-30T18:01:22Z`) added only `research/permutation-product-probes/return-bands-alignment/registration.md` (git blob `361a76c8142ffd01ce39fc63822c43fb206990da`). The second commit `a18da68e43605c29d7e11e38f63583ad50b7cd4b` (authored `18:19:34Z`) added the finite checker, standalone probe, archived data, product receipt and delta without touching `registration.md`, whose blob at `b8d1122b` is byte-for-byte identical (`361a76c8...`). The pre-data freeze is intact.

**Proof audit and cold finite reproduction.** The proof of `B(A) = a(A) + d_reach(A) + e_reach(A)` is sound: strict monotonicity of `FL` within each `F`-bucket preserves `z_t - y_t >= 2` once an adjacent anchor pair separates at a `d`-break while emitting equal bytes, ruling out displacement re-convergence; prior to the first `d`- or `e`-break, forward steps preserve adjacency inside `L`-runs, so backward `LF`-orbits give an exact bijection with breaking adjacent anchor pairs (even on multi-cycle periodic BWTs, where cycles disjoint from `A` terminate without hitting `A x A`). Running `check_finite.py` cold reproduces `data/finite_check.txt` byte for byte (zero-byte `diff -u`, SHA-256 `db7dd0fbc2a64b9638dc94d01a3db1673fabd21693a7caeac09ce9e2e43d9897`): all `141,764` BWT cases (`86,870` binary `n = 1..=8`, `54,894` ternary `n = 1..=6`) pass with `0` failures, and the minimal non-BWT counterexample (`n = 4`, `p = [1, 0, 3, 2]`, `labels = [0, 0, 0, 0]`, `A = {1, 2}`, `B = 1 < a + hit_breaks = 2`) reproduces identically.

**Independent real-block reproduction.** Rebuilt `wikidata.bz2` from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, 12 windows) via `bench/wikidata.py build` and `examples/windows` (431 blocks, `209,700,196` decoded bytes, `11,854,933` compressed bytes, 0 windows failed, verified identical across `libbzip2`, `lbzip2` and all `mibz2` decoders; SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`). Built `research/permutation-product-probes/return-bands-alignment` with `cargo +stable build --release --locked` (`rustc 1.100.0`, 2-vCPU Xeon @ 2.30 GHz KVM VM, isolated `CARGO_TARGET_DIR`; deterministic integer census, no timings) and ran it on the rebuilt corpus. Both outputs match the archived files byte for byte (zero-byte `diff -u`):

- `data/census.tsv`: SHA-256 `e3c914a00274de373879241b60bd97792078040574acc380713deeff8318792b` (`4,741` block-family rows; `0` identity failures; `0` lower-bound failures; `0` `visits != m` mismatches; max `e_reach = 0` on all 4 `L`-aligned families; `0` block-by-block diffs against `return-bands-census` `w = 16` across all 431 blocks x 9 shared columns).
- `data/summary.txt`: SHA-256 `63c14598388a8a6fee13f8e10af40388df3b72ba6fe54f7759827f75974b0120`.

**Comparability, `#992` split stability, and full directory-byte accounting.**

1. **Both passing families hold across `#992`'s exact train/held-out split and on `233/233` primary blocks individually.** Splitting the 233 primary blocks into `#992`'s exact 117 train / 116 held-out halves and charging explicit word-directory overhead (`+4 B` or `+8 B` per distinct word for offset/length indexing, omitted from the raw `16B + dict` total) leaves both witnesses well inside all three frozen criteria on every single primary block (`233/233` pass ratio, total, total `+8 B/word`, and sparsity):

| family / subset | `m` (`visits`) | `B` | `B/m` (max) | `B/r` | `16B + dict` (MB, KiB/blk) | `+8 B/word` (MB, KiB/blk) | `1-use dict` | `ff/vis` (`ff_max`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `l_le_16` ctrl, primary (233) | 26,567,581 | 14,438,638 | 0.5435 (0.9013) | 0.9536 | `4m+d`: 113.77 (476.8) | `4m+d+8w`: 115.26 (483.1) | 11.4% | 0.213 (15) |
| `l_le_16` ctrl, held-out (116) | 13,525,480 | 7,155,925 | 0.5291 (0.9013) | 0.9530 | `4m+d`: 57.94 (487.8) | `4m+d+8w`: 58.73 (494.4) | 11.2% | 0.210 (15) |
| `fbucket_top1`, primary (233) | 31,566,751 | 1,862,661 | 0.0590 (0.1324) | 0.1230 | 54.18 (227.1) | 60.29 (252.7) | 78.7% (19.20 MB) | 35.184 (4,240) |
| `fbucket_top1`, train (117) | 15,898,884 | 937,561 | 0.0590 (0.1289) | 0.1228 | 27.09 (226.1) | 30.20 (252.0) | 80.7% (9.75 MB) | 37.194 (4,240) |
| `fbucket_top1`, held-out (116) | 15,667,867 | 925,100 | 0.0590 (0.1324) | 0.1232 | 27.09 (228.1) | 30.10 (253.4) | 76.9% (9.45 MB) | 33.144 (3,440) |
| `prefix_12pct`, primary (233) | 26,212,391 | 2,080,164 | 0.0794 (0.1737) | 0.1374 | 55.71 (233.5) | 63.12 (264.6) | 78.5% (17.62 MB) | 40.898 (4,231) |
| `prefix_12pct`, train (117) | 13,162,449 | 1,035,983 | 0.0787 (0.1718) | 0.1357 | 27.88 (232.7) | 31.60 (263.7) | 80.2% (9.06 MB) | 43.494 (4,231) |
| `prefix_12pct`, held-out (116) | 13,049,942 | 1,044,181 | 0.0800 (0.1737) | 0.1391 | 27.84 (234.4) | 31.53 (265.4) | 76.8% (8.55 MB) | 38.280 (3,440) |

2. **Not interchangeable with `#992`'s `F1a`/`F1b`/`F4a` consumer witnesses.** Although charged size (`253–265 KiB/blk` on held-out including `+8 B/word`) is smaller than `F1a` (`270.7 KiB/blk`) and `F1b`/`F4a` (`431.1 KiB/blk`), held-out visit counts (`15.67 M` and `13.05 M`) are **`3.46x` / `2.88x`** `F1a` (`4.53 M`) and **`5.64x` / `4.70x`** `F1b`/`F4a` (`2.78 M`), matching Open's `A16` (`13.53 M`) rather than RePair contraction. Combined with unbalanced navigation (`ff/vis = 33.1–38.3` held-out, `35.2–40.9` primary, `ff_max = 4,231–4,240`) and `78.5–78.7%` one-use dictionary bytes (`9.2%` / `8.4%` of `n`), these are **structural space witnesses, not yet prebuilt consumer witnesses**.
3. **Quantitative headroom for the next `d`-balancing falsifier.** Charging `+8 B/word` on both candidate and control (`115.26 MB` primary, `58.73 MB` held-out), `fbucket_top1` can absorb up to **`2.84x`** band growth from Nishimoto–Tabei `d`-balancing (`B_balanced <= 0.350 r`; `2.93x` on held-out) and `prefix_12pct` up to **`2.57x`** (`B_balanced <= 0.353 r`; `2.63x` on held-out) before exceeding `l_le_16`'s charged edge+dict total (and `4.24x` / `3.15x` before exceeding `B <= m/4`).
4. **Non-primary boundary.** On the 198 non-primary tiny blocks (`n = 8,895` total), both families have `B/m = 0.904–0.925` and `16B + dict > 4m + dict`, confirming the structural witness is scoped to admitted primary blocks (`1/64 <= r/n < 0.21`).

**Why imported as a family scope, not a target or price.** The receipt carries no prebuilt consumer timing, constructor timing or matched decoder price, so it cannot create a `targets` or `prices` row in `catalog.json`. Importing it as a separate `families` scope entry (`labelled-return-bands-aligned`) alongside `labelled-return-bands` (`05f2c6fc`) preserves the width-rule OBSTRUCTION untouched while surfacing the verified sparse-alignment PASS, its directory-adjusted headroom, and its navigation/dictionary blockers in `brief`.

### Prior unpriced receipts — unchanged

- `05f2c6fc32bb071b5290323907fbca1769fb91aa:frontier/atlas/products/2026-11-30-return-band-census.md`: remains **verified, imported** as `labelled-return-bands` (width-rule OBSTRUCTION; [previous disposition](2026-11-30-return-band-census.md)).
- `2c681a60731ed6ec9ec286009ea31bb750c4459d:frontier/atlas/products/2026-11-30-labelled-return-bands.md`: remains **verified; superseded on width-rule table replacement** (general bound now refined to exact BWT equality in `b8d1122b`).
- `a515fb33c16c2e16a16d2897d72a6398ca3dfb85:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a.md`: remains **verified, unpriced** ([first disposition](2026-11-30-first-disposition.md)).
- `64a625193fdcaace4a074219ce91e5e7f1926776:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md`: remains **verified, unpriced** ([interval-replay disposition](2026-11-30-interval-replay.md)).

## Current price status and minimal next acquisition

No current matched `C0`/`E0`/`E`/`g` price exists for `f1a`, `f1b`, `f4a` or `f3c` at `f657bfde` (fingerprint `68d94c6f...`):

- `src/open.rs` and `src/ideal/construction.rs` are unchanged since `d025effb` (#1775). `Mode::Replay` still emits through `walk_slices` rather than `lanes::walk`, and no production per-block `C0`/`E0` counters exist.
- `research/ideal-screen` (`bde6dc7a`, #1862) completed the paired 12-arm runner, real-default control, VOID scorer and frozen C1a registration for the four-factor `S/M/R/D` screen; it intentionally omits `C` pending `construction-oracle-lanes-replay` and adds no per-block `C0`/`E0` counters.
- `v0.5.23` candidate validation (`c0e9725a`, `bench-release-preflight` queued at `213a5979`) remains active; unrelated `src/` merges are deferred until publication.

**Smallest next acquisition:** `construction-oracle-lanes-replay` merged once `v0.5.23` publishes (giving consumer-faithful four-lane `C` replay and per-block `C0`/`E0` counters), followed by the matched consumer measurement audited in [2026-11-30-f4a-consumer-contract.md](2026-11-30-f4a-consumer-contract.md). Next valuation trigger: `construction-oracle-lanes-replay` merged, a new product/constructor receipt (e.g. Nishimoto–Tabei `d`-balancing on `fbucket_top1`/`prefix_12pct`), or a performance-input fingerprint change.
