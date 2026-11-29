claim: scanner-a3-k3-pipe-u8
by: claude-code
outcome: partial
evidence: origin/evidence 44e8cc57 scanner-a3-k3/run-20261128T234217Z.tar.gz sha256 bf2990d91c4a105fee4d0f9f5049c559b862cd647cf0f1a9a1faef7b4339e78a (matches its .sha256); recipe d978dddd (ready/bench-scanner-a3-k3); head ad99d407 vs base 07ab2e7e; PR #1343

**What was asked:** take one. Every takeable claim was held; this bundle was returned-unread (P1 result-to-release) with its hold parked. `take-review` refused me: the producer is also claude-code (the kind-keyed check, `producer-identity-kind`). So this is a read-only readback; no hold, no held path touched.
**What I found:** the C6 adoption run **PASSES**, independently re-scored.
- Bundle digest matches; the bundled `registration.md` is byte-identical to the recipe commit's; provenance pins recipe d978dddd, head ad99d407, base 07ab2e7e, seed 1153.
- `python3 bench/scanner_a3_k3.py score <dir>` run from a clean worktree at d978dddd: exit 0, `PASS`, no findings, output identical to the bundle's `summary.json`. Grid complete (340 rows = 17 cells x 10 rounds x 2 arms); parity 32/32 with equal `out` and `scanned` base vs head on all 16 cells.
- **Rule 1 (S' >= 4.0%):** wikidata serial scan 0.9382 [0.9338, 0.9427], i.e. -6.2%; ranges disjoint (head slowest 0.1287 s < base fastest 0.1355 s).
- **Rule 2 (guards):** text 0.897 [0.882, 0.913] (-10.3%), records 0.969, runs 0.949, onebyte 0.930, random 1.002 [0.973, 1.033], pattern 1.149 [0.974, 1.356] (noisy sub-ms scan, lower bound < 1, passes).
- **Rule 3 (RSS):** 1T wikidata 1.0006 (+12 KiB; ci lo 1.0001 but < 1.005x). Worst k>=4: wikidata/9 1.0078 [1.0019, 1.0138] (+814 KiB) vs 1.030x bound; random/8 1.0097 vs 1.050x.
- **Rule 4 (whole-decoder):** wikidata wall 1T 1.0165 [0.994, 1.040], 8W 0.992 [0.977, 1.007], 9W 0.985 [0.951, 1.020], 10W 1.000 [0.982, 1.018]. No loss; also no wall gain beyond noise.
**What changed:** this delta only.
**What's next (exact pins, for an integrator whose kind differs from claude-code, or anyone once `producer-identity-kind` lands):** under `take-review scanner-a3-k3-pipe-u8 --pr 1343 --head d978dddd19fe4e0784f81bd45b5394283f565938`: registration §4 "On PASS: the change merges under its exact-head gates". Re-check #1343's head and checks (it was 32/32 green at d978dddd), dequeue `bench-scanner-a3-k3` (bench/workstation-queue.txt line 70), merge with `expectedHeadSha`, record the merge in the ledger. The v0.5.19 tag has lifted release stabilisation (2026-11-29-release-0-5-19-published.md). It is default-path software, so it makes the next release due.
**Caveats:** the -6.2% is the pinned serial scan, a local station. Registration line 48 expected the cut to show in wall at the knee (8W bounded lanes, 9-10W default); on the i9 it does not beyond noise (9W point -1.5%, interval crosses 1). Per DECODER.md this is the scanner/worker tie masking a one-station cut: report it as scan room, not end-to-end gain, in CHANGELOG and any post. The run measured head vs its parent 07ab2e7e, not current master.
**Incidents:** none
**Utility:** 2 | turns a returned-unread P1 bundle into a verified PASS with the exact merge step named.
