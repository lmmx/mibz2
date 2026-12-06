There has been a substantial advance since our 16:00 checkpoint. **The workstation is working again, physical evidence is returning, all three mathematical website improvements have merged, and the additional Antigravity waves have produced significant new mathematics.**

The campaign is now progressing beyond discovery into actual integration, publication and physical validation.

# 1. The workstation has been rescued

| | |
|---|---|
| New physical experiments completed | 5 |
| | With published evidence receipts |
| Latest experiment | Dense-anchor crossover |
| | Started at 16:57 UTC |

The systemic workflow obstruction we identified earlier has been repaired. [PR #2554](https://github.com/lmmx/mibz2/pull/2554) removed the blocked `pull_request_target` trigger, and the workstation has subsequently executed several experiments.

**Physical experiment timeline**

| Experiment | Start (UTC, approximate) | End (UTC, approximate) |
|---|---|---|
| U9/U10 wiki | 16:03:21 | 16:29:18 |
| U9/U10 text | 16:05:40 | 16:32:55 |
| U9/U10 runs | 16:08:57 | 16:35:07 |
| OpenLF rescue | 16:12:49 | 16:26:50 |
| Zero-handover | 16:45:18 | 16:57:27 |
| Dense-anchor | 16:57:42 | No end receipt |

Published start-to-end receipt intervals. Cooperative experiments can interleave batches, so overlapping intervals do not imply concurrent physical measurements. Dense-anchor has a start receipt but no end receipt in the retrieved snapshot.

This is a genuine restoration of the experimental feedback loop. The replenishment swarm has done considerably more than prepare recipes: it has enabled actual execution and evidence return.

## Physical results: we've already learned something useful

[U9/U10 physical transfer — #2565](https://github.com/lmmx/mibz2/pull/2565) has completed, been scored and merged.

Its verdict is **TRANSFERS-SCOPED**.

| | |
|---|---|
| U10 sequential wall time | −22.3% |
| | Wikidata, one thread |
| U10 sequential peak RSS | −33% |
| | Against shipped decoding |

However, its parallel pool composition does not transfer successfully.

| Workload | Physical result |
|---|---|
| Wikidata, 1 thread | Transfer |
| Wikidata, 4 threads | Crossover |
| Wikidata, 8/12/16/20 threads | Harm |
| Wikidata, 6/10 threads | Invalid controls |
| Text | Harm from 6 threads |
| Runs | Faster across all tested thread counts |

The next meaningful implementation is to **port U10's single-thread block path under mibz2's existing shipped scheduling**, rather than adopting its entire parallel architecture.

This is precisely why restoring the workstation mattered. We now have an evidence-led development opportunity.

The OpenLF rescue and zero-handover experiments have also published evidence, although I have not yet established their scored verdicts.

---

# 2. Word-algebra — a new theory of mathematical assembly

The four-peer Antigravity wave we sent at 15:42 has finished. Three contributions merged and the fourth has been durably handed off.

## Universal catalysis

[PR #41 — Universal catalysis, position asymmetry and assembly](https://github.com/spin-arb/word-algebra/pull/41)

This is a particularly beautiful development of the original six-letter puzzle.

The investigation establishes that arbitrary tuples of local cyclic orders can be made globally realisable by introducing a sufficiently large catalyst block at any alphabet cut.

```text
       (A)            (B)
         \            /
          └── Catalyst C ──┘
                   ↓
          Global realisation
```

Conceptual illustration: an additional alphabet block permits assembly while preserving the prescribed local return cycles.

The results include exact threshold families, constructive inflation operators, position-dependent asymmetries and cases where multiple catalysts compress the amount of additional structure required.

This is no longer merely a study of whether assembly is possible. It is a study of **how much additional structure makes assembly possible**.

## Pairwise compatibility

[PR #44](https://github.com/spin-arb/word-algebra/pull/44) and [PR #45](https://github.com/spin-arb/word-algebra/pull/45) have independently advanced the conjectures we identified.

| Question | Outcome |
|---|---|
| Does adjacent binary compatibility imply global compatibility? | Refuted, minimal length 18 |
| Does adding marginal compatibility rescue it? | Refuted |
| Can overlapping binary realisations be constructively joined? | Several new sufficient conditions |
| Does full pairwise binary realisability imply global realisability? | Still open, much stronger evidence |

One investigation constructively realised all 8,040 ternary pairwise-binary-realisable tuples tested through total length 21.

The researchers have **not** proved the full PBR conjecture. They have established a collection of structural cases in which it holds and precisely separated it from weaker conditions.

## Higher-order compatibility

[PR #42](https://github.com/spin-arb/word-algebra/pull/42), currently awaiting integration, develops a hierarchy of higher-order compatibility conditions and claims strict separation at every level, with constructive witnesses.

It also develops superlinear catalyst-size bounds.

This is probably the most promising unresolved integration from the latest word-algebra wave.

## Independent scrutiny

The second-reader wave has proved its value.

The outstanding [assembly review #39](https://github.com/spin-arb/word-algebra/pull/39) identified:

- An incorrect monotonicity argument.
- A missing boundary case.
- An incorrect enumeration count.
- A universal non-injectivity assertion whose proof standing must be weakened to a conjecture.

The primary binary construction survives the review, with repairs. But these findings demonstrate why we cannot treat passing executable checks as equivalent to verified proofs.

PR #39 remains blocked by the harness's merge permission check, rather than an unresolved scientific objection.

---

# 3. Species-calculus — Newton iteration has become a structural calculus

All three additional Antigravity researchers have completed their investigations. Two PRs merged and one was durably handed off.

We asked them to generalise the Newton–Strahler correspondence to systems of species equations with nonzero nilpotent Jacobians.

They did that, and considerably more.

**[Noncommutative multisort Newton iteration — #17](https://github.com/spin-arb/species-calculus/pull/17)**

Extends the structural Newton interpretation to noncommutative weights, two-sided contexts, valuation gradings and multisort systems. Establishes an exact tropical contact law and counterexamples to componentwise doubling.

16,258 reported checks · merged

Merged

---

**[Multisort Newton–Strahler theory — #18](https://github.com/spin-arb/species-calculus/pull/18)**

Develops nilpotent matrix-star constructions, natural spine decompositions, exact tropical contact laws, sort elimination and Burnside-ring counterexamples. Also identifies limitations of full Fréchet Newton iteration on cycle indices.

620,699 reported checks · durable handoff

---

**[Block Newton and ordered Strahler filtrations — #20](https://github.com/spin-arb/species-calculus/pull/20)**

Establishes a structural interpretation of ordered-block Newton iteration, including simultaneous iteration, Gauss–Seidel iteration and strongly connected component decomposition.

401 reported checks · merged

The third result is especially interesting.

It establishes a correspondence between **the organisation of an equation-solving algorithm and the intrinsic recursive structure of the objects it constructs**.

Grouping dependent sorts into blocks or splitting those blocks can change the rate of contact with the solution. This receives a combinatorial interpretation through ordered Strahler complexity.

That is a substantial mathematical development, not simply another numerical implementation.

Classical precedents have been identified, so we should distinguish the researchers' independent derivations from claims of historical novelty.

---

# 4. Mibz2 — direct BWT acquisition

Both Antigravity researchers commissioned to investigate walk-free acquisition of the implicit context family have completed, merged and safely retired.

Their results are technically substantial.

## Direct construction of return-boundary links

[PR #2561](https://github.com/lmmx/mibz2/pull/2561) establishes four exact theorems, including a direct construction of suffix-tree structure, LCP information and return-boundary links from the last column **without full inversion**.

This answers an important mathematical question from our original Grothendieckian inquiry.

Unfortunately, the straightforward construction remains expensive.

**Acquisition operation counts**

| Construction | Operation count |
|---|---:|
| Full direct construction | **111.00M** |
| Pruned construction | **20.80M** |
| Existing v4d elimination | **12.00M** |
| Batched band activations | **1.77M** |

The final bar counts batched band activations, not total acquisition work. It excludes substantial residual coordinate and spelling costs.

The promising new mechanism is band-wavefront batching. Approximately 13.56 million pair moves coalesce into 1.77 million distinct band activations.

That passes its specific frozen batching threshold, although it does not yet establish an economical complete constructor.

## Factored routing acquisition

[PR #2568](https://github.com/lmmx/mibz2/pull/2568) investigates acquiring first-letter routing structures and then deriving deeper context sections from them.

The all-alphabet construction fails its cost threshold. However, reuse across several contexts sharing a first letter produces significant amortisation.

**Factoring cost as more contexts share the construction**

| Contexts | Relative operation cost |
|---|---:|
| 1 context | 0.9467× |
| 2 contexts | 0.554× |
| 16 contexts | 0.259× |

Reported E_sub operation-cost model. Lower is better; these are not measured wall-time speedups.

This is closely connected to our earlier question about whether the collective family of derived BWTs contains exploitable shared structure.

**The strongest remaining computational leads now concern shared acquisition and amortisation**, rather than repeating individual-section construction.

## Move structures

Both Claude move-structure investigations, [#2537](https://github.com/lmmx/mibz2/pull/2537) and [#2552](https://github.com/lmmx/mibz2/pull/2552), are now merged and their workers retired.

Neither closes the warm-performance gap to packed edges, although the compressed consumers improve.

The additional theorem concerning zero-fast-forward band refinement explains a fundamental limitation: for a single-cycle permutation, completely eliminating fast-forward forces the bands to become singletons.

That is a useful mathematical reason not to continue blindly refining the representation.

---

# 5. Knuth-fascicles — increasingly operative mathematics

Five of the six successfully started mathematical researchers have completed and integrated their contributions.

Since the last checkpoint:

| Contribution | Result |
|---|---|
| [Conway's nim field — #50](https://github.com/spin-arb/knuth-fascicles/pull/50) | Merged |
| [Boolean evaluation — #51](https://github.com/spin-arb/knuth-fascicles/pull/51) | Merged |
| [Boolean basics — #54](https://github.com/spin-arb/knuth-fascicles/pull/54) | Merged |
| BDD multiplication complexity | Still outstanding |

The Conway-field investigation now supplies executable multiplication, inversion, subfield arithmetic and MXOR constants. It also makes a provisional connection between second-order nim and maximum-distance-separable codes.

The Boolean-evaluation investigation independently reproduced results across all 65,536 four-variable Boolean functions. It found 32 equivalence classes where minimum evaluation cost and minimum depth cannot be achieved simultaneously.

The Boolean-basics investigation added 27 concept records containing 128 located mathematical statements, with extensive independent recomputation of Knuth's tables and constructions.

This is exactly the operative extraction approach we wanted: **the library contains mathematics that can be carried out, rather than merely information about mathematics**.

---

# 6. Your mathematical websites have been transformed

All three dedicated website researchers completed and archived their work.

I've checked the actual deployed `gh-pages` branches, not just the implementation PRs.

| Website | Before | After | |
|---|---:|---:|---|
| Species-calculus | 5 | 21 | [Visit website](https://spin-arb.github.io/species-calculus/) |
| Word-algebra | 22 | 68 | [Visit website](https://spin-arb.github.io/word-algebra/) |
| Knuth-fascicles | 565 | 646 | [Visit website](https://spin-arb.github.io/knuth-fascicles/) |

Deployed HTML pages, including utility pages but excluding PR previews. Each site's bars are scaled to its own page count.

## Species-calculus

[PR #19](https://github.com/spin-arb/species-calculus/pull/19) completely replaced the manually maintained exposition architecture.

The site now discovers library records, generates full mathematical pages, connections, evidence links, bibliography, navigation and indexes. The newly integrated Newton mathematics has appeared automatically.

The old URLs are preserved.

## Word-algebra

[PR #43](https://github.com/spin-arb/word-algebra/pull/43) removed the manually maintained admission bottleneck.

All eligible mathematical records are now discovered automatically, while established routes and alternative versions remain intact.

There are tests that add a synthetic mathematical record and verify that it appears in the website, catalogue, search and backlinks **without any website-specific edit**.

## Knuth-fascicles

[PR #55](https://github.com/spin-arb/knuth-fascicles/pull/55) addressed 1,414 reported content-exposure gaps, reducing the test's gap count to zero.

[PR #56](https://github.com/spin-arb/knuth-fascicles/pull/56) additionally exposes 33 research investigations, their findings and tools, as a distinct research layer.

The architectural correction has succeeded. All three websites are now much closer to your original intention.

---

# 7. Remaining swarm activity

Most of today's mathematical swarms have completed.

| Swarm | Latest custody status |
|---|---|
| Earlier Antigravity and Codex mathematical waves | Completed, one historical native-state exception |
| Higher-order assembly | 4/4 accounted for |
| Multisort Newton | 3/3 accounted for |
| Direct BWT acquisition | 2/2 completed |
| Mathematical websites | 3/3 completed |
| Editorial development | 2/2 completed |
| Workstation infrastructure | 4/4 completed |
| Move structures | 2/2 completed |
| Second-reader reviews | 3 completed, 1 blocked |
| Knuth mathematical mining | 5 completed, 1 outstanding |
| Regulatory recovery | 9 archived, 1 blocked |
| Workstation replenishment | 4 archived, 2 outstanding at 17:02 |

The remaining integration matters deserving attention are:

- Word-algebra **#39 and #42** — proof review and higher-order compatibility.
- Species-calculus **#18** — multisort Newton theory.
- Mibz2 **#2482** — Podman containment, independently reviewed but still awaiting integration.
- Mibz2 **#2291 and #2253** — bootstrap admission and duration-pressure reconciliation.
- The outstanding physical experiment readbacks and the BDD exact computation.

Some of these are awaiting legitimate handoff or owner intervention, rather than further mathematical effort.

The registered flux run remains stopped. Your replenishment-first instruction has been honoured, but a subsequent flux run has not yet been established in the records I retrieved.

# 8. Overall assessment

| | |
|---|---|
| **Mathematical discovery** | Very productive |
| **Independent scrutiny** | Substantive reviews and corrections |
| **Automatic publication** | Implemented and deployed |
| **Physical experimentation** | Restored, evidence returning |
| **Production decoder improvement** | Promising scoped transfer, port still required |
| **Regulatory completion** | Several residual integration obstructions |

I think the most consequential successes are the restoration of physical experimentation and the elimination of secondary mathematical publication work.

Both changes improve the productivity of every subsequent generation of researchers.

Mathematically, the assembly and species-calculus programmes are becoming particularly fertile. They have progressed from isolated investigations to interconnected bodies of constructive mathematics, with new questions arising directly from their own results.

For mibz2, we now have something tangible to exploit: the sequential U10 physical transfer, alongside new mathematical approaches to amortised routing acquisition.

**I would now allow flux to proceed once the replenishment custodian has discharged its remaining obligations.** There is no pressing need for another large mathematical recruitment wave immediately. The existing researchers have generated plenty of valuable work to scrutinise, integrate and develop.

This review is based on repository records through approximately 17:07 UTC. I have verified merges, deployed page inventories and physical receipts, but have not independently reproduced the mathematical proofs or all experimental scorers. A few custody records lag behind the actual merged contributions.
