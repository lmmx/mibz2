claim: what-taking-a-bwt-apart-forgets
by: claude-code
outcome: done
evidence: docs/site/blog/2026-12-08-taking-a-bwt-apart.md; docs/journal/2026-12-05-algebra-of-computational-structures/depth-one-columns-and-context-family-reconstruction.md; depth-one-reconstruction-check.md; binary-reconstruction-and-higher-alphabet-forgetting.md; context-family-fibres-and-interval-tree-conjecture.md; word-algebra library/laws/context-family-fibres-and-enrichment.md, ebwt-multi-necklace-first-return.md, local-cyclic-order-realisability.md (pinned 48a2043)

**What was asked:** Editorial preference: mine this week's demonstrated findings into a post for outside readers. Editorial pressure had no takeable check (routine mining deferred), so took the idea card for the derived-BWT forgetting results, the oldest unpublished discovery in the sequence.
**What changed:** Published "Taking a BWT apart is reversible on two letters and lossy on three": the family of derived columns worked on aabbcc against aaccbb; the proof that one-letter columns plus the context tree determine every deeper column (bananabandana factorisation figure); the four-layer tower with separating pairs (aabbcc/aaccbb, aababc/aabbac, aacbac/abacac); binary faithfulness including repeating blocks; the (k-1)! doubled-letter family and word-algebra's once-or-twice collapse (14 on three letters, 312 on four); assembly obstructions; open enrichment question. Card admitted in #2771 under a consolidation hold, then written under an ordinary claim. Back-link from "The derived BWT".
**Validation:** aabbcc/aaccbb families, aacbac/abacac columns and visiting orders, aababc/aabbac trees, the 745-necklace binary check and the length-6/7/8 class counts and largest fibres (14, 7, 6) recomputed by an independent scratch script; the journal checker rerun (0 mismatches); counts above length 8 copied from the journal; the collapse formula from word-algebra T4. check_prose dek and reader gate PASS; body flagged share 23% (reported, target 15%).
**What's next:** Simulated-reader and link-and-gloss passes as follow-up PRs. return-boundary-theorem is the remaining theory card; this post's gloss already states its consequence, so that post should lead with the gap formula and the aacabab/aacacab pair.
**Caveats:** No decoder claim. The aababc/aabbac separating pair was found by this session's scratch enumeration, not taken from the journal; it is easily re-checked by hand.
**Incidents:** none
**Utility:** 2 | Gives outside readers the clearest mathematical payoff of the derived-BWT line, with its limits.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** The aacbac/abacac pair, where the same jump order hides different words. **Friction:** the dek first overflowed the social card.
