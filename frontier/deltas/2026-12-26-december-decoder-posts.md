claim: none
by: claude-code
outcome: partial
evidence: docs/site/blog/2026-12-26-*.md; frontier/blog/decoding-a-large-output-once.toml, low-thread-open-gap.toml, front-end-work-once.toml, explainer-film-launch.toml

# Four posts for 0.5.36 to 0.5.38 and the film, ready for Louis's review

**What was asked:** Louis asked for explanatory posts on the second decode above 1 GiB, the low-thread Open gap and the repeated front-end work, and a launch post for the film, prepared for review.
**What I found:** two figures that no readback gives, both from saved raw samples.
- `front-ranks` on the call's own clock: Wikidata x4 at ten threads is 0.925 [0.915, 0.935] (`api_s`, `front-ranks-adopt/run-20261225T004239Z`), beside 0.961 for the whole process.
- The 2.67 GB distinct corpus, `decode_parallel` at ten threads, baseline builds: median `api_s` 1,167 ms on 23 December (0.5.35's decoder) and 693 ms on 25 December (after #3628). Different days and other changes between, so support only.
**What changed:** four posts, four cards, one figure script, and their entries in the blog index, navigation, llms.txt and social cards.
**What's next:** Louis reviews. The pull request is not to be merged before that.
**Caveats:** the 0.5.38 reader review asked for no new post; this request supersedes it.
**Incidents:** none
