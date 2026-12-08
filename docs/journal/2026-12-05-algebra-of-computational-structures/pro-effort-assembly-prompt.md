# A second prompt for the primitives: assembly under partial observation

6 December 2026, 19:19. Dot read [the first prompt](pro-effort-primitives-prompt.md) and pointed
out that it organises the search around first-return induction. Dot proposed a second candidate
primitive: **assembly under partial observation**. First return asks what happens between visits
to marked rows, given the whole word. Assembly asks the reverse: given the local systems, what
whole words could they have come from?

The owner asked for a separate prompt on that question, for a fresh ChatGPT chat at Pro effort
with no history, so with substantially more grounding in the repositories. The prompt is
preserved verbatim below. It asks for its result in [assembly.md](assembly.md), written without
reading primitives.md, so that the two answers can be compared.

````text
You are starting with no context. Spend the first part of this work reading; it is the most important part. Then work in your most rigorous mode: definitions first, full proofs, explicit standing for every statement. No survey, no list of options, no encouragement. One construction, built properly.

PART 1. GROUNDING (do this first, and report it)

The material is in four public GitHub repositories. Record the commit SHA of each default branch when you start, and cite every statement by repository, path and SHA.

Read the sources themselves, not summaries. Where my description below disagrees with a source, the source wins; say so.

1. The problem and its computational ground: lmmx/mibz2, a bzip2 decoder whose inner loop inverts the Burrows–Wheeler transform.
   - docs/site/blog/2026-11-18-cutting-the-loop-open.md. How the shipped decoder ("Open") works:
     - it keeps a set S of rows and cuts the arrows leaving them;
     - it decodes by the first return g = P∘LF_v on S.
     Work through its worked example by hand.
   - research/composition-probes/open-selective-contraction/RESULTS.md. Where Open's remaining work lies:
     - on 116 held-out Wikidata blocks (104.4 MB), Open takes 13.53M edges;
     - 62.7% of those visits fall in the 17% of bytes that occur once, at 2.09 bytes per visit, against 17.20 elsewhere.
   - docs/journal/2026-12-05-algebra-of-computational-structures/, the research journal. Read in this order:
     - direction.md
     - derivation-composition-and-branching.md
     - extended-derived-bwts-and-the-primary-index.md
     - return-boundaries-and-the-implicit-context-family.md
     - from-decomposition-to-assembly-and-period-transitions.md (the turn from taking words apart to assembling them)
     - depth-one-columns-and-context-family-reconstruction.md
     - depth-one-reconstruction-check.md
     - depth-one-reconstruction-independent-verification-and-enrichment.md
     - context-family-fibres-and-interval-tree-conjecture.md
     - binary-reconstruction-and-higher-alphabet-forgetting.md
     - algebra-of-forgetting.md
     - complete-period-histories-and-partial-observations.md
     - decompression-primary-after-wavefront-stop.md
     - residual-open-work-and-the-speed-budget.md
     - constructive-synthesis-campaign.md
     Run the Python checkers in that folder where a statement you rely on depends on them.
   - frontier/atlas/products/2026-12-06-long-chain-global-certificate.md. The newest structural result: derived-column runs count the phrases of the r-index's Φ.
   - Do NOT read primitives.md in that folder if it exists. A parallel investigation is building a different candidate primitive there, and the two must be independent so they can be compared.

2. The assembly mathematics: spin-arb/word-algebra, library/ (see library/README.md for the record schema).
   - Laws:
     - local-cyclic-order-realisability.md (the binary local-cycle map is injective; the (n, n) family whose two local orders are each realisable but not jointly, starting at (3, 3));
     - local-cyclic-overlap-compatibility.md;
     - multi-letter-local-cyclic-compatibility.md;
     - multiletter-local-cycle-compatibility.md;
     - pbr-global-compatibility-and-obstructions.md (pairwise and adjacent compatibility do not imply global);
     - local-cycle-catalysis-thresholds.md;
     - ebwt-multi-necklace-first-return.md;
     - context-family-fibres-and-enrichment.md;
     - return-derivation-branching-bwt.md;
     - compatible-cut-derivation-composition.md;
     - adaptive-period-history-queries.md;
     - adaptive-period-history-query-complexity.md;
     - adaptive-period-history-witness.md.
   - Constructions:
     - local-cyclic-order-assembly.md;
     - local-cyclic-overlap-assembly.md;
     - overlap-splice-and-compatibility-assembly.md;
     - universal-catalysed-cycle-assembly.md;
     - local-cycle-fibre-enumeration.md;
     - context-family-enrichment-reconstruction.md;
     - period-history-observation-bases.md;
     - partial-period-histories/;
     - cyclic-observation-return.md;
     - ebwt-swap-surgery.md.
   - Operators: guarded-first-return-pullback.md and schur-guarded-first-return.md.

