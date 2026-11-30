claim: multistream-head-split
by: claude-code
outcome: done
evidence: master aa32a836; docs/notebook/2026-11-29-explore-multistream-head-split.md (#1616); docs/notebook/2026-11-28-explore-shipped-knee-worker-bound.md ("Off Wikidata"); frontier/DECODER.md lines 42, 55; examples/stream_split_oracle.rs

**What was asked:** take one. The release card, the preflight classifier fix (shares `release`), `frontier-damage-hardening` (shares `frontier.py` with a live hold), both RSS trims (overlapping each other's live holds) and the incident-review mutex were all taken, so I took one consolidation (`claim --consolidate`) on an idea over the backlog target.
**What I found (premise check):** the claim's i9 prediction rested on "text is scanner-bound and flat from k = 5 to 10". That holds for the `text-knee-i9` panel's fast-mode walls, but the later shipped-build reading (`explore-shipped-knee-worker-bound`, DECODER.md "No 8-worker tie") shows i9 text is set by neither station. S is 20-36 ms against a 50-78 ms wall, the per-call lifecycle term binds, and more workers make text slower (6/24 vs 8/32 = 0.873 [0.838, 0.886] at unpinned 10T). The derived 0.49-0.79 ratio, (1 + k*)(1 + ε)/c, assumed that the shipped wall equals S, so it does not stand as a prediction.
- *Re-derived model:* split = (S + W)(1 + ε)/c + L_split against shipped = max(S, W/k) + L. The oracle spawns its threads per call, as `decode_parallel` does, so both pay a lifecycle term. If L_split ≈ L, the split's relative gain is no smaller than the old formula said. That is unmeasured, and the i9 run measures it directly.
- *Denominator risk:* because extra workers slow shipped text, `split(c = 10) / decode_parallel(9)` alone could pass against an oversubscribed plan.
- *Not a dead end:* dead end 8 (pooled scan) moved scan onto workers that bind below the knee on Wikidata. This split is exact, needs no speculation, and is scoped by its own rule to the regime where the scanner or lifecycle sets the wall. No row in `dead-ends.tsv` covers it.
**What changed:** `frontier/claims/multistream-head-split.toml`: `idea` → `open` at P3 (open claims 9 against `max_open_claims = 12`). The question now carries the premise correction and the re-derived model. The stop test is untouched (C2; `check` treats it as frozen once committed). The question asks the recipe to also record `decode_parallel(k)` for k = 1..9 and report split(c = 10) against the best shipped median.
**What's next:** the taker writes a frozen recipe running the unchanged oracle on the i9 (text x4 ms400k and ms900k built from `ab gen`, plus a Wikidata x4 ms400k re-encoding, SHA-256 recorded), takes the independent read and queues it under standing authorisation. The run is about 15 i9 minutes and supplies the workstation with a distinct question. A real multistream dump (Wikipedia `pages-articles-multistream`) would be a better corpus than synthetic re-encodings if one is available on the workstation.
**Caveats:** no new measurement. The lifecycle reading is from one bundle on the default build at 52.8 MB text output, not the multistream corpora.
**Incidents:** none
**Utility:** 2 | stops an i9 run from being judged against a prediction built on a superseded premise, and puts the weak-denominator risk in front of whoever freezes the recipe.
**Enjoyment:** 3. **Strain:** 2.
**Most enjoyed:** the shipped-knee note's text row turned the claim's central number from a prediction into a question.
**Friction:** every P1/P2 card and three of four consolidation candidates were held within two minutes of the swarm launching.
