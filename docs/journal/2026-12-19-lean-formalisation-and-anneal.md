# Lean formalisation, proof compression, and Anneal for unsafe Rust

*19 December 2026. Two advisory responses, recorded verbatim, prompted by Sebastian Pokutta's "(C)lean up your past" (formalising his Frank–Wolfe papers in Lean and publishing them in the Lemmata Repository) and the question of whether mibz2 should use LLM-driven Lean formalisation, which model to use, and how to keep proofs compressed.*

## 1. Formalising with LLMs: what Pokutta did, which model, and avoiding bloat

Short version: Pokutta's real lesson isn't about the model. Compression comes from structuring the work before any proving starts. And for mibz2 specifically, there's a sharper reason to try Lean than following the trend.

**What Pokutta actually did**

His method was to build a shared library first and then apply it. He first factored the common Frank–Wolfe machinery (the step, the gap, smoothness bounds, the recursions) into a single core entry, generalised to normed spaces, and later entries import it, so the papers became applications of a small library. That is where the compression comes from. His first formalisation, of the NeurIPS paper, ran to about 17,000 lines and was correct but poor, and needed cleanup. Most entries were written with Claude Code under his direction and review, with some using OpenAI Codex.

**Which model**

There's no clean answer, and the agent setup matters more than the model. A mid-2026 comparison found Gemini 3.1 Pro and Claude Opus 4.7 the best of those it tested for Lean 4 proofs. That's two generations old, and the newer models weren't in it. The setup in practice now is an agent with Lean tooling in the loop. In one expert-reviewed formalisation, Claude Code did the formalising, Claude and Codex ran the review iterations, and Aristotle handled bounded lemmas. For you, Claude Code with a Lean LSP connection (lean-lsp-mcp), and Neon as an independent reviewer, would be a sound default.

**Avoiding bloated proofs**

The best source on this is that expert review. Its findings map directly onto your worry:

- **The bloat is mostly in definitions and API, not proofs.** Of 62 definitions the agent wrote, reviewers rated only one as well done. Others duplicated existing Mathlib definitions or hid simple things behind new names, and intermediate results weren't general enough to reuse.
- **What works:**
  - Give agents narrow refactor tasks with explicit completion criteria; open-ended tasks like "build a usable API" went much worse.
  - Cap `maxHeartbeats` at 200,000 and split expensive proofs into named sublemmas instead.
  - Forbid the agent from declaring a task "blocked" as an escape hatch.
  - Don't treat line counts or "it compiles" as measures of library quality.
- **Make conciseness an explicit pass.** ProofRank found that every proof-quality metric, conciseness included, can be steered by explicit instruction, sometimes at a cost in accuracy. So prove first, then run a separate "compress this" pass that must stay green. ProofJudge gives you a ready-made rubric, scoring Lean proofs on library leverage, automation fit, structural clarity, statement quality and Mathlib conventions.
- **Review the statements, not the proofs.** The kernel checks proofs for free. What it can't check is whether the theorem says what you meant. As one essay puts it, writing the proof is the tractable end, and writing the statement is the bottleneck. Your review time belongs on definitions and theorem statements.

**Why it's interesting for mibz2 specifically**

You don't have papers to clean up, but you do have an algorithm with subtle invariants. There are two routes:

1. **Verify the algorithm.** Prove in Lean that the interval-induction and tour inversion really inverts the BWT, including bzip2's run-length encoding, wrap-around and block seams. Those are exactly the edge cases the backward-search prototype kept tripping on. This is like Pokutta's work: a spec-level theorem with a small shared core (BWT, LF mapping, the run encodings).
2. **Verify the Rust itself.** Aeneas translates Rust into Lean so that functional correctness can be proved beyond what Rust's type system guarantees. Microsoft is using it to ship verified SHA-3 and ML-KEM in SymCrypt. The catch is that Aeneas lowers *safe* Rust into pure functional Lean, and mibz2's hot paths are SIMD and unsafe. So it would cover a safe reference decoder, not the fast one.

There's a further payoff that connects to this week's work. The fast kernels are full of index arithmetic, and B5 reviews exist because unsafe indexing is hard to trust. A Lean proof that an index is always in bounds is precisely the justification an unchecked access needs. Removing bounds checks didn't speed up the elimination loop, but that loop is latency-bound. In throughput-bound loops it might, and proved bounds would make those changes safe rather than merely reviewed.

**Threads to pull**

1. **What's the smallest useful core?** Probably the BWT, the LF mapping and bzip2's two run-length encodings. That's enough to state "decode inverts encode", with every kernel as an application.
2. **Algorithm proof or Rust proof first?** The first is cheaper and teaches you the workflow. The second, via Aeneas on a safe reference decoder, is closer to the production code.
3. **Could proved invariants replace the B5 review burden** for specific unsafe accesses? That would be a genuinely new use, beyond following the trend.
4. **Would you formalise your own past work?** Your Rust tooling and earlier projects might have the same "small slips in half the papers" pattern Pokutta found.

I can write a Claude Code prompt for thread 1, in research/ and scoped like his core-first approach.

## 2. Anneal: Lean 4 verification for unsafe Rust

