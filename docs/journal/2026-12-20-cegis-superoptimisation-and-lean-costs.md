# Counterexample-guided synthesis, superoptimisation and Lean cost proofs

*20 December 2026, about 22:45. Owner research notes and an advisory response, recorded together. Context: the day's exploratory sessions had mapped the walls around today's algorithm. The decoder algebra (#3816, #3818, #3823) showed that its search is limited by its law set rather than its search engine: five proved local equations reach only 16 equivalent pipelines, later 204 equations reach 80, and none clears the gate. The bottom-up floor map (#3830) showed that in a probe model with free computation only input and output transfers are forced (14.541 ms on Wikidata ×4), so the whole middle of the decoder is a matter of design rather than necessity. A counterexample-search session had been proposed: state counting claims of the form "every correct decoder needs at least k units of X", search small blocks exhaustively for cheaper correct decoders, and treat every counterexample as a candidate algorithm fragment. Louis then read about Souper, a superoptimiser built on counterexample-guided inductive synthesis (CEGIS), and asked whether anyone has combined CEGIS with Lean proofs of program cost to pursue speedups.*

## What the literature search found

Louis put two questions to a web search assistant. Its answers, summarised here with their cited sources, were as follows.

**Has anyone combined CEGIS with Lean cost proofs for speedups?** Not directly, as far as the search could find, though every piece exists separately. The reasons the two rarely share a loop:

- CEGIS needs an automated oracle that can falsify a candidate quickly and return a concrete counterexample input. That role is normally played by an SMT solver (Z3, cvc5). Interactive provers such as Lean are built to check proofs, not to search for counterexamples over arbitrary domains.
- Putting a proof assistant inside the inner synthesis loop is expensive. Performance-oriented synthesis tools usually evaluate cost with a fast static model, integer linear programming or real execution, and keep formal proof for final certification.

The closest existing work:

- **Verified equality saturation in Lean 4.** Projects such as SuperTensor-lean and AMO-Lean formalise rewrite rules, cost models and extraction in Lean 4, producing provably equivalent and cheaper programs. This is the same pattern as the decoder algebra built on 20 December.
- **CEGIS-driven superoptimisation.** Souper synthesises cheaper loop-free instruction sequences with CEGIS, proving equivalence and lower cost with an SMT solver rather than Lean.
- **Proof-carrying and proof-guided synthesis.** Frameworks such as Rupicola (Coq/Rocq), and Lean-backed synthesis pipelines driven by language models, verify that synthesised low-level code preserves semantics and meets resource bounds, generally using deductive rules or model-guided search rather than a counterexample loop.
- **Quantitative CEGIS (CEGIO, counterexample-guided inductive optimisation).** The verifier is extended to check a cost constraint, asking for a counterexample in which the candidate is slower than a target bound, so the loop converges on optimal programs.

The suggested architecture splits the work in two tiers. An inner loop runs fast synthesis (a language model or SyGuS solver with an SMT solver, possibly through Lean's SMT tactics) against both functional equivalence and a lightweight cost bound. An outer loop certifies the winner in Lean, with a cost monad or step-indexed semantics, so that the speedup is trusted without trusting the synthesiser.

**How does Souper use CEGIS?** Souper wraps an SMT-based CEGIS loop inside an outer loop over cost:

1. **Specification.** It harvests a target expression from LLVM IR as a left-hand-side DAG, together with its *path conditions*: branch facts known to hold wherever the expression executes. The goal is a right-hand side that computes the same result whenever those conditions hold, using fewer instructions.
2. **Outer cost loop, iterative deepening.** Rather than asking the solver to minimise cost, it fixes a budget and asks whether any program fits: cost 0 (a constant or an existing value), then one new instruction, then two, and so on up to a limit. The first budget that succeeds is minimal under the instruction-count model.
3. **Inner CEGIS loop.** For a fixed budget it encodes a pool of candidate instructions (Souper's IR operations except phi, including select for branchless conditionals) wired together by solver variables, then alternates two queries. *Synthesise:* find wiring and constants matching the specification on a finite set of example inputs; if none exists, no program fits this budget and the outer loop raises it. *Verify:* fix the candidate and ask for any input satisfying the path conditions on which it disagrees with the specification. If there is none the candidate is proved equivalent. If there is one, add it to the examples, block the failed circuit, and synthesise again.
4. **Bit widths.** Because LLVM IR operates on arbitrary widths (i1, i8, i64 and so on), the encoding constrains the wiring so that only width-compatible instructions connect.

## How this maps onto mibz2

The fit is close, and it explains what the day's work was missing.

**Path conditions are what the floor map called guards.** The floor map's witnesses were cheaper decoders valid on a family of inputs, protected by a guard that delegates to the ordinary decoder when the family test fails. Souper's path conditions are the same object at the instruction level: facts known to hold where the code runs. In mibz2 those facts are often already proved in Lean: monotone buckets, the elimination loop's invariants, admission conditions for the Open path, the backward-observability quotients. A superoptimiser told those facts can find sequences that a compiler, which does not know them, cannot.

**The outer cost loop is the counting claim made operational.** "Every correct decoder needs at least k units of X" becomes "try budget k−1; if synthesis fails, k is the floor for this fragment under this cost model; if it succeeds, the program found is the cheaper fragment." Iterative deepening turns the floor-from-below question into a search with a definite answer for each fragment, which is exactly what the probe-model floor could not give for the middle of the decoder.

**The two-tier split is the right architecture, and half of it already exists.** Lean should not sit in the inner loop. The decoder algebra already uses Lean as the authority for every rewrite and the cost map as the extraction cost, which is the verified equality saturation pattern. What it lacks is a source of new laws: its own conclusion was that the law set, not the search, is the bottleneck. Counterexample-guided synthesis is that source. It synthesises new local equivalences, which Lean then certifies and the e-graph then composes. The pipeline would be: synthesis proposes, Lean certifies, the algebra composes, the cost map prices, the i9 decides.

**Two cautions carry over from the day's evidence.** First, Souper's cost is instruction count, and the day's real-data kernels showed that instruction count is not time on this machine: lane-crossing instructions competing for one execution port, register pressure and unpacking cost made forecasts for new operations 30–120% optimistic. A synthesised sequence must be priced with a measured kernel before it is believed, and the cost function should at least separate port-bound instructions. Second, Souper works on loop-free fragments. That suits the bodies of mibz2's hot loops (one Huffman decode step, one MTF update, one elimination step, one spell step), but not restructurings across stages, which remain the algebra's job.

## What to do with it

1. **Adopt the Souper architecture in the counterexample-search session.** Run it as an outer loop over cost budgets and an inner SMT-based CEGIS loop per fragment, with Lean-proved invariants supplied as path conditions, and Lean certification of each winner as a law exported to the decoder algebra.
2. **Run Souper itself on the hot kernels, as a cheap direct experiment.** Rust compiles through LLVM, so the IR of the inner loop bodies can be handed to Souper as it stands. Any rewrite it finds is hand-applied in Rust source, priced by a real-data kernel with machine-code parity confirmed, and only then considered. LLVM version compatibility between rustc 1.99.1 and Souper's pinned LLVM needs checking first.
3. **Keep cost in the verifier where it matters (the CEGIO idea).** For fragments where instruction count misleads, ask the verifier for a counterexample in which the candidate is slower than a bound under the measured price list, not just in which it computes the wrong answer.

## Sources

- Souper: a synthesizing superoptimizer — https://arxiv.org/abs/1711.04422
- John Regehr's blog on Souper — https://blog.regehr.org/archives/1252
- Cornell CS 6120 (spring 2025), superoptimisation notes — https://www.cs.cornell.edu/courses/cs6120/2025sp/blog/super-optimization/
- Counterexample-guided inductive optimisation (CEGIO) — https://arxiv.org/abs/1704.03738
- AMO-Lean: towards formally verified optimisation via equality saturation in Lean 4 — https://blog.lambdaclass.com/amo-lean-towards-formally-verified-optimization-via-equality-saturation-in-lean-4/
- SuperTensor-lean — https://github.com/lambdaclass/supertensor_lean
- Proof-guided synthesis (as cited by the search) — https://arxiv.org/pdf/2605.16142
- Counterexample-guided quantifier instantiation in SMT (cvc4) — https://cvc4.github.io/publications/2015/RDK+15.pdf
- Remy Wang, CEGIS — https://remy.wang/blog/cegis.html
- Nick Fitzgerald, synthesizing loop-free programs — https://fitzgen.com/2020/01/13/synthesizing-loop-free-programs.html
- James Bornholt, program synthesis explained — https://jamesbornholt.com
- Kroening et al., counterexample guided inductive synthesis modulo theories — https://www.kroening.com
- CEGIS in an off-the-shelf verifier loop — https://arxiv.org/abs/2205.06152
- marcelwa/CEGIS — https://github.com/marcelwa/CEGIS
- University of Wisconsin–Madison, CEGIS assignment — https://pages.cs.wisc.edu
- Berkeley, a theory of formal synthesis via inductive learning — https://people.eecs.berkeley.edu

## Addendum: Lean's own automation (about 22:57)

Louis noted that the lean-egg repository, from Rossel et al.'s POPL 2026 paper on pen-and-paper-style equational reasoning by equality saturation, now marks itself deprecated in favour of Lean's `grind` tactic (from Lean 4.22). The Lean reference describes `grind` as automation inspired by SMT solvers: congruence closure, constraint propagation, E-matching, guided case analysis, and satellite theory solvers (linear integer arithmetic, commutative rings, associativity and commutativity). It produces ordinary Lean proof terms for every fact it derives. It is not designed for combinatorially explosive goals, and it does not optimise or extract cheapest terms. For bit-level and Boolean goals the reference points instead to `bv_decide`, which calls an external SAT solver and returns a certificate that Lean checks.

That sharpens the architecture above into three tools with distinct jobs:

- **Search and extraction stay outside Lean.** Choosing the cheapest of many equivalent pipelines is optimisation, which `grind` does not do. The decoder algebra's e-graph (the `egg` crate) and the cost map keep that role.
- **`grind` certifies equational laws between pipelines.** Laws in the decoder algebra that are currently proved by hand (fusion, sharing, reordering, data refinement) are the kind of equational goal `grind` is built for, so new laws proposed by synthesis can be certified with far less manual proof work.
- **`bv_decide` certifies loop-free bit-level rewrites.** Souper-style rewrites of a hot loop body are bit-vector equivalences, exactly what `bv_decide` checks with a SAT certificate that Lean verifies. That makes the "verify" step of the synthesis loop Lean-certified for those fragments, without a hand proof, though the inner search should still use a fast SMT solver and leave `bv_decide` for the final certificate.

Sources: Lean reference, the `grind` tactic — https://lean-lang.org/doc/reference/latest/The--grind--tactic/ · Rossel et al., Towards Pen-and-Paper-Style Equational Reasoning in ITPs by Equality Saturation, POPL 2026 — https://dl.acm.org/doi/10.1145/3776667
