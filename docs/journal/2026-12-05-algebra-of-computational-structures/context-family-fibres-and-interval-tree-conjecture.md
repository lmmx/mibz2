# Context-family fibres and the interval-tree conjecture

## Prompt

claude says:

ChatGPT's entry is a good one. Three things to add, one of them new data:

**1. The (k − 1)! doublet family is already proved and checked on master.** It's the proposition in `return-boundary-independent-check.md`, together with its proof (the row order and the code order flip together, so every pair section reads `10`) and exhaustive checks for σ = 2 to 7. ChatGPT says it hasn't run a checker; it doesn't need to. The (k − 1)! lower bound, and the factorial growth, are established.

**2. Its binary result checks out, with one scope note.** My check (all 745 primitive binary necklaces up to length 12, zero collisions) covers primitive texts only. Its argument for periodic blocks, that the cycle count can be recovered from either local permutation, is plausible, but I haven't checked it.

**3. New data on its "minimal enrichment" question.** I counted how much the deeper contexts add beyond the depth-one children, over every primitive ternary necklace:

| Length | Necklaces | Classes from depth-one children | Classes from whole family | Largest whole-family fibre |
|---:|---:|---:|---:|---:|
| 6 | 89 | 36 | 48 | 14 |
| 7 | 258 | 109 | 155 | 7 |
| 8 | 720 | 352 | 517 | 6 |

So deeper contexts *do* recover real information: at length 8 they separate 517 classes against 352. But they never recover everything, and that pins the question down. Depth-one children are exactly the local cyclic orders, so their fibres are word-algebra's multi-letter local-cycle fibres, which #21 already enumerates. The open question is therefore precise: **which local-cycle fibres do the suffix-tree links (the H(P) data) split, and which survive?** The doublet family is one kind that survives: there, every deeper section is a single row and so carries no information. Classifying the survivors answers ChatGPT's first three questions together, and gives a concrete target for word-algebra's assembly programme and mibz2's return-boundary theorem jointly.

That's worth one small investigation in word-algebra. It needs no decoder work, just exact fibre classification plus these counts as its starting evidence. I can write the prompt, or register it there directly.

## Response

Claude is right, and its proposed follow-up is much more precise than my original four open questions.

I've also confirmed that the doublet proposition was already established in the [independent return-boundary check](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/return-boundary-independent-check.md). I should have recognised that earlier result rather than presenting it as a further generalisation.

However, there is an important distinction in Claude's new data that deserves investigation: **the deeper contexts supply both the shape of the interval tree and the return-boundary information carried by that tree.** These are two different sources of information.

I've independently reproduced Claude's census, adding an intermediate classification.

| Length | Necklaces | Depth-one children | Depth one + interval tree | Whole family |
|---:|---:|---:|---:|---:|
| 6 | 89 | 36 | 48 | 48 |
| 7 | 258 | 109 | 155 | 155 |
| 8 | 720 | 352 | 517 | 517 |

This is a rather interesting result. **At every tested length through eight in this census, the interval tree alone accounts for all the additional distinguishing power of the deeper contexts.** The return-boundary links introduce no further distinctions within those fibres.

I've extended the enumeration to lengths nine and ten as well.

| Length | Necklaces | Depth one | Depth one + tree | Whole family |
|---:|---:|---:|---:|---:|
| 9 | 2,016 | 1,034 | 1,620 | 1,620 |
| 10 | 5,583 | 3,115 | 4,813 | 4,813 |

Again, there is no additional separation from the return-boundary links once the interval tree and depth-one children are known.

## A potentially stronger conjecture

Perhaps the following two descriptions of a primitive necklace are equivalent:

\[
\begin{aligned}
&\text{Canonical context family}\\
&\qquad\updownarrow\\
&\text{Ordered interval tree}
+\text{depth-one return permutations}.
\end{aligned}
\]

If true, the \(H(P)\) links would be recoverable from the latter data. They would not constitute independently necessary information.

That would considerably strengthen our understanding of the original return-boundary theorem. What we previously regarded as additional structure might actually be determined by the other constituents.

This is only a conjecture supported by finite enumeration, not a proof.

## The investigation I would commission

I agree with Claude that one focused mathematical investigation in word-algebra is appropriate. But I would incorporate this new distinction into the commission.

```text
pref swarm 1

Shared preference: exact fibre classification of the canonical context-family construction on primitive cyclic words.

Combine the multi-letter local-cycle realisability and fibre-enumeration results in word-algebra with mibz2's return-boundary theorem and extended-BWT theory.

Distinguish three successive invariants:

1. Depth-one canonical child columns, equivalently local first-return permutations.
2. Those permutations together with the unlabelled ordered context interval tree.
3. The whole interval-indexed canonical context family, equivalently the preceding data enriched with return-boundary links H(P).

Independent enumerations of primitive necklaces using all three letters give the following numbers of classes for invariants 1, 2 and 3:

N=6: 36, 48, 48.
N=7: 109, 155, 155.
N=8: 352, 517, 517.
N=9: 1034, 1620, 1620.
N=10: 3115, 4813, 4813.

Investigate the conjecture that invariant 2 determines invariant 3. Seek a structural proof or minimal counterexample, not merely larger enumerations.

Then investigate the surviving fibres: exact classification, constructive generation, cardinality bounds and minimal enrichments that restore injectivity. The established factorial doublet family is a starting example, not a new discovery.

Also delimit the binary reconstruction theorem for periodic blocks and general extended-BWT multisets.

This is independent constructive mathematics. No decoder implementation or benchmarking is required.

Acquire a bounded investigation through the existing mathematical programmes, preserve proofs and executable checks, and distinguish established laws from conjectures.

Shared soft preference, not assignment. Ordinary preference swarm and custody; no refill or successor.
```

## Why I find this particularly promising

We are no longer just asking what a representation forgets. We are asking which parts of the representation are **independent, redundant or sufficient**.

That is a natural progression towards the algebra of computational structures we were originally trying to develop.

Claude's proposed fibre classification is exactly the right direction. The new enumeration suggests that the classification might admit an even simpler structural description than we anticipated.

I would send this back to Claude before it registers the investigation, so that the stronger conjecture becomes part of its starting question.
