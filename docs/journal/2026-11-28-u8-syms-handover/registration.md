# Compact `u8` symbol handover (`SymBuf`: `u8` + sparse `pos256`): i9-10900K adoption run (registration)

*Frozen 28 November 2026, before any workstation data, under the claim [`u8-syms-handover-build`](../../../frontier/claims/u8-syms-handover-build.toml). This is an adoption registration (RULES C6). It decides whether the internal compact `SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` handover path merges into the default decoder. C2 is never relaxed after the data is seen.*

## 1. What is compared

- **Candidate:** the ready-tagged commit of this registration's PR (`HEAD`). It replaces the internal `Vec<u16>` scanner-to-worker symbol handover with a unified `pub(crate) struct SymBuf { bytes: Vec<u8>, pos256: Vec<u32> }` (`EOB` implicit at `bytes.len()`, `255u8` placeholder at `pos256` indices, zero `pos256` allocation for `n_in_use <= 255`) while keeping public `block::Symbols`, `block::read_item`, and `stream::Scanner::next` 100% semver-compatible:
  - **Station `S` (`src/huff.rs`, `src/block.rs`):** `decode_run_compact` / `decode_runs_compact_bmi2` stages `u8` symbols in a `1 KiB` L1d-hot chunk (`#![forbid(unsafe_code)]` preserved in `src/huff.rs`, `0 vzeroupper`), cutting output traffic and RFO cache-line fills by half.
  - **Shared pool / L3 (`src/parallel.rs`, `src/stream.rs`, `src/read.rs`, `src/lib.rs`):** a single `free_syms: Vec<SymBuf>` pool reserves `MAX_SYMS` bytes (`879 KiB`) per slot instead of `1.72 MiB`, shrinking actively ping-ponged handover traffic by `~50%` and cutting 8W peak RSS (`VmHWM`).
  - **Station `W` (`src/runs.rs`, `src/runs/fold.rs`, `src/mtf.rs`, `src/open.rs`):** `runs::front_avx2_u8` Pass 1 uses two 32-byte loads + `vpandn`/`vpcmpeqb`/`vpmovmskb` (`0 vpermq`, `0 vpack*`, `0 vptest`); `mtf_avx2_compact` iterates contiguous `&bytes[cur..pi]` slices between sorted `pos256` positions with zero per-symbol `eob`/`256` checks in the hot loop.
- **Control:** `BASE = 60db33374e26c826573294f03c9bcd409a935f90`, master when this registration was frozen.
- **Source integrity & shallow-safe isolation (VOID if violated):**
  - The recipe refuses to run unless the checkout has no tracked changes (`git status --porcelain --untracked-files=no`), `BASE` is an ancestor of `HEAD` (on a `--depth 1` shallow checkout, `BASE` is fetched alone at depth 1 and ancestry is skipped and recorded in `provenance.json`), and the only changed files under `src/`, `examples/`, `benches/`, `Cargo.toml`, `Cargo.lock`, and `build.rs` are the 15 registered `src/` candidate files.
  - Control is built from a detached `git worktree` at `BASE` kept alive until the `finally:` cleanup block; candidate is built from `HEAD`; both build with `--release --locked` into isolated `CARGO_TARGET_DIR`s (`target-base` and `target-cand`).

## 2. Correctness, environment, and identity (VOID if any fails; never STOP)

- **Host & toolchain:** Louis's physical Intel Core i9-10900K (unrestricted 10 physical cores / 20 CPUs, `os.sched_getaffinity(0)` equal to all 20 CPUs), `rustc 1.99.1`, no CPU quota (`ab env --facts` checked via dict/scalar-safe `check_no_quota` both at runtime and during `score_dir`), and baseline x86-64 codegen (`RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, and all `CARGO_PROFILE_RELEASE_*` variables unset).
- **Distinct binaries:** `base-ab` and `cand-ab` SHA-256 digests must differ (`distinct_binaries == true`), enforced at build time and re-checked in `score_dir`.
- **Codegen identity:** archived disassemblies (`objdump -dC`) confirm:
  - Candidate `decode_runs_compact_bmi2` emits BMI2 shifts (`shlx`/`shrx`) with `0 vzeroupper`.
  - Candidate `runs::front_avx2_u8` emits `0 vpermq`, `0 vpack*`, and `0 vptest` (whereas control `runs::front_avx2` emits `vpermq`, `vpack*`, and `vptest`).
