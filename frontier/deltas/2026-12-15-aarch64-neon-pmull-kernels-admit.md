claim: aarch64-neon-pmull-kernels
by: claude-code
outcome: done
evidence: origin/master 9609e3ae51; origin/build/aarch64-neon-pmull ba4afe1992 (cherry-picks with zero conflicts); docs/journal/decisions.md 2026-12-15 (#3389); hold/u10-one-thread-port-production 751ad985 (parked, owned_paths includes src/lib.rs); PR #3047 files

**What was asked:** `take one` under the owner's overnight delivery direction of 15 December (#3389), whose sixth preference is this claim: recover the preserved NEON/PMULL implementation, update it against master, and advance it through correctness and native (never emulated) performance validation. Preferences 1, 4 were taken or reserved by peers; preference 2 (`python-zero-extra-copy`) refuses acquisition on its standing packaging `needs_louis`; preference 3 (`low-thread-open-unification`) is refused because the parked #3047 lease reserves `src/lib.rs` and `src/read.rs`. I acquired this one with `claim --consolidate`.

**What I found:** every reason the 1 December consolidation gave for staying at `idea` is gone except one path. Open claims are 23 of 25. `src/parallel.rs` is not held. `ba4afe19` still cherry-picks onto `9609e3ae` with no conflict. The missing native timing path can be supplied by a dedicated workflow on GitHub's `ubuntu-24.04-arm` runners (the repository is public, so they are available), which runs the frozen stop test's clause 2 with `examples/ab.rs` (Linux only: it pins threads with `sched_setaffinity`), plus native tests on `macos-15` Apple Silicon. The remaining obstruction is `src/lib.rs`: `Kernels` lives there, and the parked #3047 reservation (owner preference 1, +60/-6 in `src/lib.rs`, in decode routing rather than `Kernels`) holds the file.

**Decision:** admit (idea to open), with the frozen `stop_test` and `done_when` unchanged and a dated note on the claim. Integration waits on the `src/lib.rs` reservation; native validation of the preserved candidate does not, and runs as a bounded investigation whose write surfaces are its research root and the new workflow.

**What changed:** `frontier/claims/aarch64-neon-pmull-kernels.toml` (`status = "open"`, admission note); this delta.

**What's next:** native correctness, SHA-256 parity against libbzip2 on all seven corpora, and the paired `mibz2` against `mibz2-scalar` run on `ubuntu-24.04-arm`; an independent adversarial B5 review of the new `unsafe` sites; then the ordinary claim and integration as soon as `src/lib.rs` is free.

**Caveats:** the u8 symbol handover (`decoder-composition--u8-handover-production`, live) would change the symbol width that `mtf_neon` and `front_neon` read. If it reaches production first, those two kernels are re-ported or held back while the width-independent CRC and RLE1 kernels proceed alone, as the stop test allows.

**Incidents:** none.
**Utility:** 2 | It moves a preserved, emulator-verified implementation onto a native measurement path and records the one real obstruction.