Yes. Anneal, from Google's zerocopy team, is built for exactly the gap I described, and it fits mibz2 much better than Aeneas.

**What it is.** Anneal is a formal verifier for Rust, built to extend "if it compiles, it works" beyond safe Rust to unsafe Rust, and beyond memory safety to other correctness properties. It captures the compiler's MIR for a Rust function, checks a Lean 4 proof against it, and writes a receipt stating exactly what was proved and under which assumptions. What gets proved is that the function body has no undefined behaviour and no panic, and satisfies a specification you write in Lean 4.

How it works:
- Developers write Lean specifications directly in Rust doc comments: spec blocks for safe code, `unsafe(axiom)` blocks giving pre- and postconditions for opaque unsafe operations, and type invariants for struct safety properties.
- It's designed for AI agents, and Antigravity has demonstrated authoring unsafe Rust and proving its soundness with it. That suits your setup, given Neon's spare quota.

**Caveats**
- **It's alpha.** The tested release is 0.2.0-alpha.16, and its own README says proceed with cautious excitement.
- **Coverage isn't complete.** Full automatic coverage is still in development, and complete formalisation of all unsafe constructs remains an open problem. SIMD intrinsics would most likely enter as `unsafe(axiom)` blocks: trusted contracts rather than proved behaviour.

**Why it matters for mibz2.** Your B5 reviews exist because unsafe indexing is checked by reading. Anneal would replace part of that reading with a machine-checked receipt. The ideal first target is already in flight: the V6 elimination port (#3724) has unchecked loop state and is waiting for a B5 safety review right now. Proving its unchecked accesses in bounds with Anneal, alongside that review, would show quickly whether the tool is practical. A good result would also make future speedups that remove bounds checks verifiable, not just reviewed.

**Suggested prompt for an Antigravity session.** Frame it as a research trial on mibz2 (github.com/lmmx/mibz2) asking whether Google's Anneal (github.com/google/anneal, Lean 4 verification of unsafe Rust) can machine-check the safety of mibz2's unsafe kernels, with no `src/` changes on master.

The session should first install `cargo-anneal` and its pinned toolchain, work through Anneal's README and examples, and record the version it used. Its target is the elimination-chain V6 port, PR #3724, whose unchecked accesses are awaiting a B5 safety review. On a research branch built from #3724, it should write Anneal specs in doc comments for that function: preconditions on the inputs (node arena and tape sizes, index ranges), proofs that every unchecked access is in bounds and that nothing panics, and a type invariant for any struct whose fields the loop relies on. It should use `unsafe(axiom)` only where Anneal genuinely cannot see inside an operation, and list each axiom with its justification.

The proof should stay compact: shared lemmas factored into one small core module, `maxHeartbeats` no higher than 200,000, expensive steps split into named sublemmas, and no wrapper definitions that restate Mathlib. The session then produces Anneal's receipt.

Its output is a journal entry, `docs/journal/2026-12-19-anneal-trial.md`, recording what was proved, what was axiomatised and why, the size of the specs and proofs, the time taken, what Anneal could not handle, and whether this could replace or reduce B5 review for kernels like this. It should push the branch, post a short comment on #3724 linking the receipt for the B5 reviewer, and commit the journal entry directly to master as Louis Maddox <louismmx@gmail.com>, author and committer, with no AI attribution, then stop.

If it works on V6, the natural next step is a standing practice: every new unsafe kernel ships with an Anneal receipt alongside its B5 note.

## Sources

- Sebastian Pokutta, "(C)lean up your past": https://www.pokutta.com/blog/clean-up-your-past
- Lemmata Repository: https://lemmata.iol.berlin
- Evaluation of LLMs for Mathematical Formalization in Lean (arXiv 2606.05632): https://arxiv.org/abs/2606.05632
- Sorries Are Not the Hard Part: An Expert-Review Case Study of a Semi-Autonomous Formalization (arXiv 2606.13925): https://arxiv.org/abs/2606.13925
- Not All Proofs Are Equal: Evaluating LLM Proof Quality Beyond Correctness (ProofRank, arXiv 2605.10379): https://arxiv.org/abs/2605.10379
- ProofJudge: Tool-Grounded LLM Evaluation of Formal Proof Quality in Mathlib (arXiv 2608.20432): https://arxiv.org/abs/2608.20432
- Brando Miranda, "Judge the Spec, Not the Proof": https://cs.stanford.edu/people/brando9/2026/06/18/judge-the-spec-not-the-proof.html
- Aeneas: https://lean-lang.org/use-cases/aeneas and https://github.com/AeneasVerif/aeneas
- Microsoft Research, "Verifying Rust cryptography in SymCrypt, from standards to code": https://www.microsoft.com/en-us/research/blog/verifying-rust-cryptography-in-symcrypt-from-standards-to-code/
- Anneal README: https://github.com/google/anneal
- Lean FRO presentation, 4 June 2026 (Anneal and literate verification): https://lean-lang.org/presentations/20260604_DFMD/
- "Google Anneal Tested: Verify Rust Code with Lean 4 on Linux": https://computingforgeeks.com/google-anneal-rust-formal-verification/
- lean-lsp-mcp: https://github.com/oOo0oOo/lean-lsp-mcp
