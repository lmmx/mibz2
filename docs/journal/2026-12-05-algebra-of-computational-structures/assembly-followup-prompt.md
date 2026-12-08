# Follow-up prompt to the assembly response

6 December 2026, 19:58. Claude wrote this follow-up for the same ChatGPT Pro chat that produced the
assembly response, after [the review](assembly-response-review.md). The first-return prompt
([pro-effort-primitives-prompt.md](pro-effort-primitives-prompt.md)) is set aside for now. The
owner asked for a reprompt, and Claude's whole response, including the prompt, is preserved verbatim
below.

## Owner prompt (19:58)

ok what shall i reprompt with? the first return pro one seems to have failed we wont worry about it now

## Claude response

Send this to the same Pro chat that wrote `assembly.md`, so it keeps all its grounding. It makes it own up to the classical core and generalise the finding beyond the at-most-twice case. It then turns the one real lead into a test you can check: is Open's remaining work exactly the "choice" information? I've also committed the prompt to the journal as `assembly-followup-prompt.md`, so you don't need to ask.

````text
Good grounding, honest answer to D. Now go further. Five things, in this order, at the same standard (full proofs, explicit standing, small cases worked, checkers you actually run).

1. Name the classical core. Your theorem is the BEST correspondence (van Aardenne-Ehrenfest and de Bruijn 1951; Smith and Tutte 1941). Bigram counts make a word an Eulerian circuit of the bigram multigraph. Circuits correspond to arborescences times orderings of the non-last exits at each vertex, with weight Π(outdeg(v) − 1)!. In the at-most-twice regime that weight is 1, and your determinant is Kirchhoff's matrix-tree theorem. Say this in assembly.md and cite it. Then isolate exactly what is new: the minimal last-exit certificate, its characterisation, and the count of assemblies left after a partial set of answers. Prove the new part on its own.

2. Generalise to every multiplicity. For arbitrary counts, a word with fixed bigram counts is (arborescence, exit orderings). The BWT's last column L fixes both: the stable order of L is a choice of exit ordering at every letter. Prove precisely which part of this BEST data each of the following determines:
   (a) the interval-indexed canonical derived family (row intervals and their canonical columns, without the representative context words);
   (b) the depth-one columns;
   (c) the local first-return permutations.
   Your surprise is the at-most-twice case of (a). An independent recount confirms it: one family for each of the contents a²b²c (6 necklaces), a²b²c² (14) and a²b²c²d (90). At a³b²c, the 10 necklaces split into 5 families, the largest of size 4. If the representative context words are kept, almost everything separates (largest fibre 3). Explain the (3,2,1) split through your correspondence, and give the general formula or bound for fibre size in terms of BEST data. The target is a clean statement: "the canonical family is exactly the BEST data modulo X", with X identified.

3. Lift to contexts of order k. Replace the bigram graph of letters by the graph of length-k contexts, where nodes are the distinct k-factors of the cyclic word and edges are the (k+1)-factors. As k grows, more contexts occur once, so more vertices have out-degree 1 and their successor is forced. Define, for each k, the choice points: the vertices with out-degree at least 2, weighted by their free exit choices. Prove how the number and weight of choice points varies with k. Relate it to the BWT: a context's row interval, and the runs of L inside it.

4. The decoder conjecture, tested. The shipped decoder (Open) spends 62.7% of its 13.53M visits on 116 held-out Wikidata blocks in the 17% of bytes that occur once, at 2.09 bytes per visit (lmmx/mibz2 research/composition-probes/open-selective-contraction/RESULTS.md). Formulate and test this hypothesis: in that region, Open's visits are, up to a small factor, the choice points of the context graph at some order k. In other words, Open already pays only for choices and walks forced stretches cheaply.
   - If true, the residual is irreducible choice information at that order. Prove the lower bound for any decoder that reads L only through its runs.
   - If false, find where Open pays for forced steps. Those positions are a concrete target: state what a decoder would need to know to skip them, and what acquiring it would cost without walking (work, dependent-read depth, traffic, storage).
   Check it on synthetic blocks you generate. If you can obtain real blocks, use the bench data described in the mibz2 RESULTS.md and the bench-data branch. Otherwise say exactly which census would decide it, and which existing Open counters it needs.

5. Then, only then, say in half a page what this means for the programme. Is "the residual is choice information" the organising idea for the next phase? If not, what is?

Update assembly.md with all of this, then output the complete final assembly.md in one fenced block at the end of your reply. Your sandbox cannot push. I will have it committed from that text, as Louis Maddox with no AI attribution. Then give me a one-screen summary: what was classical, what is new, the answer to 4, and the answer to 5.
````

How it's built:

- **Items 1 and 2** stop it overclaiming. Naming the classical core makes it isolate what's actually new. The recounts I gave it make the generalisation testable, including the 3-2-1 split into five families.
- **Item 3** moves the theorem from single letters to contexts of length k. That's the level a decoder actually works at.
- **Item 4** is the payoff. Either the residual is irreducible choice information, which explains every STOP and gives a lower bound, or Open is paying for forced steps somewhere, which gives a precise target. Both outcomes are useful.
- **Publication.** Its sandbox can't push, so the prompt asks it to paste the full `assembly.md` at the end. Send me that text, or the bundle, and I'll commit it.
