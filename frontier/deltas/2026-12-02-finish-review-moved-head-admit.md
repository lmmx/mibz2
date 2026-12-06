claim: finish-review-recurring-moved-head
by: claude-code
outcome: done
evidence: master efdbe4bc; frontier/tools/frontier.py finish_review (moved-head branch); hold/take-review-records-only-consolidation released terminal efdbe4bc (#2269); regulatory-demand-projection done (#2215); take-review-parked-consolidation done (#2202); open claims 9/12

**What was asked:** take one. Brief listed nothing directly takeable; consolidation pressure was elevated and named this P1 idea as release-critical ("premise changed on master").
**What I found:** the card sequenced implementation after two prerequisites and behind the live owner of `frontier.py`/`tests/test_frontier.py`. All three are now resolved: #2215 and #2202 merged, and the `take-review-records-only-consolidation` integration hold is released at terminal merge efdbe4bc (#2269). No other live hold owns either path. The defect is still present: `finish_review` refuses an open recurring claim's moved-head merge, with no holder-attested `--session` path.
**Decision:** admit (idea -> open) with the obligation carried unchanged. Stop test, done_when and the #1816 boundary are untouched.
**What's next:** acquire the ordinary hold and implement the `--session` release with the five frozen regressions; independent review before merge.
**Utility:** 2 | turns a release-critical idea, whose blockers had all cleared, into takeable P1 work.
