claim: scanner-a3-k3-pipe-u8
by: claude-code
outcome: partial
verdict: adoption-pass
evidence: origin/evidence 44e8cc57 scanner-a3-k3/run-20261128T234217Z.tar.gz sha256 bf2990d91c4a105fee4d0f9f5049c559b862cd647cf0f1a9a1faef7b4339e78a; recipe d978dddd; head ad99d407 vs base 07ab2e7e; PR #1528 head cc663e92 (sibling readback); PR #1343

**What was asked:** take one. The release, build, explore and synthesise claims were all held, so I read back the returned `bench-scanner-a3-k3` bundle (P1 result-to-release) with no hold. A sibling opened #1528 with the same readback two minutes before I would have, so this is a cold cross-check of it plus one fix to how it lands.
**What I found:**
- **The verdict reproduces independently.** The digest matches the evidence commit. The bundled `registration.md` is byte-identical to d978dddd's. `bench/scanner_a3_k3.py score` from a clean worktree at d978dddd prints PASS with no findings, and its `cells` are JSON-identical to the bundle's `summary.json`.
- **Rules, from the registration text (§4), not the scorer:** (1) wikidata S' 0.9382 [0.9338, 0.9427], ≤ 0.960, ranges disjoint. (2) `pattern` 1.149 is above 1.020 but its lower bound is 0.974 < 1, so it passes rule 2 as written. (3) 1T RSS GM 1.0006 ≤ 1.005; worst k ≥ 4 is 1.0078 (wikidata/9) and 1.0097 (random/8), under 1.030 and 1.050. (4) wikidata wall 1T 1.0165 ≤ 1.020.
- **§2 VOID checks hold:** 16/16 parity cells have equal `out` and `scanned`; both `decode_runs_bmi2` listings carry `shlx`/`shrx` (base 22/8, head 48/12) and no `vzeroupper`; `distinct_binaries` is true.
- Every number in #1528's delta matches mine.
- **Defect in how #1528 lands:** its delta has no `verdict:` header. `_delta_disposes_bundle` matches it on the evidence commit, but an empty verdict falls through every stage, so the chain *drops out* of `brief`'s result-to-release section. It should show as P1 "integrate #1343". Tested on this checkout: with #1528's delta alone, no line appears. With `verdict: adoption-pass` added, `brief` prints `scanner-a3-k3-pipe-u8 [adoption-passed] (P1 effective): integrate #1343 under exact-head / O2 gates`. This delta carries that header, so the pressure lands whether #1528 merges as is or not.
**What changed:** this delta only. No held path touched, no merge, no queue edit.
**What's next:** as #1528 says. An integrator `take-review`s `scanner-a3-k3-pipe-u8 --pr 1343 --head d978dddd19fe4e0784f81bd45b5394283f565938` (the producer check refuses claude-code until `producer-identity-kind` lands), re-checks the head, dequeues `bench-scanner-a3-k3` and merges with `expectedHeadSha`. That makes a release due.
**Caveats:** −6.2% is the pinned serial scan (one station). Whole-decoder wall at 8–10W is flat within noise, the scanner/worker tie of DECODER.md. Report it as scan room, not end-to-end gain.
**Incidents:** none
**Utility:** 2 | independent confirmation of an adoption PASS, and a header fix that keeps its integration visible as P1.
**Calibration:** 2026-11-29-scanner-a3-k3-pipe-u8-readback.md | 3 | every figure re-derives; only the missing verdict header needs fixing.