3. The structural calculus: spin-arb/species-calculus, library/.
   - differentiation-and-forgetting.md
   - derivative-as-restriction.md
   - noncommutative-evaluation.md
   - functorial-composition-as-restriction.md
   - constructions/one-hole-word-contexts.md
   These concern building against evaluating, and what operations forget.

4. Classical algorithmic background, as needed: spin-arb/knuth-fascicles, inventory/. These are records of Knuth's freely available drafts, for example the concepts prime-string and de-bruijn-cycle, and unit pf2a/7.2.1.1.

Before Part 2, write a grounding section of at most two pages. For each item it states:
- the precise statement, in your own words;
- its location;
- its standing (proved, checked exhaustively up to some size, conjectured);
- the hypotheses it needs (primitive or not, one necklace or several, alphabet size).

List every disagreement you find between sources. Include these witnesses, each verified by you:
- aacabab against aacacab;
- aacbac against abacac;
- aabbcc against aaccbb;
- the (3, 3) obstruction;
- the doublet family of (σ−1)! necklaces.

PART 2. THE QUESTION: ASSEMBLY UNDER PARTIAL OBSERVATION AS A PRIMITIVE

First-return induction answers this: given the whole word and some marked rows, what happens between visits? The assembly results answer the reverse: given local systems, which whole words could they have come from?

The evidence shows that both failures of assembly occur:
- None: local orders each realisable, jointly impossible (the (3, 3) family; pairwise without global compatibility).
- More than one: aabbcc and aaccbb share their whole family of canonical derived columns yet emit different bytes; the doublet family; ternary fibres.

Binary is the exception: the two depth-one columns determine the block.

I want you to find out whether assembly under partial observation is the right primitive for this body of mathematics. If it is, build it.

WHAT I WANT

A. The primitives.
   - Define observations: what a local system records, and what it is a system over.
   - Define assembly: the relation or functor from global objects to compatible families of observations.
   - Define fibres: the set of global objects with given observations.
   - Define enrichment: added information that shrinks a fibre.

   Choose the setting that makes the results above natural. That might be a sheaf or stack of local systems with a descent condition, a constraint system with a solution functor, or something else. Justify the choice in one paragraph against the alternatives you rejected.

   Building a structure and evaluating it must stay distinct, and cost must be part of the structure: acquiring an observation, or an enrichment, has a price in a stated model.

B. Re-derive. Prove each of the following from the primitives, or prove it falls outside them and say what is missing:
   - binary injectivity;
   - ternary non-injectivity and the size of its fibres;
   - the (3, 3) obstruction and the failure of pairwise-to-global compatibility;
   - depth-one columns plus the interval tree determining every derived column;
   - local first-return permutations being strictly coarser than columns;
   - the doublet family;
   - the faithfulness of complete binary period histories up to exchange of letters, and the adaptive query bounds.

   Compression of proofs is the test of the definitions. If the proofs are not shorter or more conceptual than the originals, the primitives are wrong. Iterate before writing.

C. One new theorem about minimal enrichment. Characterise the least extra information that makes assembly unique, in general or for a class you define precisely. Candidates include the cohomological or combinatorial invariant that measures the fibre, and the obstruction that measures emptiness. Prove it, with the witnesses above as test cases.

D. The decoder question, held to the ground. What is the least extra information that makes the decoder's next destination and its exact bytes unambiguous? Can that information be obtained cheaply from what the decoder already has?
   - What the decoder has: the last column L, delivered as a Huffman-coded MTF/RLE stream; letter counts; the primary index; any kept set it chooses.
   - Cost: state it in work, dependent-read depth, memory traffic and storage.
   - Comparison: against Open's edges, and in particular in the once-used region where Open spends most of its visits.
   - What counts: either a proof that some tempting representation can never be enough, or one precise shortcut with the Open steps it displaces and what acquiring it would cost without first walking them.
   - Facts to respect: explicitly building a derived column lost on real hardware, at 2.46–3.00× Open with construction and emission paid, because it cost more total work. No credit for information the decoder would have to discover by walking.

E. Self-check. Test the definitions against every named witness and against the wavefront result. Report any place where the theory predicts something the evidence contradicts.

F. Only after A–E. In at most one page, state how assembly relates to first-return induction. If they are adjoint, dual or otherwise formally related, prove it; if not, say what separates them.

STANDARD
- Every statement is marked proved, checked (with how), conjectured, or taken from a cited source with its path and SHA.
- Small cases are worked explicitly where a proof depends on them.
- Do not invent results the repositories do not contain. Do not inflate an analogy into a theorem.
- Prefer one deep, correct construction to breadth.

OUTPUT
Write the result to lmmx/mibz2 as docs/journal/2026-12-05-algebra-of-computational-structures/assembly.md, grounding section first, committed as Louis Maddox <louismmx@gmail.com> with no AI attribution in the commit. Then give me a summary of at most one screen:
- the primitives in one paragraph;
- the theorem from C;
- the answer to D;
- the single thing that most surprised you.
````
