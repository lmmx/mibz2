claim: release-0-5-28
by: claude-code
outcome: blocked
evidence: attempt `bench-release-preflight/20261215T023342Z-839a0b34167a` (queued at 839a0b34, candidate bb6d710c4fd85d3ce86f38f2e301868ea7b6a72a against py-0.5.27 ea0bbacc1cbfcb5c03529b6dd688798c67143fc4); evidence `release-preflight/20261215T023347Z.tar.gz` at evidence commit aa21e42b, sha256 `cd5a0355070b33d9630df1ca0d4c0ab9953c98c91e80bcb1835c4f2fcfc4e940` (re-verified, re-judged locally); [first preflight](2026-12-15-release-0-5-28-preflight-fail.md)

**Frozen verdict: VALID FAIL.** "primary wall regression: Wikidata wall loss beyond noise (never delegated; Wikidata has precedence): wikidata 12T 1.0590 [1.0176, 1.1021]". The bundle is valid with byte parity. It has no secondary, memory or recovery failures. This run was required for the superseded candidate and was declared before data not to override the first verdict. Both verdicts stand.

**The two runs side by side** (i9-10900K, 12 rounds each, candidate/base wall). #3394 changes only the Python binding (`src/python.rs`, and `src/handover.rs` under `cfg(any(test, feature = "python"))`), which the preflight's Rust build does not compile. So both runs measure the same decoder code against the same base:

| Wikidata | run 1 (2a34e816) | run 2 (bb6d710c) |
|---|---:|---:|
| 1T | **0.7397** [0.7183, 0.7617] | **0.7380** [0.7165, 0.7602] |
| 2T | 1.0072 [0.9844, 1.0305] | 1.0089 [0.9885, 1.0297] |
| 4T | 1.0154 [0.9970, 1.0341] | 0.9903 [0.9730, 1.0078] |
| 8T | 1.0018 [0.9658, 1.0392] | 1.0055 [0.9878, 1.0236] |
| 10T | 1.0004 [0.9888, 1.0123] | 1.0070 [0.9956, 1.0185] |
| 12T | 1.0050 [0.9746, 1.0363] | **1.0590 [1.0176, 1.1021]** |
| 16T | 0.9992 [0.9334, 1.0696] | 1.0229 [0.9884, 1.0587] |
| 20T | **1.0150 [1.0003, 1.0299]** | 1.0060 [0.9631, 1.0508] |

The one-thread gain replicates to the third decimal, with peak RSS 0.591 both times. Each run flags a different high-thread Wikidata cell, and neither flag replicates in the other run. Neither cell runs the changed code: only the one-thread `Seq` path changed. Smaller signals that do repeat: random 8T/10T at +1.4–2.5% (secondary, within §2 rule 3) and text 16T at +3.5% / +4.0% (inside the delegated envelope, so not flagged). These are reported, not dispositioned.

**What this means for the gate.** Two VALID FAILs on cells the release cannot reach, at different thread counts, read as run-to-run variation at 12–20 threads rather than a regression the release introduced. Under §3.5 that is still the owner's call, not the integrator's. No revert, no third run.

**Owner decision requested** (`needs_louis`, updated): an exact-pin RELEASING §3.5 waiver to publish 0.5.28 at `bb6d710c` against py-0.5.27, covering both frozen VALID FAILs. Recommended: grant it, and disclose both cells in the release notes. Every other release gate is met: §3.1 (Test and Miri on the exact candidate, runs 49444281420 and 49444284236), §3.2 (run 49440453589), §5c not required, and B5 for #3394 (#3396).

**Incidents:** none
