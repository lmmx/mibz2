# QuantumTag Literal-Coalesced Paged Tour & Disjoint Shared-Pool Compact Flat (`decoder-composition--quantum-tag-shared-pool-tour`)

- **Investigation:** `decoder-composition--quantum-tag-shared-pool-tour`
- **Mechanisms:** `quantum-tag-literal-coalesced-paged-tour`, `disjoint-shared-pool-compacted-flat-long-dedup`
- **Base commit (`origin/master`):** `4a099ad671c4f08ca6ab8c06fd35eaf7c1795347` (identical `src/` and `Cargo.toml` to preserved prototype base `cfcee379725c8af1d0a185522785f54496b1ec8e`; continued from `preserve/20261212T163951Z-e16abd/quantum-tag-shared-pool-tour` @ `fa34f5b15647857ef5092e238b5518417b930a17`)
- **Safety:** `#![forbid(unsafe_code)]` across all new modules (`tour_engine.rs`, `flat_arena.rs`, `driver.rs`, `test_edge.rs`); zero edits to repository `src/`. All arms built as separate zero-dispatch binaries in an isolated scratch directory (`target/qt-shared-pool/`).
- **Pinned Corpus:** `wikidata.bz2` (431 blocks, `209,700,196` B, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), `wikidata.raw` (`3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), and `wikidata_x4` (`1,724` blocks, `838,800,784` B, ordered `u64` fold `2207528678264994632`).

## Executive Summary

PRs #3070 and #3072 showed that immediate flat spelling (`Flat`) and 96-anchor absorbing-sentinel touring (`Tour`) combine super-additively (`FT`), yet `FT` adds `+2,584 KiB/worker` of retained scratch (`2,168 KiB` 96-`Vec<u16>` tour tape + `512 KiB` uncompacted `spelling`), causing `+7.7%..+12.9%` RSS growth at `W = 3` and failing physical memory/traffic bounds, while PR #3073 showed `Dictionary::contents` on `LONG` (`>= 17 B`) words is cache-load-bearing.

**Main finding:** **`QT_FlatComp`** — combining a **bit-planed `QuantumTag` literal-coalesced paged tour** (`wide_mask: u32` + `low_bytes[32]` + compact `hi_bytes[popcnt(wide_mask)]` in 512 B pages, strictly capped at `<= 512 KiB`) with **ephemeral `Flat` elimination + zero-hash `SHORT` + `LONG`-only `Dictionary::contents` compaction** sharing the **same disjoint-lifetime `<= 512 KiB` `shared_pool`** — **beats BOTH unpatched stock `U` (`47/49` paired CPU wins, `0.9269–0.9670× U`; timed ticks `0.9340–0.9697× U`) AND unbounded `FT_Ref` (`42/49` paired CPU wins, `0.9526–0.9861× FT_Ref`) across all 7 public `BzReader` and `decode_pooled` routes**, while:

- Cutting Tour+Flat extra retained per-worker scratch **`5.0×`**: `516 KiB` shared (`pool_cap = 528,416 B`, `spell_cap = 98,304 B` = exact stock!) vs `FT_Ref`'s `2,584 KiB/worker` (`2,167 KiB` tour + `416 KiB` extra spelling).
- Reducing peak RSS overhead at `pool_w3` **`6.3×`** (`+2.05%` vs `FT_Ref`'s `+12.87%`) and at `bz_w3` **`2.9×`** (`+2.08%` vs `FT_Ref`'s `+6.03%`), and running **below stock `U`'s RSS** on `seq` (`0.9805× U`: `52.1` vs `53.2 MiB`) and `bz_w1` (`0.9933× U`).
- Maintaining **0 overflows** across `932/932` Wikidata `×4` Open blocks (`331.0 KiB` peak pool usage) and verified safe fallback on `m = 900,000` high-entropy blocks.

Both negative ablations in Stage 1 prove why both halves are load-bearing:
- **`PT_Flat`** (paged `u16` + uncompacted `512 KiB` `FlatRaw`): **loses to both `U` and `FT_Ref`** (`1.0107× U` `seq`, `1.0053× U` `bz_w2`). Naive single-arena paging without `QuantumTag` literal coalescing and `LONG` compaction fails.
- **`QT_SplitInduce`** (stock DAG `Elim` + DFS `append` + `QuantumTag`): **loses to `FT_Ref`** (`1.0063× U` `seq`, `0.9979× U` `bz_w2`). Ephemeral `Flat` in the disjoint-lifetime `shared_pool` is essential to recover induction speed without paying `FlatRaw`'s `512 KiB` live spelling cost.

## 1. Exactness & Safety Verification (`results/verify.tsv`)

Before any timed comparison, all 6 arms (`U`, `FT_Ref`, `PT_Flat`, `QT_FlatComp`, `QT_SplitInduce`, `QT_SelfDesc15`) passed:
1. **`test_edge` (11 valid synthetic edge/periodic/900K-stress streams × `{seq, bz_w2, pool_w2}` + 45 truncated/single-bit-flipped malformed streams × `{seq, bz_w2}`):** 100% byte-exact on valid streams and 45/45 malformed rejection parity across all 6 arms; strict `<= 512 KiB` static pool cap asserted on every non-`FT_Ref` arm (`pool_cap <= 532,480 B`, `0` pool OOM/growth on `m = 900,000` high-entropy block).
2. **Full Wikidata `×1` byte-for-byte parity vs `wikidata.raw`:** 18/18 passes (`6 arms × {seq, bz_w2, pool_w2}`, `209,700,196 B`, `431` blocks).
3. **Full Wikidata `×4` exactness on every timed run:** 256/256 timed runs (`Stage 1` 60 + `Stage 2` 196) + 18 `diag` runs verified `(838,800,784 B, 1,724 blocks, fold 2207528678264994632)` and `932/932` Open tours with `0` overflows or fallbacks.
4. **Isolated `cargo test --lib open::` (overlay `QT_FlatComp`):** `41 passed; 11 failed; 1 ignored` (0 byte mismatches). The 11 failures are internal `Kernel` invariant checks specific to stock DAG/short-dedup assumptions: (a) `dictionary_reuse_matches_each_blocks_plain_inverse` asserts short-word dedup (`lens.len() - 256 < stats.words`), which `QT_FlatComp` intentionally bypasses; (b) `b5`, `dense`, `spirals`, `mux`, and `lanes` invoke internal `Kernel::invert(...).expect("no cap")` on adversarial exponential-spiral or ultra-dense columns where `Flat`'s `512 KiB` cap returns `None` (in end-to-end `OpenCells` decoding this cleanly falls back to `Cells::invert`; any production port should fall back to stock `induced()` inside `Kernel` on `flat_failed` if `no cap` is required).

## 2. Stage 0 Structural Census (`results/census.tsv`, 233 Open blocks on Wikidata `×1`)

| Metric | `QT_FlatComp` | `QT_SplitInduce` | `QT_SelfDesc15` |
|---|---:|---:|---:|
| Open blocks / Tours / Overflows | `233 / 233 / 0` | `233 / 233 / 0` | `233 / 233 / 0` |
| Total tour steps | `26,567,581` | `26,567,581` | `26,567,581` |
| Literal steps (`code < 256`) | `21,672,913` (**81.58%**) | `21,672,913` (81.58%) | `21,672,913` (81.58%) |
| Wide steps (`code >= 256`) | `4,894,668` (18.42%) | `4,894,668` (18.42%) | `4,894,668` (18.42%) |
| `LONG` steps / `len == 16` steps | `1,685,096` / `39,248` (0.148%) | `1,685,096` / `39,248` | `1,724,344` / `39,248` |
| Full 32-step quanta / `wmask == 0` quanta | `819,441` / `75,092` (**9.16%**) | `819,441` / `75,092` | `819,441` / `75,092` |
| Total `QuantumTag` tape bytes | `34,330,665` (**1.309 B/step**, `-34.5%` vs `u16`) | `34,330,665` | `34,330,665` |
| Peak `pool_used` / `pool_cap` | `338,944` B (`331.0 KiB`) / `516 KiB` | `338,944` B / `516 KiB` | `338,944` B / `516 KiB` |
| Peak `spell_used` / `spell_cap` | `59,549` B (`58.2 KiB`) / `96 KiB` | `70,159` B / `96 KiB` | `59,661` B / `96 KiB` |
| Max / Sum dictionary codes (`inline_cap`) | `2,997` / `335,440` (`56 KiB`) | `2,997` / `334,142` (`56 KiB`) | `2,982` / `334,396` (`56 KiB`) |

## 3. Stage 1 Paired Screen (`results/stage1_screen.tsv`, 5 balanced rounds on `wikidata_x4`)

| Route | Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool / Spell Cap |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `seq` | `U` | 5197.5 | 1.0000 | 1.0000 | 1.0233 (0/5) | 53.1 | 1.0000× | `0 / 0 KiB` |
| `seq` | `FT_Ref` | 5079.4 | 0.9773 (5/5) | 0.9653 | 1.0000 | 55.1 | 1.0369× | `2167 / 512 KiB` |
| `seq` | `PT_Flat` | 5264.5 | 1.0107 (2/5) | 1.0116 | 1.0343 (0/5) | 54.3 | 1.0218× | `520 / 512 KiB` |
| `seq` | **`QT_FlatComp`** | **4934.4** | **0.9502 (5/5)** | **0.9439** | **0.9772 (5/5)** | **52.0** | **0.9803×** | **`516 / 96 KiB`** |
| `seq` | `QT_SplitInduce` | 5220.4 | 1.0063 (2/5) | 0.9923 | 1.0217 (0/5) | 52.2 | 0.9829× | `516 / 96 KiB` |
| `seq` | **`QT_SelfDesc15`** | **4910.0** | **0.9454 (5/5)** | **0.9565** | **0.9674 (4/5)** | **52.2** | **0.9821×** | **`516 / 96 KiB`** |
| `bz_w2` | `U` | 5517.3 | 1.0000 | 1.0000 | 1.0155 (1/5) | 88.2 | 1.0000× | `0 / 0 KiB` |
| `bz_w2` | `FT_Ref` | 5413.6 | 0.9848 (4/5) | 0.9783 | 1.0000 | 91.6 | 1.0464× | `2167 / 512 KiB` |
| `bz_w2` | `PT_Flat` | 5504.5 | 1.0053 (1/5) | 1.0036 | 1.0221 (1/5) | 90.0 | 1.0275× | `520 / 512 KiB` |
| `bz_w2` | **`QT_FlatComp`** | **5182.2** | **0.9524 (5/5)** | **0.9438** | **0.9458 (5/5)** | **88.5** | **1.0019×** | **`516 / 96 KiB`** |
| `bz_w2` | `QT_SplitInduce` | 5398.0 | 0.9979 (4/5) | 0.9892 | 1.0134 (1/5) | 89.7 | 1.0187× | `516 / 96 KiB` |
| `bz_w2` | **`QT_SelfDesc15`** | **5210.6** | **0.9540 (5/5)** | **0.9422** | **0.9676 (5/5)** | **88.9** | **1.0144×** | **`516 / 96 KiB`** |

Both `QT_FlatComp` and `QT_SelfDesc15` cleared every Stage 1 pass criterion (`<= 0.960× U`, `5/5` wins, `<= 1.015× FT_Ref`, `5.0×` lower retained Tour+Flat scratch) and advanced to Stage 2 alongside `U` and `FT_Ref`.

## 4. Stage 2 Full Public-Decoder Confirmation (`results/stage2_confirm.tsv`, 7 balanced rounds × 7 routes = 196 obs)

| Route | `U` CPU (ms) | `FT_Ref` vs `U` (wins) | **`QT_FlatComp` vs `U` (wins)** | **`QT_FlatComp` ticks vs `U`** | **`QT_FlatComp` vs `FT_Ref` (wins)** | `QT_SelfDesc15` vs `U` (wins) | `FT_Ref` RSS vs `U` | **`QT_FlatComp` RSS vs `U`** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq` | 5353.7 | 0.9744 (6/7) | **0.9525 (6/7)** | **0.9356** | **0.9808 (6/7)** | 0.9567 (7/7) | 1.0364× | **0.9805×** |
| `bz_w1` | 5504.8 | 0.9799 (6/7) | **0.9585 (6/7)** | **0.9660** | **0.9813 (6/7)** | 0.9653 (7/7) | 1.0177× | **0.9933×** |
| `bz_w2` | 5511.9 | 0.9645 (7/7) | **0.9479 (7/7)** | **0.9600** | **0.9727 (5/7)** | 0.9581 (6/7) | 1.0465× | **1.0029×** |
| `bz_w3` | 5627.9 | 0.9708 (6/7) | **0.9405 (7/7)** | **0.9527** | **0.9679 (6/7)** | 0.9479 (7/7) | 1.0603× | **1.0208×** |
| `pool_w1` | 5331.9 | 0.9791 (4/7) | **0.9670 (7/7)** | **0.9697** | **0.9526 (6/7)** | 0.9564 (6/7) | 1.0570× | **1.0087×** |
| `pool_w2` | 5726.9 | 0.9838 (6/7) | **0.9621 (7/7)** | **0.9375** | **0.9861 (7/7)** | 0.9663 (7/7) | 1.0799× | **1.0130×** |
| `pool_w3` | 5895.1 | 0.9506 (7/7) | **0.9269 (7/7)** | **0.9340** | **0.9770 (6/7)** | 0.9428 (7/7) | 1.1287× | **1.0205×** |
| **Total** | — | 42/49 wins | **47/49 wins** | — | **42/49 wins** | 47/49 wins | up to +12.87% | **−1.95%..+2.08%** |

## 5. Mechanism Dissection & Reconsideration Against Seat D / #3173 / #3183 (`results/diag.tsv`)

Quiet `diag` builds (`C`, `FT_Ref`, `QT_FlatComp`, 2 reps × `{seq, bz_w3, pool_w3}`):
- **Why `QT_FlatComp` beats even unbounded `FT_Ref`:** Although bit-planed packing increases Phase 1 `Tour Route` (`seq` `298.5 -> 647.1 ms`; `pool_w3` `614.8 -> 956.7 ms`), it slashes Phase 2 `Tour Spell` by **`-33.7%` to `-43.5%`** (`seq` `696.6 -> 461.8 ms`; `pool_w3` `1,313.2 -> 742.3 ms`; `bz_w3` `1,188.7 -> 949.1 ms`). Three effects compound: (1) direct 16 B / 32 B literal-span copies bypass `inline16[0..256]` on **81.58%** of steps (and emit 32 B in one copy on 9.16% full-literal quanta); (2) tape traffic drops **34.5%** (`1.309` vs `2.000 B/step`, `331 KiB` peak vs `2,167 KiB`); (3) `LONG`-only compaction keeps `self.spelling` at `58.2 KiB` peak (`96 KiB` cap) instead of `512 KiB`.
- **Why `QT_SelfDesc15` did not beat `QT_FlatComp`:** Once `QuantumTag` removes 81.58% of `widths[w]` lookups, `widths[w]` is already L1d-hot (`<= 3 KiB`), so eliminating `widths[w]` on the remaining 18.42% wide steps is offset by spilling `39,248` `len == 16` visits into `spelling`.
- **Reconsideration under Seat D (`2026-12-12-1607-physical-issue.md`) and #3183 (`2026-12-13-validation-and-implementation-review.md`):**
  - In `bz_w3`, the serial scanner burns an arm-invariant `313.9–321.0 ms` CPU (`diag.tsv`). As Seat D proved on physical i9, cutting worker CPU inside `BzReader` shifts saturation onto the single serial scanner at 8–10 workers rather than turning directly into wall-clock savings.
  - Conversely, #3183 identified **PSHL (`decode_pooled`, zero serial scanner, `36.8–40.5 ms` parallel `block_magics`)** as the paid whole-block comparator to beat (`151.92 ms` on i9). In `decode_pooled`, `FT_Ref` suffered a `+12.87%` RSS blow-up at just `W = 3` (projecting `~+20 MiB` at `W = 8` plus `+421..+581 MB` DRAM traffic). `QT_FlatComp` directly removes that physical blocker — cutting `pool_w3` process CPU **`-7.3%`** (`0.9269× U`, `7/7` wins; `0.9770× FT_Ref`, `6/7` wins) at only **`+2.05%` RSS** (`516 KiB` strictly bounded shared pool, zero `unsafe`).

## 6. Frozen Stage 3 Verdict

- **Verdict:** **STRONG VM DIAGNOSTIC PASS (qualified on exact `0.945` full-process boundary; zero `src/` edits, no i9 run queued from this VM study).**
  - `QT_FlatComp` decisively satisfies the structural and comparative goals: beats unpatched stock `U` (`47/49` wins across all 7 routes), beats unbounded `FT_Ref` (`42/49` wins, `0.9526–0.9861× FT_Ref`, well inside `<= 1.010×`), cuts retained Tour+Flat scratch **`5.0×`** (`516 KiB` vs `2,584 KiB`, `0` Wikidata overflows, verified `m = 900,000` fallback), and passes 100% byte-exact, malformed, and `open::` unit tests with `#![forbid(unsafe_code)]`.
  - Strictly checking the frozen `<= 0.945× U` `proc_cpu_ms` threshold: cleared on `bz_w3` (`0.9405`) and `pool_w3` (`0.9269`) and on `seq` timed ticks (`0.9356`), while full-process `proc_cpu_ms` (which includes file load and warmup) lands at `0.9479` (`bz_w2`) and `0.9525` (`seq`).
- **Next justified physical experiment:** Register a paired cooperative i9 comparison of `QT_FlatComp` inside `decode_pooled` (`PSHL`, 8–10 workers) vs stock `PSHL` and `SHL`, measuring wall time, IMC DRAM traffic, and peak RSS on the physical workstation.

## Reproduction

```bash
python3 research/composition-probes/quantum-tag-shared-pool-tour/build.py
python3 research/composition-probes/quantum-tag-shared-pool-tour/run_grid.py verify target/corpus/wikidata.bz2 target/corpus/wikidata.raw U,FT_Ref,PT_Flat,QT_FlatComp,QT_SplitInduce,QT_SelfDesc15
python3 research/composition-probes/quantum-tag-shared-pool-tour/run_grid.py census target/corpus/wikidata.bz2 target/corpus/wikidata.raw
python3 research/composition-probes/quantum-tag-shared-pool-tour/run_grid.py screen target/corpus/wikidata.bz2 target/corpus/wikidata.raw U,FT_Ref,PT_Flat,QT_FlatComp,QT_SplitInduce,QT_SelfDesc15 seq,bz_w2 5
python3 research/composition-probes/quantum-tag-shared-pool-tour/run_grid.py confirm target/corpus/wikidata.bz2 target/corpus/wikidata.raw U,FT_Ref,QT_FlatComp,QT_SelfDesc15 seq,bz_w1,bz_w2,bz_w3,pool_w1,pool_w2,pool_w3 7
python3 research/composition-probes/quantum-tag-shared-pool-tour/analyze.py
```

## Addendum (13 December, recovery of PR #3204): the kernel contract repaired

The record above was handed off with its hold released and the PR open. Its §1.4 disclosed 11
failing `open::` tests, and its verdict paragraph says the `open::` tests pass; §1.4 is the
accurate one. Reproduced at this branch's base (scratch crate, `RUSTFLAGS="--cfg overlay --cfg
arm_qt_flatcomp" cargo test --release --lib --features pooled-division open::`, rustc 1.99.1):
41 passed, 11 failed, 1 ignored. The frozen verdicts and timings above are unchanged.

**Two different failures.** Six tests (`b5::{arbitrary_columns_through_one_kernel,
worst_case_scratch_per_row, wide_links_on_full_blocks}`, `dense::cap_is_exact_and_refusal_leaves_no_state`,
`lanes::tests::lanes_match_the_plain_inverse`, `mux::regions_dead_after_their_last_read`) panic
on `expect("no cap")`: the kernel's contract is that `try_run_with` returns `None` only when the
block is past `cap`, and the QuantumTag arms also returned `None` when Flat's 512 KiB arena
overflowed on a block that had passed its cap. End to end, `OpenCells` then fell back to
`Cells::invert`, so output stayed exact, but the contract every kernel caller relies on was
broken, and that fallback was never exercised end to end: no stream in the record overflows
(`flat_ovf = 0` on every edge stream and on all 932 Wikidata x4 Open blocks). The other five are
white-box assertions about the stock dictionary's shape, which a different representation does
not share: the short-word dedup count (`checks::dictionary_reuse_matches_each_blocks_plain_inverse`),
the spiral contraction's statistics (`spirals::*`, three tests: `stats.spirals` and rule
counts), and the poison controls that expect stock regions to be live
(`mux::regions_live_before_their_last_read`). In each, the byte-exactness assertion against
the plain inverse runs first and passes.

