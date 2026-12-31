# Which distinctions should a mibz2 performance interface retain?

**Origin** — ChatGPT Astra chat at 11:55am on Tuesday 29 December 2026 (London, GMT).

**Status** — Proposed investigations. The [verbatim response](chat.md) precedes this interpretation. The [upigz companion](https://github.com/lmmx/upigz/tree/master/docs/journal/2026-12-29-performance-interfaces) applies the same question to DEFLATE history.

Start by asking the interface to explain a decision it could never have made. Take two kernels with identical recorded abstract work and materially different times. What extra fact would have let an agent distinguish them **before paying for the benchmark**? Keep that fact only if it helps on a different family of changes.

## 1. Reconstruct the smallest failure from existing evidence

The [19 December cost map, §4](../2026-12-19-cost-map.md) gives a controlled example. A, B and V6 have identical elimination step traces on 233 Open blocks. Under the default i9 kernel build, the reported totals are 25.67, 23.37 and 18.75 ms respectively. A predictor that sees only the common trace must return one number. The best possible worst absolute error on those three reported totals is half the range, **3.46 ms**. This bound concerns those observations and that interface. It says nothing about the accuracy attainable with compiled-code features or about future runs.

Use the [per-block lineage table](../../../research/cost-map/results/lineage-233.tsv) for the first replay. Its times are VM kernel measurements. Keep the i9 aggregates separate. A single block row has paired arms, so splitting rows at random would put the same implementations in both training and validation.

| Contrast | Question for the interface | Cheapest candidate evidence |
|---|---|---|
| A → B | How much work disappears with checks? | Compare the compiled loop's checks and instructions. |
| B → V6 | Do narrower links change producer-to-consumer dependencies? | Inspect store and reload widths, overlapping addresses and spills. Use forwarding counters later to check the hypothesis. |
| B → Zorich | When do fewer batches leave the expensive work intact? | Retain tape writes, predecessor reads and run exits alongside batches. |
| V6 alone → integrated V6 | Which neighbouring cost absorbs the gain? | Inspect construction for calls introduced by buffer initialisation and count how often that path runs. |

Keep the last contrast as a test of scope. In the cost map, elimination saved 7.5 ms while construction added 6.4 ms. A good prediction of the isolated loop could still make a poor adoption decision. Record both predictions separately.

**First deliverable.** A small table of pairs with the input and build pins, observation scope, shared abstract trace, observed difference, uncertainty where available, and the cheapest feature that could have separated them. Mark missing evidence as unknown. Treat a difference within run noise as unresolved. Where only medians survive, leave uncertainty open.

## 2. Decide whether the next refinement earns its cost

For each comparable pair with a material difference, mark which candidate observables distinguish its members reproducibly. Give each observable a collection cost. Try a weighted test cover, starting with the observable that separates the most uncovered pairs per unit cost. A pair left uncovered is a useful question for the next agent. Two caveats matter.

- A mechanism name, commit ID or timing result can trivially separate known implementations. Exclude them as predictors. A feature available only after an i9 run belongs in diagnosis unless it can be obtained more cheaply for future candidates.
- A separating feature may predict the wrong direction. After selecting features, fit the change in log time within matched workload, machine, worker and placement conditions. Evaluate decisions on entire unseen mechanisms. Use the elimination family for discovery and reserve a spelling or walk family with comparable evidence for a first independent check.

Compare against the existing projector and a simple policy that chooses the largest measured conditional opportunity in the [ideal-parts matrix](../../../frontier/MODEL.md). Freeze a common shortlist budget. For candidate sets with complete matched outcomes, report the time lost by selecting the best shortlisted arm instead of the best eligible arm in the full set. Include the unchanged decoder as an option. Also report the number of builds, CPU time, workstation time and agent tokens where recorded.

**Stop or expand.** Freeze a material improvement threshold and cost budget before replay. Retain a refinement only if it reduces held-out decision loss at that budget, or achieves equivalent decisions more cheaply. If the archive lacks comparable outcomes, publish the missing comparisons. An unmeasured rejection cannot count as a correct prediction.

For a prospective check, draw a small, budgeted sample of rejections across mechanisms and predicted margins. Record sampling probabilities before measuring. This estimates how often early rejection hides a useful candidate. Keep rare or unmodelled mechanisms visible. The [18 December screen](../2026-12-18-performance-interface-and-ideation.md) already describes how a memory-only projector steered proposals towards memory changes.

## 3. Prove the differences that survive the replay

Extend the existing [Lean cost semantics](../../../research/lean-bwt/LeanBwt/Cost.lean) only where the replay identifies a useful distinction. A good first target is a paired ordinary and batched elimination on the same well-formed input and stopping rule.

1. State what the consumer observes, including the represented permutation, labels, marked position and emitted byte order. Compare those observations even if internal layouts differ.
2. Prove which ordinary steps a batch expands to, including ties, closure and stopping inside a run. Derive the difference in batch count and any invariant writes **for the specified implementation**. A match on 233 blocks alone cannot establish a universal write count.
3. Give the cost model a separate interpretation for predecessor dependencies. Summed work, longest dependency path and peak live storage have different composition rules. Avoid deriving one from another without a scheduling or lifetime argument.

The useful outcome could be a theorem that a whole family of batching schedules preserves a costly operation. That would let a later agent reject the claim that batching alone removes it. The theorem would leave open a cheaper implementation of that operation.

## 4. Use the same method to generate algorithms

Pick one [Atlas](../../../frontier/atlas/README.md) consumer, such as spelling a first-return tour. Give a small enumerator a grammar of summaries of consecutive tour segments. Begin with length, an exit row and a reference to a spelling recipe. Search for pairs of segments with equal summaries that produce distinguishable results in a common legal continuation. Include periodic blocks, a start inside a word, and wraparound.

A witness eliminates every proposed combiner that sees only that summary. Cache the witness and let an agent propose one missing field or operation. For surviving summaries, check composition against the reference, then measure representation bytes, construction, combination and consumption separately. Charge any retained backing data. A pointer to a fully decoded transcript would make the summary look artificially cheap.

**Decision.** Take a survivor into the existing product and constructor comparison only when its prebuilt consumer leaves a plausible construction budget on the target workload. If all candidates fail, retain the smallest witnesses and the precise grammar ruled out. That is reusable work for the next search.

## Reading the archived chat outside ChatGPT

The transcript preserves the original inline citation markers. These are the corresponding sources in order of appearance.

1. [Clarke et al., Counterexample-Guided Abstraction Refinement](https://web.stanford.edu/class/cs357/cegar.pdf)
2. [Approximation algorithms for the test cover problem](https://pure.tue.nl/ws/files/2021610/559540.pdf)
3. [Ji et al., AutoLifter](https://arxiv.org/abs/2202.12193) and the [authors' lab summary](https://pl.cs.pku.edu.cn/en/info/1082/1937.htm)
4. [RFC 1951, §3.2.3](https://www.rfc-editor.org/rfc/rfc1951.html#section-3.2.3)
5. [rapidgzip changelog](https://github.com/mxmlnkn/rapidgzip/blob/main/CHANGELOG.md) and [Bille et al., Decompressing Lempel-Ziv Compressed Text](https://arxiv.org/abs/1802.10347) ([paper](https://www2.compute.dtu.dk/~phbi/files/publications/2020dlzctC.pdf))
6. [Qu et al., Relational cost analysis in a functional-imperative setting](https://www.cambridge.org/core/journals/journal-of-functional-programming/article/relational-cost-analysis-in-a-functionalimperative-setting/048CDEF0960FBB8C42704284E684CB1E)
7. [Poloczek, Wang and Frazier, Multi-Information Source Optimization](https://arxiv.org/abs/1603.00389)
8. [Exo](https://exo-lang.dev/) and [Exo 2](https://arxiv.org/abs/2411.07211)