- **Exact parity (`AB_SHA256=1`):** before any timed sample, every `(corpus, threads, arm)` cell runs untimed with `AB_SHA256=1` in both `base` and `cand` arms and must match independent C `libbzip2` (`bz2.open`) byte count and SHA-256, plus establish the 64-bit stream hash verified on every timed sample.

## 3. Grid

- **Pairing:** `ab run --arms <arm>,<arm>@<cand>`, fresh process per sample, `--settle 2` (2 s settle per `i9-clock-modes` verdict `d5658cfb`), `--prespin-ms 100`, `--max-busy 1.5`, `--pin` on physical core 0's first CPU, `--machine-state` counters.
- **Rounds:** `12` paired alternating rounds per cell (`ab`'s `arm_order` rotates arms each round, 6 base-first and 6 cand-first).
- **Wikidata ×4** (`0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, 839 MB):
  - Primary multi-thread cells: `6T` and `8T` under BOTH `mibz2` (default) and `mibz2-workers-lazy` (4 cells).
  - Scaling/RSS cells: `1T`, `4T`, and `10T` under `mibz2` (3 cells).
- **Guard corpora (`ab gen` scale 4):** `text`, `random`, `records`, `runs`, `pattern`, and `onebyte`, each at `1T` and `8T` under `mibz2` (12 cells).
- **Size:** 19 cells × 12 paired rounds × 2 arms = 456 timed processes (~18–22 minutes on i9-10900K, under PERFORMANCE-POLICY.md §4a's 30-minute threshold).

## 4. Decision (frozen verbatim from `u8-syms-handover-build.toml`)

Per cell, wall ratio and `mibz2-scan` CPU ratio (parsed from `ab`'s `thread_cpu` field on multi-thread `wikidata-x4` cells) are the paired geometric mean `cand / base` with 95% t-interval (`mtf_fold.paired_ratio_ci`). Peak RSS ratio is the median of paired `rss_kb` (`VmHWM`) ratios `cand / base`. The verdict is **PASS** iff all three criteria hold (and all VOID guards pass); otherwise **STOP**:

1. **Primary `wikidata-x4` multi-thread (`6T` and `8T`, both `mibz2` and `mibz2-workers-lazy`):**
   - For each arm (`mibz2` and `mibz2-workers-lazy`), at least one of `6T`/`8T` achieves paired wall ratio `<= 0.985` with 95% upper CI `< 1.000`, AND the other of `6T`/`8T` achieves paired wall ratio `<= 0.995`.
   - `mibz2-scan` CPU paired ratio `<= 0.970` on `6T` and `8T` for both `mibz2` and `mibz2-workers-lazy`.
2. **Peak RSS (`VmHWM`):**
   - `wikidata-x4` `8T` (`mibz2` and `mibz2-workers-lazy`): median paired peak-RSS ratio `<= 0.975` (`>= 2.5%` reduction).
   - All other cells (`1T, 4T, 6T, 10T` wikidata and all guard cells across all 7 corpora): median paired peak-RSS ratio `<= 1.005`.
3. **Guard corpora (`text`, `random`, `records`, `runs`, `pattern`, `onebyte` at `1T` and `8T`):**
   - Zero regressions: paired wall ratio `<= 1.010` on every guard cell.

`--smoke` runs are diagnostic-only and ALWAYS score **VOID** (both at runtime and under `score`).

## 5. What each outcome does

- **PASS:** the `u8-syms-handover-build` PR merges into the default decoder under exact-head CI, Miri, and B5 review gates, with delta and `frontier/ledger.tsv` row.
- **STOP:** revert/close unmerged and record a scoped dead-end row in `frontier/dead-ends.tsv` preserving this i9 evidence (C2).
- **VOID:** fix the failed prerequisite and rerun at a new ready tag, noting the cause in a delta.
