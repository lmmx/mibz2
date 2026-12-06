claim: default-a5a6a-fast-build
by: claude-code
outcome: done
evidence: docs/notebook/2026-12-02-default-a5a6a-vm-gate/ (raw ab rows, registration, scripts); origin/build/default-a5a6a-fast-v2 ff332dbb (V1, f451359d on 59065a5b) and 6908d990 (V2); corpora/wikidata.bz2 82f65ace; frontier/dead-ends.tsv

**What was asked:** run the frozen `stop_test` on the preserved A6a fast first pass, rebased onto current master, and integrate it if it passes.
**What I found:** the gain is real but misses the frozen bar on one build. Pooled registered runs on a 4-vCPU Xeon VM, Wikidata `mibz2-workers-lazy` CPU ratio:
- Default build: 0.9161 [0.8869, 0.9440] at 1W and 0.9177 [0.8965, 0.9398] at 4W (n = 31). Passes.
- JCC-32B build: 0.9388 [0.8997, 0.9934] at 1W and 0.9415 [0.9058, 0.9840] at 4W (n = 20). Fails the CI-upper ≤ 0.960 bar.

Everything else passes:
- RSS is at most 1.010×, and every guard has `ci_lo` ≤ 1.020.
- Output matches libbzip2's SHA-256 on 42/42 runs (7 corpora, 1 and 4 threads).
- `cargo test --release` has 0 failures.
- The hot loop has the same single stack-argument read as the original build of the prototype, and 0 `vzeroupper`/`ymm`.

An exploratory third run gives V1 −6.6..−7.5% CPU on both builds. V2 moves the fast pass's guard out of `src/runs.rs` and its `unsafe fn front_avx2` into a branch-free check of the exact precondition on the records (`records_injective`, `src/open.rs`). It costs nothing measurable: V2/V1 0.96–1.02.
**Decision:** STOP under the frozen clause 3, with a scoped dead-end row. The claim goes to `blocked`, and `needs_louis` asks whether to adopt V2 under the ordinary `PERFORMANCE-POLICY.md` §2 CI route instead of this claim's frozen 4%-with-margin VM bar. `owned_paths` was narrowed in #2308; `stop_test` is unchanged.
**What's next:** on approval, open V2 (`6908d990`, net diff `src/open.rs`, `src/open/checks.rs`, `src/open/outq.rs`) as a PR and judge it on CI's paired bench under §2. The i9 then sees it at the next release's preflight. Without approval, the claim stays blocked. Its only rescue would be a different mechanism, never a rerun of this gate.
**Caveats:** the VM is noisy: an arm this change never reaches swung CPU to 1.050 [1.012, 1.090]. Four workers stand in for 8W. Miri was not run locally.
**Incidents:** none
**Utility:** 2 | settles the preserved A6a candidate's frozen VM gate with exact evidence, removes its `src/runs.rs`/unsafe-function dependency, and hands the owner one concrete adoption decision.