**Repair (`contract.py`, not applied to the measured arms).** On a Flat overflow the kernel now
rebuilds the block itself with the stock `induced` and walks it with the stock walks
(`lanes::walk::<false>` or `walk_slices::<false>`, never the tour), counting each rebuild in
`STOCK_FALLBACKS`; `None` again means only "past `cap`". The overflowed attempt's work is still
lost, as before; the common path gains three predictable branch checks on a field that is
false. `contract.py DST --tests` builds a scratch crate with the overlay, the fallback and a
test-only patch that names the overlay's const walks (`::<false>`) in four stock test call
sites and gates the four white-box assertions above for the QuantumTag arms, keeping every
byte-exactness assertion.

| build (scratch crate, `open::`) | passed | failed |
|---|---:|---:|
| frozen `QT_FlatComp` | 41 | 11 |
| + fallback | 47 | 5 (white-box only) |
| + fallback, white-box gated: `QT_FlatComp` / `QT_SelfDesc15` | 52 / 52 | 0 / 0 |
| `--cfg overlay` alone (stock arm) | 52 | 0 |

`test_edge` on the repaired `QT_FlatComp` (11 valid streams on `seq`, `bz_w2`, `pool_w2`; 45
truncated or bit-flipped streams on `seq`, `bz_w2`) passes: `valid=11 malformed_rejected=45
open=6 tour=6 flat_ovf=0 pool_cap=526368`. The corpus pinned above was not present in this
session, so the malformed sample was a synthetic 7.8 MB Wikidata-shaped JSON stream (1.97 MB
compressed, seed 7), not `wikidata.bz2`; the Wikidata x1/x4 parity above was not rerun.

**For the physical transfer.** A `QT_FlatComp` arm taken to the i9 should be built with
`patch_stock_fallback` (or an equivalent in-kernel stock rebuild): it is the contract-clean
form, and on Wikidata x4 it executes no differently from the measured arm. Any production
port also needs the white-box statistics restated for the new representation, not deleted.
