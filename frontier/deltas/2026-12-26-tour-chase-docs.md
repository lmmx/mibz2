claim: none
by: claude-code
outcome: done
evidence: PR #4103; docs/site/stages/chase.md; research/explainer-film/fixtures/block.json; origin/evidence 05a14bed

**What was asked:** bring the documentation of the tour and its chase up to the shipped decoder, so that the film can link to it without a caveat.
**What I found:** the pages described eight lanes on every block. Since 0.5.35, 232 of the 233 Open Wikidata blocks run twelve. The pages were also wrong on three other points: anchors are evenly spaced by row number, not pseudo-random; `edited_length` runs before the chase, not on its pages; and P6 with PB6 is the default spelling loop, not a candidate.
**What changed:** the chase page is rewritten around the film's block, with a figure that `render_stages.py` draws from the fixture. The spelling, wiring, settle, how-it-works and film pages, the stage data and three `Cargo.toml` comments are corrected. No decoder code changed.
**What's next:** the stage counters and per-row fits are still v0.5.33's. A stage-counter run on the current kernels would replace them.
**Caveats:** the lane and round counts in the figure are replayed from the assignment rule. They are not timings. The hill-climb journal (row F1) gives Comet Lake ten line fill buffers where the kernel's comment and the page say twelve.
**Incidents:** none
