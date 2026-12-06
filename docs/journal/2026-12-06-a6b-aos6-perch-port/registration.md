# Ported A6b endpoint: i9-10900K C6 adoption run (registration)

*Frozen 6 December 2026, before any data on this candidate, under claim
[`a6b-overlay-dict-route-scoped-rescue`](../../../frontier/claims/a6b-overlay-dict-route-scoped-rescue.toml).
This is an adoption registration (RULES C6): one independent review by an agent other than its
author is required before `ready/bench-a6b-aos6-perch` is set, and the claim must be admitted
(`open`) first. Its rules are the claim's stop test: #1795's rule 1 (speed) and rule 2 (calibrated
RSS) unchanged, #1795's rule 3 replaced by the route-scoped guard rule, the per-corpus Open-block
census archived in the bundle. Verdicts are never relaxed after data (C2). #1795's own registration
(`docs/journal/2026-11-30-a6b-overlay-dict-rescue/registration.md`, STOP) is not re-run.*

## 1. What is compared

- **Candidate:** the ready-tagged head of PR #2592: `BASE` plus `src/open/endpoint.rs` and
  `src/open.rs` (doc lines only), described in [README.md](README.md): six-word nodes named by arena
  offset, a register-cached elimination step (`Elim::eliminate`, `#[inline(never)]`), a 1 KiB
  per-byte `u128` dictionary and a 512 B long-word pair cache in place of the 24 KiB zeroed
  `pairs`/`contents` cache; step and band-word counts in test and `census` builds only. No `unsafe`.
- **Control (`BASE`):** `12177e9bfb1fa693dd2c1ffcbf2bba29dcdb3d15`, the candidate's master merge
  base. If master moves before the ready tag, the PR is rebased, and `BASE` is updated in the
  harness and here only if `src/`, `examples/`, `benches/`, `Cargo.*` or `build.rs` changed on
  master; that update is a mechanical re-pin, recorded in the PR, not a change of rule.
- **Source identity (VOID on violation):** clean tracked tree; `BASE` an ancestor of `HEAD`;
  between `BASE` and `HEAD` the only files differing under `src/`, `examples/`, `benches/`,
  `Cargo.toml`, `Cargo.lock` and `build.rs` are exactly `src/open.rs` and `src/open/endpoint.rs`.
  The base is built in an isolated `git worktree`.

## 2. Correctness, environment and codegen identity (VOID if any fails; never STOP)

- **Gate 1 (before queueing, on the PR):** `cargo fmt --check`; `cargo clippy --all-targets
  --all-features -- -D warnings`; all library and integration tests, and the `open::` tests under
  `--features a6b-endpoint-redesign` and `--features census`; CI green at the exact head (Miri
  included; the change adds no `unsafe`). `Endpoint` keeps no new heap (its scratch is the `append`
  stack, as before), and `mux::order_in_edges_costs_nothing_on_full_blocks` holds.
- **Exact output:** untimed `AB_SHA256=1` `ab child` on every cell, both arms, must match C
  libbzip2's byte count and SHA-256 before timing (`parity.jsonl`); every timed row is checked
  against that output and 64-bit hash.
- **Codegen identity:** distinct `base_ab` and `cand_ab` digests. `base_ab` contains
  `<mibz2::open::Kernel>::induced_with::<mibz2::open::endpoint::Narrow>` with instructions > 0 under
  `objdump -d` and neither candidate elimination. `cand_ab` contains, each with instructions > 0
  (paired `nm -p` / `nm -pC`), `<mibz2::open::endpoint::Elim>::eliminate::<false>` and
  `<mibz2::open::endpoint::Elim>::eliminate::<true>`, and no symbol under
  `mibz2::open::endpoint::Narrow`. Disassemblies and `identity.json` are archived.
- **Open-block census:** `examples/census`, built at `BASE` with `--features census`, decodes every
  measured corpus file once (production's lazy worker; admission depends on the block, not the
  driver) and its per-block TSVs and `census.json` (`open_blocks` per corpus) are archived. A count
  that disagrees with the tool's own summary line, or a census built at another commit, is VOID.
- **Prerequisites:** unrestricted 10-core / 20-CPU i9-10900K; `check_no_quota` (fails closed);
  Rust 1.99.1; no `RUSTFLAGS` or `CARGO_PROFILE_RELEASE_*` overrides. Any smoke, non-i9 or
  overridden run is VOID, diagnostic only.

## 3. Grid (#1795's, unchanged)

- `ab run --arms <arm>,<arm>@<cand>`, fresh child processes, 2 s settle, 100 ms prespin,
  `--max-busy 1.5`, `--pin`, machine-state counters, 12 paired rounds alternating order.
