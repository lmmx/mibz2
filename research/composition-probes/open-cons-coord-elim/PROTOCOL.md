# Protocol: Construction Without Placeholder Pieces or Word Copying (Neon 5 vs Carbon 5)

- **Claim ID:** `decoder-composition--open-cons-coord-elim`
- **Baseline:** `origin/master` @ `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33 `Kernel::induced_out_scratch_flat`, `OSF`)
- **Swarm:** Owner-directed preference swarm 6 (rank 2, Session 3 of 6)
- **Safety:** Safe Rust only (`#![forbid(unsafe_code)]`) for all prototypes; zero `src/` edits; all prototypes live under `research/composition-probes/open-cons-coord-elim/`.

## Designs Under Test

1. **Stock (`OSF`, baseline):** Unmodified `src/open/endpoint/out_scratch_flat.rs` (`FlatSliceElim` with explicit thin-gap nodes, 16-byte `Narrow` nodes, immediate byte copying via `FlatSlice::put`, un-deduplicated short words, 1024-entry `LONG` dedup).
2. **Neon 5 (`CoordLazy`, Coordinate-Only Strip Elimination + Lazy Word Build + Short-Word Dedup):**
   - Strip all word tracking and byte copying out of Rauzy elimination (compact coordinate-only node arena, no `FlatSlice` tape writes during elimination).
   - After elimination, materialize only the surviving terminal words lazily from the original thick strips, deduplicating both short (`< 16 B`) and `LONG` (`>= 16 B`) words into L1-resident `inline16` + `spelling`.
   - Measure structural census: unique `(start_strip, len)` keys vs unique words, short-word table shrinkage, and exact materialization cost.
3. **Carbon 5 (`ConsUntagged` and `ConsImplicitGap`, Uniform Untagged Cons-Cell Elimination + Implicit-Gap Skipping):**
   - **Arm C5a (`ConsUntagged`):** Replace `FlatSlice` byte copying and `endpoint.rs`'s branchy inline-vs-DAG dispatch with uniform untagged 8-byte `(left: u32, right: u32)` cons cells written branchlessly into dead `edges` (0 intermediate byte copies, 0 tag branches). Flatten only surviving bands once at seal (with optional memoization & short/long dedup).
   - **Arm C5b (`ConsImplicitGap` / `SkipGap`):** Test eliminating or bypassing dummy thin-gap placeholder nodes (`word == 0`) via implicit gap tracking / coordinate subtraction on top of uniform cons cells, measuring whether gap-skipping beats explicit gap nodes without balanced-tree overhead.
4. **Hybrid (if indicated by Stage 1 census):** Combine the strongest elements of Neon 5 and Carbon 5 (e.g., uniform untagged cons-cell elimination + short-word deduplication + implicit-gap handling).

## Frozen Kill Rule (Frozen Before Any Timing)

All timings are measured on the VM across BOTH:
- `default` (`cargo build --release`)
- `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" cargo build --release`)

and across BOTH:
- **Wikidata:** pinned `wikidata.bz2` (233 Open blocks / 431 total blocks, SHA-256 `82f65ace...`)
- **Non-Wikidata:** `rust_src.bz2` (concatenated repo `.rs` source files compressed with `bzip2 -9`) and `docs_md.bz2` (concatenated repo `.md` docs compressed with `bzip2 -9`).

Every cost is charged, including setup, scratch initialization/reset, word materialisation, deduplication, sealing, and fresh output memory.

### Decision Gates
1. **Correctness & Safety (hard gate):** Any byte mismatch vs `Stock` / `bzip2`, CRC mismatch, malformed-input discrepancy, or `unsafe` code immediately disqualifies the arm.
2. **Stage Gate (induction + word materialisation + sealing):** On Wikidata (233 Open blocks, paid induction + sealing), an arm is **KILLED** if its median stage time fails to beat `Stock` (`OSF`) by at least **15.0%** (`ratio <= 0.850`) on **BOTH** `default` and `JCC-32B` builds.
3. **Whole-Decoder & Non-Wikidata Transfer Gate (required to clear for i9):** The winning design is **KILLED** (do NOT register an i9 run) if in paid end-to-end decoding (including setup and fresh output memory) it fails to achieve:
   - **>= 3.0% whole-decoder speedup (`ratio <= 0.970`)** on Wikidata on **BOTH** `default` and `JCC-32B` builds;
   - **<= 2.0% regression (`ratio <= 1.020`)** on non-Wikidata (`rust_src.bz2` and `docs_md.bz2`) on **BOTH** `default` and `JCC-32B` builds;
   - **<= 5.0% peak RSS increase** (`VmHWM`).

Only if a design clears ALL gates will an i9 cooperative run be considered/registered.

## Cross-Session Composability Assessment

Explicitly evaluate and report whether the winning design makes:
- **Session 4 (merge unsplit runs before construction)** easier or harder to combine;
- **Session 5 (build the structure backwards)** easier or harder to combine.
