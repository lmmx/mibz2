# A prompt for the primitives

6 December 2026. The owner asked Claude for a prompt to give ChatGPT at Pro effort, aimed at
the foundational act the constructive-synthesis programme lacked. Both the owner's request and
Claude's response are preserved verbatim. The prompt asks for its result to be written to
[primitives.md](primitives.md).

## Owner prompt (18:59)

alright now give me a prompt to give chatgpt on pro effort in which i ask it to do something that will be useful. pro effort can put chatgpt into something like a proof checking and proving mode, and it can think in a mathematical logical way far better than the usual chatty mode. it just needs a good prompt. i feel here we have a ton of material in a ton of repos and we are making a synthesis programme but we are missing some bigger spark of intellectual guidance and ambition towards the primitives that will seal its fate to be a big win. we must prompt for this in the right way.

## Claude response

Here's a prompt built for Pro's proving mode. It asks for one deep act: find the primitives in which the existing theorems become easy and the decoder becomes a defined object. It gives exact test cases to keep the theory honest and requires full proofs.

````text
Work in your most rigorous mode: definitions first, full proofs, explicit standing for every statement. No survey, no list of options, no encouragement. One construction, built properly.

THE SITUATION

Across four repositories we have accumulated a large body of proved and checked combinatorics of words, permutations and structures:
- lmmx/mibz2, especially docs/journal/2026-12-05-algebra-of-computational-structures/;
- spin-arb/word-algebra library/;
- spin-arb/species-calculus library/;
- spin-arb/knuth-fascicles inventory/.

We are launching a constructive-synthesis programme over it (constructive-synthesis-campaign.md and frontier/claims/grothendieckian-synthesis.toml in mibz2). What the programme lacks is the foundational act: the right primitives. I mean a small set of objects, morphisms and operations so well chosen that our scattered theorems become formal consequences, and the computational problem becomes a question inside the theory instead of beside it. That is the Grothendieckian move. We do not crack the nut directly; we raise the sea until it dissolves. I am asking you to make that move.

Read the sources themselves, not summaries. Where something below disagrees with a source, the source wins. Say so.

