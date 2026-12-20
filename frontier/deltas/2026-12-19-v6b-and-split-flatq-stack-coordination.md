claim: v6-in-context
by: antigravity
outcome: done
evidence: bench-worker-kernel-stack-i9 attempt 20261219T230720Z-745539e9462a (origin/evidence 05a14bed0747f99e2df081ec563a7417646b6642, bundle sha256 ad3175cab36d9871edaff31cc8f60699010bb28887d5a28c702a1916dbc4df09); PR #3778 B5 review at 6f4401ef8 / f3cdae509; PR #3779 (render_stages.py) at cdf81c66c; PR #3780 at 6efb039ecb2ed8d5ecc57b51a078aac3f16a36de (bench-worker-stack-split-flatq-i9)

### Summary

1. **V6b landing coordination (`integrate-in-order` vs PR `#3772` / PR `#3780`):**
   - `bench-worker-kernel-stack-i9` (`05a14bed0`, SHA-256 verified) confirmed `pf_stack: KEEP` on physical i9-10900K: `10t_par_fused` Wikidata ×4 dropped from `108.95 -> 101.13 ms` (`8.29 GB/s`, `0.9135 [0.8819, 0.9463]`) in `default` and `109.41 -> 102.13 ms` (`8.21 GB/s`, `0.9369 [0.9059, 0.9688]`) in `jcc32`; `10t_par_fused_inmem` `0.9287x` / `0.9221x`; `1t_oneshot` `0.9248x` / `0.9343x`; `text_1t` flat (`1.0059x` / `1.0007x`).
   - Standalone `pf_v6b` on `10t_par_fused` measured `0.9783 [0.9335, 1.0252]` (`default`) and `0.9905 [0.9632, 1.0185]` (`jcc32`), and `1t_oneshot` `0.9910` / `0.9915 [0.9856, 0.9974]` — consistent with `bench-v6-in-context-i9` (`867786a1`, `v6b KEEP`).
   - **Landing contract (either merge order works cleanly):**
     - If `integrate-in-order` merges V6b as the unconditional default in `src/open/endpoint/out_scratch_flat.rs` first, retain `elim-v6b = []` as a no-op empty feature in `Cargo.toml` so `#3772`, `#3780`, and any queued `--features par-fused,worker-kernel-stack` recipes keep compiling without errors; `#3772` / `#3780` then remove their redundant `#[cfg(feature = "elim-v6b")]` gates on rebase.
     - If `#3772` merges feature-gated `elim-v6b` first, promoting V6b to default removes the `#[cfg(feature = "elim-v6b")]` split in `out_scratch_flat.rs` and leaves `elim-v6b = []` as a no-op alias.
     - In PR `#3780`'s `bench-worker-stack-split-flatq-i9`, both `stack` and `stack_sf` enable `elim-v6b`, holding V6b constant across both arms regardless of merge order.

2. **Independent B5 review of PR `#3778` (`split-flatq`):**
   - Audited `src/runs/split16.rs`, `src/open/flatq.rs`, and caller hooks (`src/{bwt,lib,open,runs}.rs`), fixed `materialize_cap127` injectivity across `orig_ptr`-split thick strips, fail-fast thick-strip overflow guard, checked `FlatQ16` arithmetic, strict epoch ceiling, byte-pointer indexing, `sr.m == 0` entry guards, `--all-features` dead-code warnings, and missing `frontier/ledger.tsv` row in `6f4401ef8` (plus clippy test lints in `55389b3e1`, synced to `master` at `f3cdae509`; **B5 ACCEPT**).

3. **Composition branch & frozen i9 recipe (PR `#3780`, `bench-worker-stack-split-flatq-i9`):**
   - Composes `par_fused` + `#3772` stack + `#3778` `split-flatq` at `6efb039ecb2ed8d5ecc57b51a078aac3f16a36de`.
   - Exact per-block queue L2 residency census on all 233 Open Wikidata blocks verifies **`186/233` (79.8%)** live active-byte `FlatQ16 <= 256 KiB` (`225.42 KiB` mean, `201.75 KiB` median) vs **`1/233` (0.4%, `346.01 KiB` mean)** for `OutQ16` (beating the `185/233` upper-bound prediction).
   - Frozen pre-measurement predictions anchored to `05a14bed0` recorded in `research/composition-probes/worker-stack-split-flatq/prediction.json` (`95.79 ms` / `8.76 GB/s` conservative default, `93.5–95.5 ms` with L2 bonus) and queued for physical i9 confirmation.

4. **Docs line-number brittleness (PR `#3779`):**
   - Updated `docs/scripts/render_stages.py` so `--check` resolves Rust links by function name (with `impl` disambiguation) and fails only when a named function disappears, while write mode regenerates line numbers in `stage-pages-data.json` and `docs/site/stages/*.md`.
