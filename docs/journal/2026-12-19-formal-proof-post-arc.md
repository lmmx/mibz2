# The formal-proof post: agreed arc

*19 December 2026. Owner direction, recorded as the agreed structure for a research-blog post on
formal proof for mibz2's unsafe kernels. The post is drafted now and published only once the
Anneal trial's results are in `docs/journal/2026-12-19-anneal-trial.md`. Sources:
`2026-12-19-lean-formalisation-and-anneal.md` (the case for Lean, proof compression, Aeneas
against Anneal, and the sources list); `2026-12-19-proofs-and-performance-interfaces.md` (the
performance thread, a short coda only); `2026-12-19-anneal-trial.md` once it exists, with PR #3724
and `2026-12-19-elimination-chain.md` for the V6 kernel; the two performance-interface posts,
`docs/site/blog/2026-12-17-performance-described-by-a-program.md` and
`docs/site/blog/2026-12-18-performance-interface-and-ideation.md`; and Sebastian Pokutta,
"(C)lean up your past", https://www.pokutta.com/blog/clean-up-your-past.*

## Thesis

For a performance-driven Rust library, the payoff of formal proof isn't only knowing the code is
correct. A machine-checked proof that an access is in bounds is what justifies an unchecked
access. Agents make formalisation cheap, but it stays small only if it is structured: a shared
core first, and review spent on statements rather than proofs.

## Arc

1. **Hook.** A mathematician formalised about forty of his papers in Lean in days with coding
   agents and found small slips in more than half. A bzip2 decoder has the same problem in
   another form: subtle invariants checked only by tests and reading.
2. **What changed, and the catch.** Cheap formalisation is bloated by default (redundant
   definitions, over-specific statements, a correct but sprawling first draft). The fix is
   structural: a small shared core, everything else an application of it, and human review on
   statements, since the kernel checks proofs for free.
3. **mibz2's version.** Its fastest code is unsafe Rust (SIMD, unchecked indexing), kept honest
   by exactness tests and B5 safety reviews. Tests cover the inputs you try; reviews are only as
   good as the reading. Ground this in the V6 kernel.
4. **Two routes.** Prove the algorithm (decoding inverts the BWT, including the run-length and
   block-seam edge cases), or prove the code. Aeneas covers safe Rust only. Anneal reaches
   unsafe Rust and issues a receipt stating what was proved and what was assumed.
5. **The turn: proof as a licence for speed.** A proved bound is what lets an unchecked access be
   trusted. Be honest that removing checks didn't speed up the latency-bound elimination loop:
   the payoff is safety for the speedups that do come, not speed for free.
6. **The trial.** Anneal on the V6 elimination port. What it proved, what it took as axioms and
   why, the size of specs and proofs, the time taken, what it couldn't handle, and whether it
   could stand in for part of a B5 review. Report what actually happened, including failure.
7. **Close.** The practice it suggests (every new unsafe kernel ships with a proof receipt
   alongside its B5 note, if the trial supports that), and the limits: an alpha tool, trusted
   axioms at the edges, and statements that still need a human to confirm they say what was
   meant.
8. **Coda, at most two paragraphs: "An open thread: proofs and performance interfaces."** The
   distillate in mibz2's performance interface is itself a statement that could be proved,
   making the interface faithful by proof rather than by testing. Further out, a history of
   speedups could become a chain of equivalence proofs annotated with proved cost changes, with
   the performance interface measuring which survive contact with the hardware; the elimination
   loop's instruction cut that didn't move time is the example. Say it's unexplored, link the
   journal entry, and stop.

## Editorial rules

- The primary goal is correctness and one first proof. The performance thread is the coda only
  and doesn't shape the earlier sections.
- Pokutta's work motivates sections 1 and 2 only: at most one quotation, under 15 words, with a
  link; the rest paraphrased.
- Mechanisms, not models: no model or product names for the agents ("agent sessions", "frontier
  models"). Tool names (Lean, Mathlib, Aeneas, Anneal, Valgrind, llvm-mca) are fine.
- Confident and exact, not hedged. Lean, Mathlib, MIR, B5 and "unsafe" are explained briefly at
  first use, for a reader who knows Rust but not formal methods.
- Written with the write-blog-post, register, link-and-gloss and publish-page skills.

## Facts checked while planning

- Pokutta's post (6 December 2026) reports 43 Lemmata entries, formalising about forty papers and
  a book; the Frank–Wolfe papers took about two days once their shared core existed, and 28
  entries went online in the last week of November. More than half of the papers had small
  correctness slips, none affecting a main theorem. His first full-paper formalisation, of a
  NeurIPS 2026 paper, ran to about 17,000 lines and was correct but, in his word, "terrible"; it
  was later streamlined. The post therefore says "in weeks, the bulk of it in days", not "in
  days" alone.
- Anneal's README (github.com/google/anneal, read 19 December 2026) differs from the advisory
  account in the Lean journal entry in four ways the post must follow. It states the guarantee as
  "Verified code is UB-free and obeys its stated specifications" and does not list panics. It
  says specifications currently live out of line in Lean modules (with an untrusted Rust-syntax
  lowering tool) and that inline Rust specification syntax is roadmap work; it does not describe
  doc-comment spec blocks or `unsafe(axiom)`. It does not name the zerocopy team. And its
  refinement proofs cover only a pointer-free scalar profile so far: borrowed slices, arrays and
  raw pointers are "not yet universally bridged", which bears directly on V6's raw-pointer arena.
  It confirms MIR capture, the receipt of what is proven, assumed and not correct, axiomatised
  code outside the Rust abstract machine, alpha status ("Proceed with cautious excitement") and
  the command `cargo anneal verify`.
- Aeneas's README: it "functionalizes a subset of safe Rust", reading Rust through Charon's LLBC
  into a pure lambda calculus with Lean as one backend; unsafe code is a stated limitation.
  Microsoft Research's SymCrypt post (13 July 2026) confirms complete proofs for its Rust ML-KEM
  and SHA-3 code via Aeneas.
- PR #3724 (the V6 production port) passed its independent B5 review on 19 December 2026
  (`frontier/deltas/2026-12-19-review-3724-elimination-chain-b5.md`, ACCEPT, no flag); its merge
  still waits on the frozen i9 confirmation.

## Status

Shipped on 19 December 2026 at owner direction ("ship the post, I will re-edit it after the
antigravity results land"), as `docs/site/blog/2026-12-19-proving-what-unsafe-rust-takes-on-trust.md`.
Sections 1–5, 7 and the coda are as agreed; section 6 describes the Anneal trial as under way and
names its first question (whether Anneal can reason about the step's raw pointers into borrowed
slices). The owner will re-edit section 6, the dek and section 7 once
`docs/journal/2026-12-19-anneal-trial.md` is on master.
