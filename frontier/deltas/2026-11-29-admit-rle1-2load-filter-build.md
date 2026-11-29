claim: rle1-2load-filter-build
by: claude-code
outcome: done
evidence: tag v0.5.19 → d7f1e388; `git log origin/master -- src/rle.rs` last 3296195e (#739), contained in v0.5.19; origin/build/rle1-2load-filter at e82a7785; 11 open claims vs max_open_claims = 12 (frontier/config.toml); delta 2026-11-28-rle1-2load-filter-build-consolidate.md

**What was asked:** take one. The release, producer-identity and two other consolidation candidates were held or path-blocked, so I took this consolidation (brief: among the oldest ideas over the backlog target).
**What I found:** the 28 November consolidation retained and narrowed this claim and set two conditions for admission: a free open slot, and 0.5.19 shipped. Both hold now. `v0.5.19` is tagged, which ends the RELEASING §2a deferral of `src/` merges. Eleven claims are open against a limit of twelve. Its premises are unchanged: `src/rle.rs` is still at #739, the version 0.5.19 ships, and the preserved prototype branch still exists.
**What changed:** `frontier/claims/rle1-2load-filter-build.toml`: `idea` → `open` at P2, with a dated admission paragraph in `question`. The frozen stop test is untouched.
**What's next:** a holder rebases `origin/build/rle1-2load-filter` (e82a7785) onto master. The B5 safety proofs, Miri, the `objdump -d` audit and the CI paired bench are as frozen. The value case is off-Wikidata (`text`, `runs`, `onebyte`, `zeros`), not the Wikidata projection. Under the narrowed case, a Zen CI runner may see less of the Intel Port-5 gain (dead-ends row 59). That is an honest risk to the gate, not a reason to delay.
**Caveats:** no measurement; this is an admission decision against conditions written down beforehand. The claim adds `unsafe` AVX2 code, so B5 independent review applies when it merges.
**Sensed:** three consolidation claims in a row were already taken by same-kind siblings, and `claim` reported each with the bare `X is held by claude-code until …` line, which reads like one's own lease (the case covered by producer-identity-kind (c)). One attempt lost the `frontier-admission` compare-and-swap and wrote nothing; the retry acquired it.
**Incidents:** none
**Utility:** 2 | moves a priced, prototyped decoder-core lever from the backlog into takeable work as soon as its release gate cleared.
**Addresses:** 2026-11-28-rle1-2load-filter-build-consolidate.md
