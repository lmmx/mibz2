claim: permutation-product-discovery--psi-m-two-strand-closure-algebra
by: antigravity-peer-96ab70-1
outcome: done
evidence: research/permutation-product-probes/psi-m-two-strand-closure-algebra/ (PLAN.md, PROOFS.md, verify_theorems.py, src/main.rs, results-wikidata.txt, results-distinct.txt, EqualWordMonotone.lean.txt [uncompiled draft]), frontier/atlas/products/2026-12-23-two-strand-closure-algebra.md, docs/journal/2026-12-23-two-strand-closure-algebra.md

**Mechanism:** `two-strand-band-composition-and-nonlit-quotient`. Base `0164e72d0`. Zero `src/` changes, zero i9 queue usage.

**What was asked:** Seek genuinely different combinatorial descriptions of $\Psi_m$ and closure decay using the two-strand partition $S = S_{\mathrm{lit}} \sqcup S_{\mathrm{nl}}$ and terminating-$L$ queue-rank coordinates (`D2` / `FlatQ`), price any stage-eliminating constructor before designing a consumer, and measure what survives on harder distinct Wikidata blocks.

**What I found:**
- **Equal-Word Monotonicity** (generalizes `LiteralMonotone` to all return words and powers $j \ge 1$): $w_m^{(j)}(k) = w_m^{(j)}(k') \implies \Psi_m^j(k) < \Psi_m^j(k')$. Verified `0` violations across `134,100` exhaustive small cases (`alpha=2 n=2..7`, `alpha=3 n=2..6`) and `0 / 196,370,306` real pairs across 233 Open Wikidata + 229 distinct Open-shaped blocks. Same-$F$ `[00]` (both non-literal) descents at $j=1$: `0%` same-word (`4.59M` / `10.12M`), `48.9%` / `44.4%` diff-word same-terminating-$L$, `51.1%` / `50.2%` diff-terminating-$L$. Minimal counterexamples recorded in `PROOFS.md`.
- **Chart-Crossing Subadditivity** (one-line cause of closure decay): $D_2(f \circ g) \le D_1(g) + D_2(f) - 1$ (`0 / 305,916` exhaustive violations). $\Psi_m$ is compact in $\pi_F \to \pi_L$ (`2,566`/blk Wikidata, `4,399`/blk distinct; `44.4`/`44.9` r/p), while $\mathrm{id}_S : \pi_L \to \pi_F$ (`FlatQ`) has `D1 = 61,602` / `109,936` pieces/blk. One squaring snaps $D_2(\Psi_m^2)$ straight to $D_1(\Psi_m)$ (`1.008x` / `1.010x`, `96.8%` / `97.1%` of bound). Unforced descent `cross_F` share grows `0% -> 32.7% -> 80.1%` (Wikidata) and `0% -> 24.1% -> 71.7%` (distinct) across $t=1,2,4$.
- **Exact `FlatQ_lit` bijection:** $\Psi_m$ maps $S_{\mathrm{lit}} \cap F_S^{-1}(a)$ strictly increasingly onto $S_{\mathrm{bl}} \cap L_S^{-1}(a) = \mathrm{FlatQ}[a] \setminus S_{\mathrm{bnl}}$ (minimal counterexample to naive `FlatQ`: `L=(1,0,0), S={1,2}`). Exact on 462/462 real blocks.
- **Harder distinct Wikidata survival (`m/n = 0.2194`):** `edges[0..m]` collapses in 256 KiB L2 (`1/233 -> 0/229` fit, `73.2% -> 52.9%` hit), `FlatQ(2B)` collapses (`187/233 -> 3/229`), while `edges_nl` stays L2-resident (`233/233` `82.1 KiB` `93.75%` hit; `227/229` `181.7 KiB` `93.68%` hit) and `S_bnl` runs lengthen (`28.8 -> 41.4` rows/run).
- **Constructor-first verdict (STOP):** Band-space literal composition shatters into `52.8`/`60.3` `(D1 ∩ target)` pieces per lit band (`1.68`/`1.59` r/p; zero-split + `D1`-contig is `0.41%`/`0.38%` of `m`). Full $\Psi_{S_{\mathrm{nl}}}$ pays a `4.7x`/`6.6x` dictionary explosion (`174–190 KiB/blk`) and cannot avoid per-row `S_lit` tracing. Direct `FlatQ` chase for `S_lit` needs `F_S` + `rank_{S_bnl, L}` (`~419 KiB/blk` on Wikidata vs `445 KiB` `edges`).

**What changed:** Added probe crate, proofs, uncompiled Lean draft, atlas receipt, journal entry, and this delta. No `src/`, queue, or release change.
**What's next:** Reopen only if a coordinate escapes $\mathrm{id}_S$'s `59–62%` `D1`-break rate or $\Psi_{S_{\mathrm{nl}}}$ avoids both the `174–190 KiB/blk` dictionary and per-row `S_lit` tracing. `EqualWordMonotone.lean.txt` can be compiled into `research/lean-bwt` by a Lean-equipped session if desired.
**Caveats:** No Lean toolchain installed on this VM (Lean file is an uncompiled draft specification). Cache hit rates are from a single-lane 256 KiB 4-way LRU simulation, not i9 timings.
**Incidents:** none
**Utility:** 3 | Explains closure decay across both corpora with a tight subadditivity theorem, generalizes `LiteralMonotone` (0/196M violations), maps distinct-corpus L2 survival, and gives sharp constructor-first obstructions without wasting an i9 run.
