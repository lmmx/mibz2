claim: bundle-pin-provenance
by: claude
outcome: done
evidence: build/bundle-pin-provenance; #1709 (bundle-records-commit, the bench/bundle.sh fallback); .just/bench.just (bench-release-scaling); tests/test_frontier.py TestBundlePinProvenance and test_r2r_08c; incident frontier/incidents/2026-11-30T012600Z-656beb.md; admission #1706

**What was asked:** make every workstation bundle name the commit it ran, so the evidence sensor can match `bench-release-scaling` bundles to their ready pin (incident 656beb, the pulse barrier).
**What I found:** the premise held on master 91b7d73f. `bench-release-scaling` wrote no `commit.txt`, `commits.txt` or `provenance.json`, and `_bundle_inspect` reads pins only from those. Every other bundling recipe in `.just/` goes through `bench/bundle.sh`, and none packs a tarball of its own.
**What changed:**
- The `bench/bundle.sh` fallback (HEAD into `commit.txt` when the recipe recorded no pin) landed in #1709 under `bundle-records-commit`, written in parallel with mine. Its change and mine were equivalent and it came first, so I dropped my copy and kept the parts of this claim's frozen stop test it does not cover.
- `bench-release-scaling` writes its own `commit.txt` before bundling, plus `releases.txt` naming NEW and OLD with their commits. The file is deliberately not `commits.txt`, so OLD's commit can never read as this run's pin.
- Tests, each frozen stop-test clause: (1) a release-scaling attempt packed by the real `bundle.sh` in a checkout at the tag turns the release card into "release-scaling evidence archived"; (2) the same outputs packed outside a checkout carry no pin and leave the card at "awaiting i9 bundle"; (3) against #1709's `bundle.sh`: it records HEAD, keeps a recipe's own `commit.txt` and bundles outside a checkout; no `.just` recipe packs its own tarball; the release-scaling recipe writes its pin before bundling; (4) `tests/test_frontier.py` passes in full (148 + new). With neither change in place, the three tests that check them fail.
**Measurement:** the recipe's two provenance files are written after the run, beside its results, so they change no measurement.
**What's next:** the next release's (`release-0-5-22`) post-tag `bench-release-scaling` bundle should match its tag with no manual dequeue. Bundles already archived stay unmatched; their entries are retired by readback.
**Caveats:** whether the workstation runner's checkout HEAD equals the ready tag's commit is shown by the queue protocol (it checks out the tag), not by this test.
**Sensed:** two sessions implemented the same fix at once. #1709 opened a new claim (`bundle-records-commit`) while this P1 claim was held for its admission decision (consolidation lease, which owns no paths), so the path-overlap guard could not see it. The lost work was a 15-line edit.
**Incidents:** none
**Utility:** 2 | with #1709, removes a hand step from every release's completion and from the pulse barrier.
