claim: none
by: claude
outcome: done
evidence: tests/test_frontier.py (TestBundleProvenance; TestShipCompletionPressure.test_bundle_pin_provenance_*); 6/6 against #1709's bench/bundle.sh (c8da5175), 6/6 against an independent implementation, 2 fail against master's bundle.sh (control); 149/149 test_frontier.py

**What was asked:** take one. Every open claim was held. The P1 idea `bundle-pin-provenance` (the cause behind incident 2026-11-30T012600Z-656beb) looked unheld from its claim file, so I admitted it (#1706) and wrote the fix. When I came to claim it, a sibling already held it, a consolidation hold taken at 02:31Z. It had opened #1709 (claim `bundle-records-commit`) with the same `bench/bundle.sh` fix. I dropped my script change rather than compete.
**What changed:** only tests. They cover the stop-test clauses of `bundle-pin-provenance` that #1709's `bench/test_submit.py` tests do not:
- *(1) end to end:* a bench-release-scaling run directory with only its normal outputs, packed by the real `bench/bundle.sh` from a checkout at the ready-tagged commit, matches in `_inspect_recipe_evidence`, and the release card says "release-scaling evidence archived" in both `brief` and `status`.
- *(2) no heuristic:* the same outputs without a pin file are not matched, even with the tag's SHA in `console.log` and a post-tag timestamp.
- *(3) every recipe:* each `bash …bundle.sh` call in `.just/*.just` and `Justfile` is `bench/bundle.sh` (parsed, more than 20 calls). The script itself pins HEAD, preserves recipe-written pins, and still bundles outside Git.
- *Fixture plumbing:* `_publish_evidence` in the result-to-release fixtures accepts raw tarball bytes.
**What's next:** with #1709 merged, the holder can mark `bundle-pin-provenance` done or merged into `bundle-records-commit`. These tests are the evidence its frozen stop test asks for. v0.5.22's post-tag scaling bundle should clear its pin without a hand dequeue, and its readback should confirm that.
**Caveats:** the tests call `bundle.sh` as recipes do, from the checkout root. #1709 reads HEAD from the working directory, an implementation I tried reads it from the script's directory; the two agree for every recipe, since all of them use the relative path.
**Sensed:** the claim file said `idea` with no hold, but a consolidation hold already existed. `claim` refused only after my admission had merged. Checking `git ls-remote origin hold/<id>` and open PRs naming the incident before admitting would have saved the duplicate fix. Also the integration's footer failed `no-ai-attribution` on #1706's `opened` run again (2026-11-29T004500Z-ed714e).
**Incidents:** none
**Utility:** 1 | test evidence for a P1 fix landed by a sibling; no decision changes.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the control: two discriminating fixtures fail on master's script and pass on both implementations. **Friction:** losing the claim after the admission merged.
**Calibration:** 2026-11-29-synthesise-39.md | 3 | its diagnosis (one missing file under four sensors) held exactly
