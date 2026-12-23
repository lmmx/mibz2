claim: aarch64-neon-pmull-kernels
by: claude-code
outcome: partial
evidence: PR #3397 (frontier/aarch64-neon-pmull); Actions run 49436019469 (ubuntu-24.04-arm), raw records in research/composition-probes/aarch64-native-validation/run-49436019469/; investigation decoder-composition--aarch64-native-validation

**What was asked:** carry the preserved NEON/PMULL kernels (owner preference 6, #3389) through correctness and native performance validation towards production.

**What happened:** `ba4afe19` was rebased cleanly onto master and validated on real Arm hardware, never under emulation.
- **Native correctness.** SHA-256 parity against libbzip2 holds on all seven corpora at 1T and 4T, for both the detected and the scalar kernels.
- **Frozen stop-test clause 2: PASS.** Every corpus at 1T has a wall 95% CI upper bound of at most 0.900. Wikidata 1T is 0.479 (2.09x faster) and text 1T is 0.701. No cell is slower, and 1T peak RSS is at most 1.0032.
- **Miri.** On the aarch64 target with `+aes`, it passes the PMULL CRC, the NEON RLE1 and the NEON runs-front tests.
- **x86_64.** Release tests pass and clippy is clean; there is no x86_64 codegen change.
- **Issues the native runs exposed, none of them in a kernel's output:**
  - a ledger test assumed only AVX2 reserves +64;
  - a quota test assumed Linux implies x86_64;
  - Miri cannot interpret the aarch64 prefetch asm;
  - four x86-only examples raised dead-code lints;
  - the runner lacked `lbzip2`.
  Each is fixed.

**Not yet done:**
- An independent adversarial B5 review of the new `unsafe`. It is requested on #3397.
- Native tests and Miri green at the final head.
- The ordinary claim, which is refused while `src/lib.rs` is held by `u10-one-thread-port-production` (live to 09:09Z). `Kernels` must change there.

**Reported for weighing:** at 4T, peak RSS is up for text (+10.6%) and Wikidata (+8.9%), beside wall reductions of 22% and 42%.

**Next:** after the review and the `src/lib.rs` release, take the ordinary claim, rebase onto master, check the exact head and merge, so the kernels reach the next release (0.5.28 or 0.5.29).

**Incidents:** none. One self-inflicted mistake: a mistyped checkout detached the working tree mid-Miri. It was caught at once, and that Miri run was repeated on the candidate.
**Utility:** 3 | A >2x single-thread Wikidata gain for every Apple Silicon and Graviton user, natively measured, behind one review and one path release.

**Handoff (02:5xZ):**
- `src/lib.rs` was freed when #3047 merged (01:41Z). This session took PR #3397's integration (`take-review`) and made the change x86_64-invisible: the `neon`/`pmull` fields of `Kernels` now exist on aarch64 only. The release `ab` disassembly is identical to master's once addresses are normalised.
- PR #3397 was all green at `bff7f019`, including native tests on ubuntu-24.04-arm and macos-15, the aarch64 Miri job, x86 Miri, rust, the x86 bench and the wheels.
- **The one remaining gate is an independent adversarial B5 review** of the new `unsafe` in `src/{crc,mtf,runs,rle}.rs` and of the aarch64-only `Kernels` invariant. No reviewer arrived before the swarm's custody deadline, so the integration is parked with `yield-review`.
- Next participant: run `take-review aarch64-neon-pmull-kernels --pr 3397 --head <exact head>`, obtain the independent review (`Verdict:` plus `Reviewer instance:`), then merge under the exact-head gates with an explicit squash message. A release after 0.5.28 then ships it. 0.5.28's candidate was already pinned at `2a34e816`.
