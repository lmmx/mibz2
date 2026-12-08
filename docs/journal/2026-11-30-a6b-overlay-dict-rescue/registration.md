# Combined A6b overlay-dict rescue: i9-10900K C6 adoption run (registration)

*Frozen 30 November 2026, before any data on the combined candidate, under claim [`a6b-overlay-dict-rescue`](../../../frontier/claims/a6b-overlay-dict-rescue.toml). This is an adoption registration (RULES C6): one independent review by an agent other than its author is required before `ready/bench-a6b-overlay-dict` is set. Its decision rules are the claim's frozen `stop_test`; where the claim left a cell or a term undefined, section 4 fixes it here, before data, and says so. Verdicts are never relaxed after data (C2). `#1328`'s STOP stands and `#1328` is not re-run: this is a distinct candidate, measured against master.*

## 1. What is compared

- **Candidate:** the ready-tagged head of this registration's PR: `BASE` plus `src/open.rs` (9 lines: route induced Open blocks with at least 64 thick strips to `induced_overlay_aos`) and `src/open/endpoint.rs` (`#![forbid(unsafe_code)]`, `mod overlay_aos`). Source applied unchanged from `origin/build/a6b-post1328-residual` (`37a2a37a` + `d990b66d` + `7ff8ce27`'s tests):
  - the A6b endpoint elimination and dictionary on a 32-byte array-of-structs overlaid in the existing `edges` scratch (`37a2a37a`, `#1328`'s implementation): 0 B extra `Endpoint` heap;
  - per-`ch` disjoint L1d dictionary tables inside `edges[0..4096]` (13 KiB: `two_byte[256]`, key-in-slot `short_tab[512 x 4 u32]`, `long_tab[1024]`) plus a one-entry `(last_nwd, last_code)` cache;
  - O(1) four-word sampled hashing for long words (at least 17 bytes), keeping full byte-equality verification;
  - single-pointer `DictCtx` with outlined `push_short` / `resolve_ge8`, one `dest.reserve(total_len + 1)` in `append_fast`, and zero-bounds-check `chunks_exact` setup.
- **Control (`BASE`):** `2a36ec3b7a0ad09cfb6426953d51058bc4dc9eb4`, the candidate's master merge base (post-`#1775`, the bounded-slab four-lane forward walk as default). If master moves before the ready tag, the PR is rebased and `BASE` updated in the recipe and here only if `src/`, `examples/`, `benches/`, `Cargo.*` or `build.rs` changed on master; that update is a mechanical re-pin, recorded in the PR, not a change of rule.
- **Source identity (VOID on violation):** clean tracked tree; `BASE` an ancestor of `HEAD`; between `BASE` and `HEAD`, the only files differing under `src/`, `examples/`, `benches/`, `Cargo.toml`, `Cargo.lock` and `build.rs` are exactly `src/open.rs` and `src/open/endpoint.rs`. The base is built in an isolated `git worktree`.

## 2. Correctness, environment and codegen identity (VOID if any fails; never STOP)

- **Gate 1 (before queueing, on the PR):** `cargo fmt --check`; `cargo clippy --all-targets -- -D warnings`, also with `forward-anchor-lanes`, `census` and `induction-trace`; all library and integration tests; Miri with 0 UB on `open::endpoint::tests::miri_a6b_overlay_aos` and `open::endpoint::overlay_aos::overlay_tests::miri_a6b_overlay_aos_dict_edge_cases` (CI's `cargo miri test --lib -- miri_` selects both); `Endpoint::scratch() == 0` and no `edges` growth (the overlay lives inside the existing `arena_words` allocation).
- **Exact output:** untimed `AB_SHA256=1` `ab child` on every cell, both arms, must match C libbzip2's byte count and SHA-256 before timing (`parity.jsonl`); every timed row is checked against that output and 64-bit hash.
- **Codegen identity:** distinct `base_ab` and `cand_ab` digests. `base_ab` contains no symbol under `mibz2::open::endpoint::overlay_aos::`. `cand_ab` contains, each with instructions > 0 under `objdump -d` (paired `nm -p` / `nm -pC`): `overlay_aos::elim_aos::<131072, false>`, `overlay_aos::setup_aos::<131072>`, `overlay_aos::dict_aos::<131072>`, `<overlay_aos::DictCtx>::push_short`, `<overlay_aos::DictCtx>::resolve_ge8`. Disassemblies and `identity.json` are archived.
- **Prerequisites:** unrestricted 10-core / 20-CPU i9-10900K; `check_no_quota` (dictionary-safe, fails closed); Rust 1.99.1; no `RUSTFLAGS` or `CARGO_PROFILE_RELEASE_*` overrides. Any smoke, non-i9 or overridden run is VOID, diagnostic only.

## 3. Grid

- `ab run --arms <arm>,<arm>@<cand>`, fresh child processes, 2 s settle, 100 ms prespin, `--max-busy 1.5`, `--pin`, machine-state counters, 12 paired rounds alternating order.
- 19 cells: `mibz2-workers-lazy` on `wikidata` at k = 1, 8; `mibz2` (default) on `wikidata` at k = 1, 4, 6, 8, 10; `mibz2` on the six `ab gen` scale-4 guards (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) at k = 1, 8.

## 4. Decision (frozen; claim `stop_test` clause 2)

Wall, CPU and RSS ratios are paired geometric means (`cand / base`) with 95% t-intervals (`mtf_fold.paired_ratio_ci`). PASS iff rules 1 to 3 all hold; otherwise STOP.

1. **Speed.**
   - `mibz2-workers-lazy/wikidata/1` wall ≤ 0.970, CI upper < 0.990.
   - `mibz2/wikidata/6` wall ≤ 0.980, CI upper < 0.995.
   - `mibz2/wikidata/8` process CPU ≤ 0.975, CI upper < 0.995.
   - `mibz2/wikidata/8` wall ≤ 1.000, or ≤ 0.985 when worker-bound. *Fixed here:* worker-bound means the base arm's median over rounds of `W/k − S` is positive, where `S` is the `mibz2-scan` thread's CPU and `W` the summed `mibz2-N` worker CPU from `ab`'s `thread_cpu` (`bench/station_ledger.py`'s station gap). If any base round lacks a scanner or worker record, the cell is treated as worker-bound (the stricter bar).
2. **Calibrated RSS** (`docs/notebook/2026-11-28-rss-bound-calibration.md` §5; `docs/notebook/2026-11-30-explore-lanes-rss-mode-timing/`).
   - k = 1 eager cells (`mibz2/<corpus>/1`, all seven corpora): GM ≤ 1.005, **or** median paired delta ≤ +256 KiB.
   - `mibz2-workers-lazy/wikidata/1`: candidate floor (minimum over rounds) ≤ base floor + 512 KiB, **and** GM ≤ 1.020.
   - Multi-worker cells (k ≥ 4): GM ≤ 1.050 on `random`, `records`, `pattern`; GM ≤ 1.030 on every other corpus. *Fixed here:* the claim named `wikidata`/`text` at 1.030 and the three high-variance guards at 1.050 but left `runs`/8, `onebyte`/8 and `mibz2-workers-lazy/wikidata/8` unnamed; they take the tighter 1.030.
   - `k × Δ_w` diagnostic: each cell archives `(cand − base median RSS) / k`; diagnostic only.
3. **Guards:** wall GM ≤ 1.010 on all 12 guard cells and on `mibz2/wikidata/1`, `/4`, `/10`.

*Fixed here:* `mibz2-workers-lazy/wikidata/8` carries rule 2 only. The claim's stop test sets no speed bar on it (the earlier registration's CPU bar on that cell is not carried over), and it is reported diagnostically.

Archived diagnostics per cell: median-of-ratios RSS, position-stratified intervals, bootstrap median CI, parsed worker-thread CPU ratio and the base station gap.

## 5. Outcomes

- **PASS:** the PR merges into master once CI (Miri included) is green on the exact head and the review has no open objection; ledger row, delta, claim done.
- **STOP:** not merged; a scoped `frontier/dead-ends.tsv` row cites the bundle on `origin/evidence`. Never re-run unchanged.
- **VOID:** fix the failed prerequisite and re-run under a new ready tag, with a delta saying why.
