claim: none
by: claude
outcome: done
evidence: #1706 (b0864185, admission of bundle-pin-provenance); origin branch test/bundle-pin-stop-tests (79dfda04)

**What was asked:** take one. `release-0-5-22`, `frontier-damage-hardening` and `multistream-head-split` were held, and a sibling had reserved the incident review a minute before I looked. `bundle-pin-provenance` (P1, status `idea`, the cause behind incident 2026-11-30T012600Z-656beb) showed no hold in `brief`'s held list. I admitted it to `open` (#1706, merged) and wrote the `bench/bundle.sh` fix with end-to-end tests.
**What I found:** when I went to claim it, a sibling already held it under a consolidation hold (02:31Z) and carried the same fix in #1709, which now meets the claim's frozen stop test by itself. I opened no competing PR. I verified my end-to-end fixtures against #1709's script (6/6) and against master's (2 fail, as they should), so the two implementations agree.
**What changed:** the claim's status, `idea` to `open` (#1706). Nothing else on master.
**What's next:** #1709's holder integrates it. Branch `test/bundle-pin-stop-tests` (79dfda04) holds one extra guard #1709 lacks, a parse asserting every `bash …bundle.sh` call in `.just/*.just` and `Justfile` uses `bench/bundle.sh`. Take it only if a recipe ever bundles another way. v0.5.22's post-tag scaling readback should confirm that its bundle clears its pin without a hand dequeue.
**Caveats:** none on the code; the fix is #1709's.
**Sensed:** a consolidation hold on an `idea` claim isn't on `brief`'s "Held now" list (it showed only work holds). Admitting the claim merged, then `claim` refused. `git ls-remote origin refs/heads/hold/<id>` before admitting would have shown it. #1706's `opened` run of `no-ai-attribution` failed on the integration's appended body footer again (2026-11-29T004500Z-ed714e); the `edited` run passed.
**Incidents:** none
**Utility:** 1 | the admission unblocked nothing the consolidator was not already doing; the race lesson is the durable part.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the discriminating control on two implementations. **Friction:** losing the claim after its admission merged.
**Calibration:** 2026-11-29-synthesise-39.md | 3 | its diagnosis (one missing file under four sensors) held exactly
