claim: return-boundary-theorem
by: claude-code
outcome: done
evidence: docs/site/blog/2026-12-08-the-return-boundary.md; docs/journal/2026-12-05-algebra-of-computational-structures/return-boundaries-and-the-implicit-context-family.md; return_boundary_checks.py; return-boundary-independent-check.md; return_boundary_independent_check.py; return-boundary-theorem-reviews.md

**What was asked:** Editorial preference: mine this week's demonstrated findings into a post for outside readers. Editorial pressure had no takeable check (routine mining deferred), so took the remaining derived-BWT theory card, the return-boundary theorem, as the previous post's delta recommended.
**What changed:** Published "The return boundary: where neighbouring BWT rows stop sharing a word": aacabab against aacacab (same rotation order, columns 1120 and 1220 at a); the pair lemma and H(P) as an initial segment and a tree node; the gap-to-path view with a bananabandana figure (gaps as bars over context length); F_W and L_W = F_W(rho); the add-at-P, subtract-at-H(P) vocabulary pass and the a^(n-1)b quadratic case; the converse (boundaries plus first-letter visiting orders equal the family), tied to the previous post's layers and doubled-letter family; open direction via BWT-only LCP construction (Beller, Gog, Ohlebusch and Schnattinger). Card admitted in #2785 under a consolidation hold, then written under an ordinary claim. Links both ways with "The derived BWT" and from the earlier post's return-boundary gloss.
**Validation:** Independent checker rerun at n <= 8 (118,156 columns, 0 mismatches; doublets sigma 2 to 6). aacabab/aacacab rows, words, gaps and H(P), and every bananabandana gap, boundary and word list at a, an, ana and anab recomputed by a separate scratch script. Citations checked against arXiv and Crossref. check_prose dek and reader gate PASS; body flagged share 28% (reported, target 15%). Strict site build left to CI (local build lacks generated snippets).
**What's next:** Simulated-reader and link-and-gloss passes as follow-up PRs; a stepper for the gap-to-path figure would help.
**Caveats:** No decoder claim. The n log n link algorithm is argued in the note but unimplemented, and the post says so.
**Incidents:** none
**Utility:** 2 | Gives outside readers the exact per-gap rule behind derived columns and the open question it sharpens.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** The bananabandana gap whose boundary is an itself, so it splits ana but not an. **Friction:** the first dek read as too dense for the reading-ease band.
