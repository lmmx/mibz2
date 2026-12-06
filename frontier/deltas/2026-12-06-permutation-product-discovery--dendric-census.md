claim: permutation-product-discovery--dendric-census
by: claude-code
outcome: done
evidence: research/permutation-product-probes/dendric-census/ (registration frozen at 0cd7152eef261cab522e68da8ebbd0ad84635e61; data/census.txt, data/run.meta, data/selftest.txt); corpus SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

**What was asked:** Experiment (a) of the clocks synthesis reviews: for every maximal repeat in the 116 held-out Wikidata blocks, the connectivity and cycles of its extension graph, weighted by current Open edge work, with the decision rule frozen before data.
**What I found:** 13,525,480 Open retained rows (matches the 13.53 M `openL16` anchor) over 3.26 M maximal repeats. Only 4.28% of the work sits under a tree-shaped extension graph, 95.7% under a non-tree one and 50.9% under a far-from-tree one, so the frozen verdict is **DEAD_END (scoped)**. The mechanism is not the one the rule assumed. The non-tree mass is forests (91.7% disconnected) and weak bispecials (88.2% with `μ < 0`). Only 6.7% of the work sits under `μ > 0`. Derived vocabularies here are therefore *smaller* than dendric ones, and the obstruction is routing, not vocabulary blow-up. 55% of the work sits at maximal repeats of length 3–4.
**What changed:** A standalone `#![forbid(unsafe_code)]` probe crate with a brute-force self-test, plus its registration, raw output, README and findings, in `research/permutation-product-probes/dendric-census/`. No `src/` or catalogue edits.
**What's next:** Stop looking for dendricity or tree conditions in this data. A follow-up should target routing in the weak (forest) regime: for contexts of length 3–4, ask whether the separated components of the extension graph predict the next-occurrence destination cheaply (Dot's routing question).
**Caveats:** This is a diagnostic only. Attribution is to the deepest maximal repeat, and the weight counts visits, not bytes. No credit is removed for short periods or affine absorption.
**Incidents:** none
**Utility:** 2 | Settles the dendric census under its frozen rule and corrects its premise: the regime is weak and forest-like, which redirects return-word work from vocabulary to routing.
