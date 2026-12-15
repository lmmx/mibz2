# Frozen Protocol — `decoder-composition--quantum-tag-shared-pool-tour`

- **Claim / Investigation:** `decoder-composition--quantum-tag-shared-pool-tour`
- **Mechanisms:**
  - `quantum-tag-literal-coalesced-paged-tour`
  - `disjoint-shared-pool-compacted-flat-long-dedup`
- **Base commit (`origin/master`):** `cfcee379725c8af1d0a185522785f54496b1ec8e`
- **Draws on (provenance only):**
  - `cfcee379725c8af1d0a185522785f54496b1ec8e:research/composition-probes/flat-spelling-tour-factorial` (PR #3072)
  - `cfcee379725c8af1d0a185522785f54496b1ec8e:research/composition-probes/pool-vs-reader-regime` (PR #3070)
  - `cfcee379725c8af1d0a185522785f54496b1ec8e:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1607-physical-issue.md` (Seat D physical intervention)
  - PR #3073 (`research/open-four-lane-shared-actions` census & negative results)
- **Safety invariant:** `#![forbid(unsafe_code)]` across all new modules; zero edits to repository `src/`. All arms built as isolated scratch-directory overlays compiled with identical flags (`--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Cembed-bitcode=yes -Cdebuginfo=line-tables-only --cfg feature="pooled-division"`).

## 1. Bounded Question

Can a **bit-planed `QuantumTag` literal-coalesced paged tour** (`wide_mask: u32` + contiguous `low_bytes[32]` + compact `hi_bytes[popcnt(wide_mask)]` in a single statically bounded `<= 512 KiB` paged pool, bypassing `inline16[0..256]` via direct `16 B`/`32 B` literal-span copies) sharing one disjoint-lifetime `<= 512 KiB` `shared_pool` with **ephemeral `Flat` elimination + `LONG`-only dictionary compaction** (and compared against **split-regime zero-hash short / `LONG`-dedup induction** and **self-describing 16-byte `Short15` entries eliminating `lens[]`**) preserve or exceed `FT`'s CPU gains inside **actual public `BzReader` (`seq`, `bz_w1..3`) and `decode_pooled` (`pool_w1..3`)** while eliminating the `2,168 KiB/worker` 96-`Vec<u16>` tour tape and `Flat`'s `313 KiB` live spelling bloat?

## 2. Corpus & Exactness Contract

- **Pinned input:** `wikidata.bz2` (431 blocks, `209,700,196` raw bytes, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), `wikidata.raw` (`bzip2 -dc`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), and `wikidata_x4.bz2` (`4 × wikidata.bz2`, `1,724` blocks, `838,800,784` raw bytes, ordered `u64` fold `2207528678264994632`).
- **Exactness gates (mandatory before any timed comparison):**
  1. **100% byte-for-byte parity** of every arm across all tested routes (`seq`, `bz_w1..3`, `pool_w1..3`) on `wikidata.bz2` (`x1`) and `wikidata_x4.bz2` (`x4`) against `bzip2 -dc`.
  2. **Malformed & edge-case parity:** empty/truncated/single-bit-flip damaged streams + periodic multi-cycle blocks + adversarial `m > 380,000` pool-overflow fallback + `LONG`-boundary blocks checked for exact `Result`/byte/error-kind parity against unpatched stock `U`, plus `cargo test --lib open::` inside isolated overlay crate(s) for winning/final architectures.
  3. **Strict per-worker scratch bound:** `shared_pool.capacity() <= 512 KiB` enforced statically; verified on adversarial `m = 900,000` synthetic blocks (clean untagging and fallback, zero OOM/growth).

## 3. Matched Arms (Separate Zero-Dispatch Binaries per Arm + Unpatched Stock `U`)

To avoid the `+1.7%` same-binary runtime-switch tax documented in PR #3072 (`U` vs `C`), every timed arm is compiled as its own dedicated binary with zero runtime feature branches in hot loops:

| Arm | Induction | Tour / Walk | Per-worker Scratch Target |
|---|---|---|---|
| `U` | Stock `endpoint.rs` (`pairs` + `contents` on short & long) | Stock 4-lane `lanes.rs` (`80 KiB`) | Baseline (`0 KiB` extra) |
| `FT_Ref` | PR #3072 `Flat` (`512 KiB` live `spelling`, no dedup) | PR #3072 `96-Vec<u16>` Tour (`2,168 KiB`) | `+2,584 KiB/worker` (reference) |
| `PT_Flat` | PR #3072 `Flat` (`512 KiB` live `spelling`) | Single-arena paged `u16` Tour (`<= 512 KiB`) | Isolates paging alone |
| `QT_FlatComp` | Ephemeral `Flat` in `shared_pool` + zero-hash `SHORT` + `LONG`-only `contents` dedup into compact `self.spelling` (`<= 96 KiB`) | Bit-planed `QuantumTag` paged Tour **reusing the same `shared_pool` (`<= 512 KiB`)** | **`<= +432 KiB/worker` total (6× smaller than `FT_Ref`)** |
| `QT_SplitInduce` | Stock `endpoint.rs` with zero-hash `SHORT` sealing + `LONG`-only `contents` dedup (no `512 KiB` flat arena) | Bit-planed `QuantumTag` paged Tour (`<= 512 KiB` lazy cap, `~330 KiB` Wikidata peak) | **`<= +250 KiB/worker` (10× smaller than `FT_Ref`)** |
| `QT_SelfDesc15` | `FlatComp` with self-describing 16-byte `Short15` slots (`slot[15] = len` or `0xFF` for `LONG16`), eliminating `lens[]` during `spell` and `inline16[0..256]` | Bit-planed `QuantumTag` paged Tour reusing `shared_pool` (`<= 512 KiB`) | **`<= +432 KiB/worker`, 1 load/word in Phase 2** |

## 4. Measurement & Decision Rules (Frozen Before Running)

- **Host environment:** 2-vCPU cloud VM (shared host). Primary noise-resistant discriminator is **paired process CPU** (`os.wait4` `ru_utime + ru_stime` and per-thread `/proc/thread-self/schedstat` nanosecond run/wait attribution on `diag` builds), alongside paired wall ms, peak `VmHWM` (RSS), `minflt`, and exact internal retained capacities (`shared_pool`, `spelling`, `edges`, `inline16`).
- **Stage 0 (Exact Structural Census on `x1`):** Measure exact literal fraction (`code < 256` share of 26.57M steps), `wmask == 0` full-32-literal quantum rate, exact `QuantumTag` bytes/step and peak bytes across all 233 Open blocks, `len == 16` word frequency, and `FlatComp` vs `SplitInduce` vs `FlatRaw` code counts and `spelling` sizes.
- **Stage 1 (Paired Screening on `seq` and `bz_w2`, 5 balanced randomized rounds on `wikidata_x4.bz2`, 1 warmup + 1 timed pass per fresh process):** Screen all 6 arms (`U`, `FT_Ref`, `PT_Flat`, `QT_FlatComp`, `QT_SplitInduce`, `QT_SelfDesc15`).
  - **Screen pass criterion:** Beat `U` in paired CPU (`<= 0.960× U`, `>= 4/5` wins) while matching or beating `FT_Ref` (`<= 1.015× FT_Ref` CPU) with `>= 4×` lower Tour+Flat retained scratch (`<= 600 KiB/worker` delta vs `FT_Ref`'s `2,584 KiB/worker`).
- **Stage 2 (Paired Confirmation across Public `BzReader` & `decode_pooled`, 7 balanced randomized rounds on `wikidata_x4.bz2`):** Confirm top candidate(s) vs `U` and `FT_Ref` across `seq`, `bz_w1`, `bz_w2`, `bz_w3`, `pool_w1`, `pool_w2`, `pool_w3`, plus quiet 3-rep stage-by-stage + per-thread `schedstat` dissection (`Open Induce`, `Open Wire`, `Tour Phase 1`, `Tour Phase 2`, scanner vs worker CPU).
- **Stage 3 (Rescue / Stop Decision):**
  - **SUCCESS (VM diagnostic):** Top candidate achieves `<= 0.945× U` paired CPU on `seq` and `bz_w2`/`bz_w3` (`>= 5/7` wins), matches or beats `FT_Ref` (`<= 1.010× FT_Ref` CPU), cuts Tour+Flat retained per-worker scratch by `>= 5×` (`<= 512 KiB` strictly bounded, `0` overflows on Wikidata, safe fallback verified on `m = 900,000`), and passes 100% byte-exact + malformed + `cargo test --lib open::` checks.
  - **RESCUE:** If `QuantumTag` packing/unpacking overhead exceeds its bandwidth/literal-coalescing gain vs `PagedU16`, diagnose via Stage 0/2 telemetry and test a single justified structural rescue (e.g., direct `PagedU16` + `FlatComp` in `shared_pool`, or 64-anchor / branchless SIMD mask extraction) within the finite budget.
  - **STOP:** Record exact negative results and physical mechanism without proposing production edits or queuing an i9 run.
- **Budget:** Finite VM execution budget (`<= 25 min` compute total across build, exactness tests, Stage 0 census, Stage 1 screen, Stage 2 confirmation, and Stage 3 rescue if triggered). No physical i9 run queued from this VM diagnostic.