- 19 cells: `mibz2-workers-lazy` on `wikidata` (x4) at k = 1, 8; `mibz2` (default) on `wikidata` at
  k = 1, 4, 6, 8, 10; `mibz2` on the six `ab gen` scale-4 guards (`text`, `records`, `random`,
  `runs`, `pattern`, `onebyte`) at k = 1, 8.

## 4. Decision (frozen)

Wall, CPU and RSS ratios are paired geometric means (`cand / base`) with 95% t-intervals
(`mtf_fold.paired_ratio_ci`). PASS iff rules 1 to 3 all hold; otherwise STOP.

1. **Speed** (#1795's rule 1, unchanged).
   - `mibz2-workers-lazy/wikidata/1` wall ≤ 0.970, CI upper < 0.990.
   - `mibz2/wikidata/6` wall ≤ 0.980, CI upper < 0.995.
   - `mibz2/wikidata/8` process CPU ≤ 0.975, CI upper < 0.995.
   - `mibz2/wikidata/8` wall ≤ 1.000, or ≤ 0.985 when worker-bound: the base arm's median over
     rounds of `W/k − S` is positive (`S` the `mibz2-scan` thread's CPU, `W` the summed `mibz2-N`
     worker CPU from `thread_cpu`); a base round lacking either record makes the cell worker-bound
     (the stricter bar).
2. **Calibrated RSS** (#1795's rule 2, unchanged).
   - k = 1 eager cells (`mibz2/<corpus>/1`, all seven corpora): GM ≤ 1.005, **or** median paired
     delta ≤ +256 KiB.
   - `mibz2-workers-lazy/wikidata/1`: candidate floor (minimum over rounds) ≤ base floor + 512 KiB,
     **and** GM ≤ 1.020.
   - Multi-worker cells (k ≥ 4): GM ≤ 1.050 on `random`, `records`, `pattern`; GM ≤ 1.030 on every
     other corpus, `runs/8`, `onebyte/8` and `mibz2-workers-lazy/wikidata/8` included.
   - `k × Δ_w` diagnostic: each cell archives `(cand − base median RSS) / k`; diagnostic only.
3. **Guards, route-scoped** (the claim's stop test, replacing #1795's flat rule 3). The cells are
   #1795's: all 12 guard cells and `mibz2/wikidata/1`, `/4`, `/10`. For each, the Open blocks its
   measured route can reach:
   - **zero** when the cell runs one thread and no run of the cell, either arm, records a worker
     thread in `thread_cpu` (the sequential `Cells` route, `BzReader::new`, which has no Open
     endpoint);
   - otherwise **the corpus's census count**, whatever the plan (lazy or eager), the stricter
     reading. A cell of two or more threads always takes the census count, even when its runs
     record no worker thread (C6 review correction, [review.md](review.md)). The cell's arm,
     requested threads and observed CPUs are archived beside the count.

   A cell with a positive count keeps #1795's bar: wall GM ≤ 1.010. A cell with zero is a
   **layout sentinel**: it fails only if its paired wall CI lower bound exceeds 1.000 **and** its
   GM exceeds 1.020.

`mibz2-workers-lazy/wikidata/8` carries rule 2 only, as in #1795. Archived diagnostics per cell:
median-of-ratios RSS, position-stratified intervals, bootstrap median CI, parsed worker-thread CPU
ratio, the base station gap, and the route facts above.

## 5. Expected effect (stated before data, deciding nothing)

The i9 probe (`research/composition-probes/a6b-aos6fp-ship-i9`) measured the endpoint's matched
effect at 2.2-2.8% of one-worker wall for 3.9% fewer instructions, and 0.981-0.982 whole-decoder
wall at 10 and 20 threads. This port saves 3.3% of instructions at one lazy worker (README.md). The
rule-1 bars sit near or beyond that expectation, so STOP is a live outcome.

## 6. Outcomes

- **PASS:** the PR merges into master once CI (Miri included) is green on the exact head and the
  review has no open objection; ledger row, delta, claim done.
- **STOP:** not merged; a scoped `frontier/dead-ends.tsv` row cites the bundle on
  `origin/evidence`. Never re-run unchanged.
- **VOID:** fix the failed prerequisite and re-run under a new ready tag, with a delta saying why.

## Harness

`bench/a6b_aos6_perch_i9.py` (`run OUT` / `score OUT`) and its tests
`bench/test_a6b_aos6_perch_i9.py`; recipe `just bench-a6b-aos6-perch` (`.just/a6b-aos6-perch.just`),
submitted with `just submit bench-a6b-aos6-perch`. The harness is #1795's
(`bench/a6b_overlay_dict_i9.py` at `2a9ba07b`) with `BASE`, the identity symbols, the census and
rule 3 changed; the grid, rules 1 and 2 and every VOID check are as there.
