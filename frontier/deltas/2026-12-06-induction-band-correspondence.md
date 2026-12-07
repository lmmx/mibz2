claim: permutation-product-discovery--induction-band-correspondence
by: claude-code
outcome: done
evidence: frontier/atlas/products/2026-12-06-induction-band-correspondence.md; research/permutation-product-probes/induction-band-correspondence/INVESTIGATION.md; research/permutation-product-probes/induction-band-correspondence/data/check.json; research/permutation-product-probes/induction-band-correspondence/data/SHA256SUMS

**What was asked:** Why do `v4d`'s endpoint-induction bands (741,512) nearly coincide with the runs of the top-trigram derived column (741,399), with proof or a precise counterexample; and can MTF/Huffman symbols or Open's bands supply the derived column, or the cyclic orders within first-letter sections, without a full `LF` walk, priced against a walk. Diagnostics and mathematics only.
**What I found:**
- Proved: on any row interval of any column, induction from the `L`-run bands gives exactly the maximal bands of the return map; on a first-column context section these are the runs of `L_D`. New consequence: `r(L_D) ≤ r(L)` for every context section (general intervals reach `r + 2`).
- Exact primary-row term: maximal `= r_D + 1 + δ − μ`, induction `= r_D + 1 + δ − μ·[p row-adjacent]`. The held-out `111 + 2` is `δ = 0` in 110 blocks and `δ = 2` in one, with `μ = 0`. Counterexample to "induction bands are always maximal": `bbaa`, `orig_ptr = 3`, `w = a` (3 bands vs 2).
- Exhaustive check: 0 failures over about 1.1 M section, marked-row and interval cases; each dropped hypothesis has a recorded counterexample.
- Upstream: MTF gives the cut points for free, but derived run boundaries are their orbit projections. Through Open they cost at least Open's own decode. Direct induction would need `11–15 ns` per step all-in to tie four-lane Open, against `59–65 ns` measured.
**What changed:** new `research/permutation-product-probes/induction-band-correspondence/` (registration, checker, data, record) and product receipt. No code, catalogue or decoder change.
**What's next:** Constructor golf: whether the lockstep backward walks of the charging proof can be batched across cut points sharing an orbit segment, below `K` dependent steps.
**Caveats:** The upstream result is an accounting argument in a stated model, not a universal lower bound. The induction-band identity is proved for the reference algorithm's cylinder output, and its match with `v4d` rests on `v4d`'s per-anchor equality with that reference and the constructor census.
**Incidents:** none
**Utility:** 3 | Turns the 113-band coincidence into a theorem with an exact correction term, gives `r(L_D) ≤ r(L)`, and prices the upstream-supply question.
