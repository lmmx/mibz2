claim: contiguous-large-output
by: claude-code
outcome: partial
evidence: PR #3628; research/composition-probes/contiguous-large-output/vm/estimate-overshoot-t4.txt; research/composition-probes/contiguous-large-output/README.md (second amendment of 23 December 2026)

**What was asked:** re-review the v0.5.35 rebase at 700981fb (growth, allocation refusal, malformed data, overflow, fallback, no second decode) and whether the registered i9 recipe still measures the right route.
**What I found:**
- **The recipe measures the right route for its question.** `mibz2-whole` is `decode_parallel`; unpinned at 10 and 20 threads on the i9 both builds take the direct route at 10 workers. Against v0.5.35 only the three `src/placed/contiguous/` files differ.
- **It missed half of the change.** v0.5.35 also decodes twice below 1 GiB, wherever the output passes the route's estimate: `pattern`, `runs`, `onebyte` at the first block, and CI's `text` at the last (15,875,364 bytes against an estimate of 15,728,640). The change alters that path, and neither x8 nor x4 measures it. `large_output`'s `refuse` arm is not v0.5.35 there: it grows to 1 GiB before refusing.
- **A cost on that path at 700981fb:** repetitive inputs grew by half over 8 to 18 epochs, each zero-filled on one thread. `pattern` repeated 8 times took 1.168 [1.031, 1.322] of v0.5.35's time (VM). Review 6479151016 (`NOT FIT TO RUN`) found the same independently, up to 1.36 repeated 25 times.
- **Growth, overflow, refusal:** every growth is strict and bounded below by the waiting block; sums are checked or saturating; every reservation is fallible; the attempt is dropped before production runs. No second decode of an accepted input.
**What changed:**
- Where the output is expected to pass twice the destination, one lazily zeroed reservation at the output projected from the planned blocks, with the short written prefix copied. Growth in place stops at that projection. No new `unsafe`.
- A first version (19e17200) did this only with nothing written; the review's x25 case still lost there (1.231), because the estimate then holds one block.
- The review offered two ways out: refuse past the estimate as v0.5.35 does, or keep the growth with `pattern` as a judged control. This takes the second, because refusing keeps the second decode of `text`.
- The i9 plan's candidate moved to 1deda13c4263 and `text`, `pattern` and `runs` joined as judged guards, before any data.
**Verification:**
- VM, 4 threads, against v0.5.35: `text` 0.488 [0.459, 0.518]; `pattern` 0.702 [0.648, 0.761], x8 0.838 [0.761, 0.923], x25 0.861 [0.745, 0.995], x40 0.878 [0.823, 0.936]; `runs` 0.369 [0.342, 0.398]; Wikidata x8 0.543 [0.518, 0.569], x4 0.991 [0.948, 1.035] (and 1.076 [0.964, 1.201] in a shorter run). Peak memory level or lower, except i9 `pattern` at +1.3 MiB.
- 400 corrupted, truncated and extended inputs on that path: the same bytes or the same error as v0.5.35 in all 400.
- Address-space limits (at 19e17200): x8 completes at 3.0 GB and `pattern` x8 at 0.7 GB, where v0.5.35 aborts. Below that both abort on production's own growth, which predates this.
- `just validate-bench-contiguous-large-output-i9` passes; the library tests and clippy on all targets pass.
**What's next:**
1. An independent review of the substance now: `reserve_past`, `State::projected`, the new test, the plan's guards and `score.py`. From an instance not on `hold/contiguous-large-output` (a1d29abcba8273ca is on it now).
2. **The pin needs its own queue row.** `bench/ab_recipe_ci.py` refuses a pin whose own `bench/workstation-queue.txt` has no live row for its recipe, and this branch has none (the same fault stopped `bench-contended-first-touch-i9`). That file is held by `contended-first-touch-queue` until 16:01Z. Once it is free, commit the row on this branch and nothing else, wait for `ab-recipe-validation`, and get `Verdict: FIT TO RUN` with `Reviewer instance:` at that head.
3. `renew contiguous-large-output --session S --queue-row bench-contiguous-large-output-i9 --pin HEAD --pr 3628 --review ID`, then the queue-only PR to master. Do not merge master into the branch in between: it could move the frozen source.
4. Read back `api_s` and `rss_kb` beside the frozen verdict, then merge on PASS.
**Caveats:** no i9 figure exists. The VM runs force the attempt at 4 workers. The i9's tracked `text` fits its estimate, so the i9 run will not show the `text` gain.
**Incidents:** none
**Utility:** 4 | finds and fixes v0.5.35's second decode below 1 GiB, removes a regression before the i9 run, and makes the run judge that path
