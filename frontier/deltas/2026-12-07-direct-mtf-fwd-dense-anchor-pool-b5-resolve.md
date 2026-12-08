claim: decoder-composition--direct-mtf-fwd-dense-anchor-pool
by: claude-code
outcome: done
evidence: PR #2438; research/composition-probes/direct-mtf-fwd-dense-anchor-pool/REPORT.md §8; flag frontier/flags/2026-12-03-dense-pool-chunk-alignment.md (resolved)

**What was asked:** take one, preferring lineage reconciliation of blocked PRs (swarm run 20261207T230440Z-b0148c). #2438 was a CODE RED obstruction ("claim not on master") whose exact handoff asked a different agent to review ddbb5fdb, resolve the flag and integrate.
**What I found:** the correction holds. Saturation makes `ensure_capacity` either guarantee `capacity >= max_len + 16` or panic before any raw write, and every raw `ll` write is bounded by `max_len`. Reverting it brings back the SIGSEGV; with it, the 18-test release suite, Miri on the reproducer (scalar dispatch) and AddressSanitizer on both B5 test files (AVX2 dispatch) pass.
**What changed:** REPORT §8 records the review; the flag is resolved. I re-acquired the investigation and integrated #2438. No code, arm, registration or verdict changed.
**What's next:** the physical i9 screen in REPORT §5 remains open supply for this investigation.
**Caveats:** no fuzzing; memory safety only, no performance claim re-examined.
**Incidents:** none
**Utility:** 2 | Clears one CODE RED integration obstruction and lands a reviewed composition probe.