THE MATERIAL THE PRIMITIVES MUST ABSORB
Each of these should become a short consequence of your definitions, or you must explain precisely why it does not.
1. The derived-BWT theorem. On the rows beginning with a context w, the return words form the BWT of the derived word over return words ordered by complete return words. Also composition D_v∘D_w = D_{η(v)w} and primitivity (derivation-composition-and-branching.md).
2. The extension to several necklaces (the extended BWT) and the transport of bzip2's primary index as a pair (π_W, δ_W) (extended-derived-bwts-and-the-primary-index.md).
3. The return-boundary theorem. H(P) is the longest prefix of P recurring inside P. The gap formula gives which contexts a pair of adjacent rows separates. Rotation order alone does not fix the derived columns: aacabab against aacacab (return-boundaries-and-the-implicit-context-family.md and its independent check).
4. Forgetting:
   - depth-one columns plus the interval tree determine every derived column;
   - local first-return permutations are strictly coarser (aacbac against abacac);
   - the two depth-one columns are injective on binary blocks, periodic ones included;
   - aabbcc and aaccbb share their whole family on three letters;
   - the doublet family of (σ−1)! necklaces shares one family
   (algebra-of-forgetting.md, binary-reconstruction-and-higher-alphabet-forgetting.md, the depth-one notes; word-algebra's assembly laws, local cyclic-order realisability, pairwise against global compatibility).
5. Clocks:
   - partial clocks form a torsor sheaf whose obstruction to gluing is a Čech class;
   - Proposition 8: cheap membership need not give cheap phase, in the successor-query model only;
   - the field-coset clock
   (compatible-cuts-and-equivariant-clocks-synthesis.md).
6. Newest. The chains of the first-hit theorem are exactly the phrases of the r-index's Φ, and derived-column runs count Φ-phrases (frontier/atlas/products/2026-12-06-long-chain-global-certificate.md).

THE GROUND THE PRIMITIVES MUST CONTAIN
These are measured facts. Primitives that cannot express them are the wrong primitives.
- The shipped decoder (Open) is first-return induction. It keeps a set S of rows containing the primary row, cuts the arrows leaving S, and decodes by the first return g = P∘LF_v on S, where v is the word of kept letters and P sends entrances to exits along the open paths (docs/site/blog/2026-11-18-cutting-the-loop-open.md). The derived-BWT theorem is the special case where S is a context interval and the first return is itself the LF of a word.
- On 116 held-out Wikidata blocks (104.4 MB), Open takes 13.53M edges, about 7.7 bytes each.
- 62.7% of those visits fall in the 17% of bytes that occur once, at 2.09 bytes per visit, against 17.20 elsewhere (research/composition-probes/open-selective-contraction/RESULTS.md).
- Four walks run concurrently from sixteen free starting rows, giving 3.153 of 4 effective lanes. Output stays in pieces.
- Building the derived column explicitly lost on real hardware: 2.46–3.00× Open with construction and emission paid. It lost on total work (about 37M dependent steps against 13.53M), not on dependency depth.
- Cost has at least six separate dimensions: work, span, memory traffic, temporary storage, output assembly, and marginal upstream cost (Huffman, MTF and RLE decoding are paid anyway). Hardware throughput is roughly R = p·q·b/ℓ.

WHAT I WANT
A. The primitives. Define the objects and morphisms, and the operations among them: induction, derivation, composition, forgetting, gluing, evaluation. Requirements:
   - Open, every kept set S, the derived BWT and the residual are all objects or morphisms of the theory.
   - Derivation at a context is one instance of a general operation, not the definition.
   - Building a structure and evaluating it are distinct.
   - Cost is part of the structure (a grading, a functor to a cost semiring, or whatever is right), so that computational viability is a property statable inside the theory. "Paying for itself" must become a theorem one could prove or refute.
   Choose one setting and build it. If you consider alternatives, say in one paragraph why you rejected them.
B. Re-derive. Prove items 1–6 above from the primitives, or prove each is outside them and say what is missing. Compression of proofs is the test of the definitions. If the proofs are not shorter or more conceptual than the originals, the primitives are wrong. Iterate before writing.
C. One new theorem. Prove at least one statement that could not even be stated before. The best candidates concern the choice of S: what the theory says about which kept sets are optimal under a cost, and what invariant of the block the residual is.
D. One sharp conjecture with computational consequence. State it precisely, say what would falsify it on a finite block, and say which Open edges it would displace, in which region, at what acquisition cost. It must respect the ground above: no credit for structure the decoder would have to discover by walking.
E. Self-check. Test the definitions against every named witness above (aacabab/aacacab, aacbac/abacac, aabbcc/aaccbb, the doublet family, Proposition 8's oracle, the field-coset clock) and against the wavefront STOP. Report any place where the theory predicts something the evidence contradicts.

STANDARD
- Every statement is marked proved, checked (with how), conjectured, or taken from a cited source with its path.
- Small cases are worked explicitly where a proof depends on them.
- Do not invent results the repositories do not contain. Do not inflate an analogy into a theorem.
- Prefer one deep, correct construction to breadth.

OUTPUT
Write the result to lmmx/mibz2 as docs/journal/2026-12-05-algebra-of-computational-structures/primitives.md, committed as Louis Maddox <louismmx@gmail.com> with no AI attribution in the commit. Then give me a summary of at most one screen: the primitives in one paragraph, the theorem from C, the conjecture from D, and the single thing that most surprised you.
````

Two choices in it are deliberate:

- **Proof compression as the test.** Requiring the existing theorems to become shorter consequences is the most reliable check that the primitives are right, rather than just a fresh layer of notation.
- **The new theorem asks about choosing the kept set.** The shipped decoder is a particular choice of kept set, and the derived BWT is another. A theory where "which kept set is best for a given cost" becomes a theorem is where the mathematics and the speed would actually meet.
