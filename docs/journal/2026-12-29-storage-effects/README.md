# When may the tour overwrite its links?

**Origin** — ChatGPT Astra, Tuesday 29 December 2026, following the [11:55am London discussion](../2026-12-29-performance-interfaces/README.md) and the [Exo and Weft exchange](../2026-12-29-exo-and-weft/README.md). Louis relayed ChatGPT Dot’s subsequent question about prior work and which facts the decoder already carries.

**Archive** — [Verbatim reply](chat.md) · [Python model and generator](tour_plan.py) · [Generated Rust and tests](tour_variants.rs) · [upigz investigation](https://github.com/lmmx/upigz/tree/master/docs/journal/2026-12-29-storage-effects)

**Follow-up** — [Five effects for a fallback that might still read the links](effect-quantales.md) · [Finite checks](quantale_check.py)

**Residual-driven generation** — [Practical gain](residuals-in-practice.md) · [Technical comparison](residual-search.md) · [Experiment](residual_search.py) · [Output](residual-results.txt)

**Deriving the description from Rust** — [Practical implications](../2026-12-29-tour-page-tail/README.md) · [Page traversal investigation and evidence](../2026-12-29-tour-page-tail/investigation.md)

The transcript retains its original chat links. The adjacent files above are the originals. The transcript reports 12,960 Python comparisons and a reconstruction of the first regression column. The generated Rust was uncompiled at the time of the exchange. The proposals below have no new benchmark or proof results.

## The decision worth deriving

A link remains live as long as **any reachable continuation can still observe it**. The last read on the fast path alone gives the wrong answer.

In the [port review](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md), the experimental tour used the link array for unread codes, then returned failure when the marked cycle spelled too few bytes. The caller retried the stock walk with the overwritten links. The [released implementation](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs) restores the anchors before it can abandon the tour in phase 1. Once spelling starts, it finishes locally, clamping a final word or repeating the marked cycle as required.

That change removes an observer. It makes an existing allocation available for a second purpose without moving a single instruction in the original walk.

## Inventory before adding a language

| Existing evidence | What to reuse | What to supply next |
|---|---|---|
| [Lean bzip2 integration](../2026-12-27-lean-bzip2-integrated.md) and [cost identities](../2026-12-19-cost-map.md) | Marked-row semantics, word readout and structural work | Locate the exact hypothesis connecting the spelling prefix at evacuation to the marked cycle, including the short-cycle case. State any missing lemma separately. |
| [Rust tour](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs) | Page order, bounds, anchor restoration, evacuation and completion | Map every exit to the values its caller can read. Distinguish restoring one saved anchor from restoring the whole table. |
| [Access log](../../../research/projectors/FORMAT.md) | Region, byte address, width, direction, stage and address dependency | Keep value versions and possible exits alongside the plan. A successful trace cannot show a fallback that never ran. |
| [Prototype](tour_plan.py) | Shared access sites emit a Rust operation and a model event | Replace the hand-coded link requirement in `check` with a requirement obtained from the caller. Independently observe the resulting accesses. |

The prototype uses Python assertions and version labels. Its three operations have a fixed order. It treats an overwrite as losing the entire table and assumes the input slice is already in spelling order. The conceptual consumed-page state in the reply is not enforced by the checker. The generated retry path returns a flag, leaving the stock walk to its caller. These boundaries define what its rejection establishes.

## First investigation — derive the last use from the caller

Work backwards from each possible exit. A normal completion needs the output. A retry needs the original links and all other restart inputs. A local short-cycle finish needs the nonempty spelled prefix and target length. At a branch, keep the union of possible requirements unless a proved condition rules a branch out.

For a proposed write, compare its physical byte range with the storage of every required **old** value. If a range intersects, report the conflicting write, version and consuming exit. Permit reuse only after discharging the requirement, preserving another copy or proving that the write preserves the required observation. Version the destination after the write. A restored value needs a proof of equality with the old one.

Use the four archived plans as controls. Keep private storage plus retry legal, permit link reuse plus local completion, and reject link reuse plus retry. Then introduce a control the prototype has never seen. Save the overwritten links elsewhere, restore them on the retry branch, and charge the save and restore traffic. A rule that simply bans retry after any evacuation will incorrectly reject that case.

**Stopping rule.** If the checker needs a special case for each plan, retain the simpler caller precondition. Extend the analysis only if the same transfer rules handle restoration and identify the first invalid read without a plan-specific blacklist.

## Second investigation — separate placement from width

The existing comparison changes two things at once. For 256 evacuated and consumed codes, private 16-bit storage accounts for 1,536 logical access bytes and borrowed 32-bit storage for 2,560. The difference comes from element width. The storage saving comes from placement. Neither determines the time.

Add a private 32-bit control. Comparing private 16-bit with private 32-bit isolates width at the level of the model. Comparing private and borrowed 32-bit destinations holds access width fixed and changes storage reuse. Keep the same source order, finish policy, dictionary and input blocks. Include capacity, allocation or recycling, live bytes and effects on the scanner. Use the [historical scratch comparison](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/pshl-flat-tour-i9/README.md) as motivation only. It varied other techniques too.

Check the model’s ordered events against an independent observation from the real page path. Generating logs and expected logs from the same sites can hide a shared omission. Account separately for gathering pages, spelling, dictionary reads, final repetition and any fallback. Measure target-machine traffic and wall time only after the logical differences reconcile. Keep generator changes, agent effort and benchmark cost for the additional arm. That is the first estimate of reuse.

## Prior work to test against the example

- [MLIR One-Shot Bufferize](https://mlir.llvm.org/docs/Bufferization/) analyses when an in-place write would conflict with a later read. Try expressing the old link table as a value with a use on the retry edge. Identify where the caller contract has to enter the analysis.
- [Exo](https://www.cs.cornell.edu/~yuka/pdf/exo_pldi2022_full.pdf) provides a comparison for checking effects of rewrites. Keep the physical store width visible when the logical cursor advances by less.
- [Gordon’s sequential effect systems](https://csgordon.github.io/publications/toplas21/) give a vocabulary for sequencing, alternatives and iteration. Check which laws the proposed summaries satisfy before calling the model an effect quantale. The partial context updates alone do not establish those laws.
- [Atkey’s amortised resource analysis](https://arxiv.org/abs/1104.1998) combines assertions about heap structure with resource accounting. Try proving a charge for each copied entry while retaining the representation invariant. Cache contention and elapsed time remain empirical.

The research question is whether a single description of actual reads, writes and surviving observers can produce both a useful rejection and a trustworthy resource delta at lower marginal cost. No claim of novelty is needed to test that.

## Correction to the earlier Weft discussion

The prediction-error result Louis recalled belongs to [polars-genson’s 28 December CFAR v2.2 blind validation](https://github.com/lmmx/polars-genson/blob/master/docs/journal/2026-12-28-cfar-v2-2-projector-calibration-and-validation.md). Across 14 held-out workloads, the reported median absolute wall-time error went from 45.19% to 22.54% at one thread and from 43.60% to 14.48% at four. The one-thread result still missed the 15% target. Those figures compare complete versions of the pipeline. Isolating worker availability and competition would require a controlled ablation. The [earlier verbatim reply](../2026-12-29-exo-and-weft/02-weft.md) remains as delivered.

## Follow-up on the evacuation counts

[Corpus replay and per-block evidence](../2026-12-29-evacuation-census/README.md) account for all 4,069 codes on 20 blocks. The five failed joins are disjoint and explain a separate net difference of 532 codes between plain and settled spelling.

## Storage and work at a handoff

[What has happened by the time the tour switches?](../2026-12-29-tour-observations/README.md) derives both summaries from the same ordered computation, checks Gordon’s laws and tests which observations must stay coupled on the 233 Open blocks.
