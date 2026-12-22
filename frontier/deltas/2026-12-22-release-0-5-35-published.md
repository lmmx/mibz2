claim: release-0-5-35
by: release-0-5-35
outcome: partial
verdict: published
evidence: [Deploy Release run 51040107778](https://github.com/lmmx/mibz2/actions/runs/51040107778), [tag CI run 51040773463](https://github.com/lmmx/mibz2/actions/runs/51040773463), preflight receipt `receipts/bench-release-preflight/20261222T102732Z-908b157b4809` (bundle `release-preflight/20261222T102738Z.tar.gz` at 4a8254f1, SHA-256 3da71657c204c67d8eb207049a6a0d8b75dbdf869d6ef52c63cab60f4b623f99, checked), [gate (b) r2 readback](2026-12-21-release-0535-gate-b-r2-readback.md), [retuned sweep readback](2026-12-22-release-0535-retuned-sweep-readback.md)

# 0.5.35 published

The release chain (#3876) set the §3.5 preflight's ready signal for the candidate f90814c8. The preflight came back VALID PASS. A hand-dispatched reconcile (the 15-minute schedule had not run since 08:52Z) committed its receipt (82331435), ran Deploy Release's verifier, which allowed the release, and dispatched Deploy Release with `bump=patch`. Deploy Release tagged `v0.5.35` and `py-0.5.35` at de62367f42d7912b58bc93cbffe32e556aa2a11a and synced master (6165d0e8).

- **Published:** the tag's CI put 0.5.35 on crates.io (11:05Z) and on PyPI: five wheels (macOS x86_64 and arm64, manylinux x86_64 and aarch64, Windows x64) and the sdist, the same set as 0.5.34. docs.rs serves `mibz2/0.5.35`.
- **Tag CI:** both macOS wheel jobs were first cancelled for lack of runners, so PyPI's `Release` job was skipped. `rerun-failed-jobs` rebuilt them and published to PyPI.

## Gates

- **(a) composition:** the factorial's guardrail follow-up returned RESOLVED_PASS (#3863).
- **Route proof:** `tests/kernel_routes.rs` (`kernel-hits` feature) asserts which kernels each shipped route runs.
  - in-memory reader: R+B+S+M;
  - streaming reader: R+B+S, since its sequential scanner leaves the magic scan nothing to replace;
  - `decode_parallel`: 0.5.34's Program capture and deferred tour with B and M.
- **B5:** independent reviews of R, B, S, M and `worker-kernel-stack`, archived under `docs/journal/2026-12-21-release-0535-b5/`. N1 to N3 fixed before release.
- **Breadth, parity, malformed input, fuzz-smoke, Miri and the #3820 asm parity:** passed on the default build (release PR #3858).
- **(b) per API, registered before data:** the first run was a VALID FAIL (#3866): replacing `decode_parallel`'s tour cost 5.3%. Per the owner's decision, the tour was restored and gate (b) re-registered. The r2 run at 11f684fc PASSed, Wikidata x4 at 10 unrestricted threads against 0.5.34:
  - in-memory lent 0.927 [0.896, 0.960], the required gain;
  - in-memory read 0.952 [0.926, 0.978];
  - streaming read 0.958 [0.922, 0.997];
  - `decode_parallel` 0.994 [0.975, 1.014];
  - file to file through `decode_parallel` 0.991 [0.986, 0.997].

  No route regressed beyond its interval. These figures predate #3873.
- **§5c:**
  - The sweep at 7dd82f53 (the candidate's worker-cost inputs) adopted lazy 6/24 at exactly 10 unpinned threads: Wikidata x4 0.984 [0.980, 0.989] of 8/32. It shipped as a C6 adoption in #3873, with an independent review that raised no objection.
  - The sweep on the retuned candidate (`bench-recalibrate-0535-retuned`, f90814c8, registered before data in #3874) adopted nothing. The release chain and Deploy both accepted it.
- **Owner decision on gate (b):** arm without re-running gate (b) on the retuned candidate. The final preflight must pass on the exact candidate, streaming guardrails included.
- **§3.2 paired CI Benchmark** at f90814c8 against v0.5.34: run 50970119950, success.
- **§3.5 preflight**, the released code against v0.5.34: VALID PASS.
  - It measures the streaming reader, pinned, one copy per corpus.
  - Wikidata: 0.899 [0.884, 0.914] at 1 thread, 0.996 at 2, 0.911 [0.886, 0.936] at 4, 0.968 [0.959, 0.978] at 8, 0.995 [0.972, 1.020] at 10, and 0.984, 1.009 and 1.008 at 12, 16 and 20 threads.
  - No corpus or thread count lies wholly above 1. Text at 10 threads is 1.012 [0.998, 1.026].
  - Wikidata peak RSS is 1 to 3% lower at 2 threads and above.
  - Pinned at 10 threads runs 7 workers, so the preflight does not measure the retuned unpinned cell; the sweeps do.

## Release notes

release-plz reads `Changelog-` trailers only from commits whose subject is a conventional commit. #3858's subject (`Release 0.5.35: …`) is not one, so the generated section carried only #3873's line. #3885 adds the S* entry:
- the gate (b) figures, marked as measured before the worker-count change;
- the preflight's streaming figures;
- the which-API table moved to 0.5.35 against 0.5.34.

The GitHub release body is updated to match after it merges.

## §3.3 feature retention review

- **Promoted to default in 0.5.35:**
  - `retained-ranks`, `atlas-elim-bm8`, `atlas-settle-v6` and `atlas-magic-avx2`;
  - `worker-kernel-stack` (with its members `elim-v6b`, `spell-inline-long`, `wire-branchless` and `chase-wide-const-bits`).

  They stay as features: `--no-default-features --features out-scratch-flat,par-fused` builds the 0.5.34 path for the fallback tests.
- **Added:** `kernel-hits`, a diagnostic that is never on by default and compiles to nothing when off. Retained for `tests/kernel_routes.rs`.
- **Candidates for removal, each in its own PR, not this release's:**
  - `elim-pair33` (P) and `spell-xmm8` (X): their retention note says "retain until the factorial's frozen confirmation run is read", and it has been read (#3863), which excluded both;
  - `atlas-fused-seal-wire` (F): measured +1.75% / +2.09% on the i9;
  - `atlas-elim-v6c` (D9) and the research bundle `atlas-stack`: no shipped route uses them.

  Nothing is removed automatically.
- **Unchanged:** every other research feature; none of their reasons depends on this release.

## Incidents

- **Frozen `stop_test`:** the first gate (b) queue PR edited the claim's frozen `stop_test`, which CI refused. The release branch needed a second push.
- **Refusals, both re-signalled:**
  - both 0.5.35 runs at 34511bb were refused because the pin carried no live row;
  - the first r2 signal was refused because it reached the check before recipe validation finished.
- **Sweep setup failure:** the fresh sweep at be447b48 failed in setup on a stale scratch worktree (fixed in #3870). The workstation won't re-run an attempted pin, so it ran at 7dd82f53.
- **Flaky test and a cancelled run:** the known flaky `settle_zero_samples_only_before_the_first_run` failed once on the candidate. Re-running it cancelled master's Test run 50935713082, which I then re-ran.
- **Release-chain test:** its test asserted that the committed declaration is always empty, which is incompatible with arming under §3.6. Fixed in #3876: an armed declaration must now be valid.
- **Scheduler and runners:** the scheduled reconcile was delayed, so the chain was run by hand twice. Many macOS jobs were cancelled for lack of runners and re-run.

## Open

- **History runs (§5):** the four rows are queued on master (#3883) for v0.5.35 (de62367f) against 0.5.34. Their ready signal waits on `ab-recipe-validation`, which is backed up on runners. Then their readback and the live History check.
- **Release notes:** the #3885 merge and the GitHub release body.
- **Claim:** the claim close.
