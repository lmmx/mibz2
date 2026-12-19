# Proofs and performance interfaces: a direction to return to

*19 December 2026. Two advisory responses, recorded verbatim for future reference. Context: while planning a blog post on Lean formalisation and on Anneal for unsafe Rust (see `docs/journal/2026-12-19-lean-formalisation-and-anneal.md`), Louis raised the question of what it would mean for a performance interface (in the CFAR sense used in the two recent posts, `docs/site/blog/2026-12-17-performance-described-by-a-program.md` and `docs/site/blog/2026-12-18-performance-interface-and-ideation.md`) to admit some kind of proof of performance. Specifically: if each version of a program that performs a non-trivial mathematical algorithm were formalised, and some readout in a performance interface compared across versions, one would expect a correspondence between proof and performance. Could that be formalised too? mibz2 has iterated explicitly on performance grounds, so the connection should show.*

*Owner direction recorded with it: the primary goal remains a proof of correctness and a single first proof (the Anneal trial). The combination with performance interfaces is to be kept in mind, not front of mind, and must not take over the post: it appears there only as a short closing thread. A retrospective exercise analysing multiple versions against performance interfaces would be instructive, but it is not where to start.*

## 1. What a proof of performance could mean

Here's the idea worked through, and where it sits in the post.

**What a proof of performance could mean**

It helps to split the performance interface into its two halves, because only one of them can be proved.

1. **The distillate can be proved; the machine can't.** A distillate is a program claiming "this is the sequence of memory accesses (or operations) the real code makes, as a function of its input." That's a precise mathematical statement about the program, so it can be proved, in the same framework as correctness. Today mibz2's recorded distillate is trusted because it matched the decoder byte for byte on 233 blocks. A proof would make it faithful on every input. The projectors, which turn an access sequence into cycles on a Skylake core, model hardware no one has formally specified. They stay empirical.
2. **There's a standard way to prove it.** You give the program a semantics that also emits a trace, or counts costs, and prove the implementation's trace equals what the distillate says. Formal methods has a lineage here:
   - cost semantics and cost monads;
   - automatic resource analysis, such as RAML;
   - "time credits" proofs of algorithmic complexity, such as Charguéraud and Pottier's verified union-find;
   - CerCo, a research compiler that carries cost annotations from source to assembly.
   None of these have been applied to anything like a performance interface as far as I know.

**The correspondence you're pointing at**

mibz2's history is a sequence of versions changed on performance grounds, each meant to compute the same output. In proof terms that's a chain: each version is proved equivalent to the spec, or to its predecessor, and each step carries a proved cost difference in an abstract cost model. For example, "version B makes one fewer dependent load per retained row than version A." The performance interface then measures whether that difference shows up on hardware.

The interesting part is where the two disagree. The proof says what *should* change; the interface says what *did*. A mismatch localises the effect to something below the abstract model. This week gave a live example: cutting the elimination loop's instructions by a third was an improvement on paper and changed nothing in time, because the loop was limited by its dependency chain. A proved cost delta that fails to appear in measurement is a precise, machine-checked way of saying "the cost is in the microarchitecture, not the algorithm."

**The honest limit.** Proofs about Rust source can't see what the compiler does. The spills and the store-forwarding stall that V6 fixed exist only in the compiled loop. Connecting proofs to those would need cost-preserving compilation, as CerCo attempted, which is research-grade and far from practical for Rust and LLVM. So the realistic form is source-level abstract cost proved, machine cost measured, and the gap between them read as the signal.

**Where it goes in the post**

As you say, as a coda, not a theme. The arc stays as it was, with a short closing section added:

8. **An open thread: proofs and performance interfaces.** Two paragraphs at most. The distillate in our performance interface is itself a statement that could be proved, and then the interface would be faithful by proof rather than by testing. Going further, a history of speedups could become a chain of equivalence proofs annotated with proved cost changes, with the performance interface measuring which ones survive contact with the hardware. Name it, show the one example (the elimination loop's instruction cut that didn't move time), say it's unexplored, and stop.

That keeps the post's primary goal intact: correctness, and one first proof via the Anneal trial. The performance idea is planted for a future post.

## 2. A retrospective exercise: versions against performance interfaces

I think it's a good idea, and the right call not to start there. Here's why it would be instructive, what it would look like, and when to do it.

**Why it's instructive**

mibz2's history is an unusually good natural experiment. Most projects change performance incidentally; mibz2 changed it deliberately, version after version, and recorded why. For each change there is a stated intention in a PR or journal entry, frozen i9 evidence, and exact-output checks. That gives three things to compare for every step:

- **the claimed change:** what the author expected, for example "one fewer dependent load per row";
- **the interface's change:** what the distillate, core projector and compute projector say changed;
- **the measured change:** what the i9 recorded at the time.

Lining these up across many versions would show which layer actually predicts performance, and where. Some steps will be "claimed and realised". Some will be "claimed but absorbed", like the elimination loop's instruction cut that changed nothing in time. Some will have unclaimed side effects, such as a regression in another stage. That taxonomy is a map of where mibz2's performance lives, built from its own history rather than from argument.

It is also a backtest of the screening tools. If the performance interface had existed at 0.5.0, would it have predicted the wins that came after, and warned against the ideas that failed? The release model and the distillate's step 5 (0.5.1 and 0.5.10) already did small versions of this. A systematic backtest would say how far to trust the tools for future screening.

Finally, it tells a future proof effort *which* abstract cost is worth proving. If memory accesses per row track measured time across the history, that's the cost model to formalise. If they don't, and dependent-chain length does, the proof target is different. Doing the retrospective first avoids formalising a cost model that turns out not to matter.

**What it would look like, in stages**

1. **Pick lineages, not the whole history.** Choose sequences where one kernel changed on performance grounds: the Open walk's evolution from 0.5.0 to 0.5.33, say, or the construction steps. The elimination loop is already a three-point lineage: the verbatim copy (A), the unchecked copy (B) and V6.
2. **Record each version through the interface.** Distillate (memory), core projector (the compiled loop) and compute projector (instruction counts), on the same pinned Wikidata blocks. For old versions, use whole-kernel traces through Valgrind's Lackey rather than hand-transcribed copies. Step 5 of the distillate work showed a trace driver can run unchanged across v0.5.0, v0.5.1, v0.5.9 and v0.5.10 with the same `decode_block` API, and that avoids rewriting a recorder for every version.
3. **Write down each step's claimed change** in an abstract cost model, from its PR and journal record, before looking at the interface or the measurements.
4. **Compare claimed, interfaced and measured changes** and classify each step.
5. **Only then, formalise the smallest lineage.** The elimination loop (A, B, V6) is the ideal pilot: three versions, an exact copied-kernel harness on 233 blocks, and a known mismatch between abstract cost and time. The exercise there is to prove the three versions equivalent, state their abstract cost differences as theorems, and set those beside the interface and the i9 numbers. That is the smallest complete instance of "proof meets performance interface".

**Risks and costs**

- **Old versions may not build** with the current toolchain. Pin each version's toolchain, and expect some versions to be unrecoverable.
- **Old i9 evidence isn't uniform.** It was gathered under different settings, settle times and branch-alignment conditions. Where the comparison matters, re-measure a lineage in one i9 batch with the kernel bench rather than mixing evidence across months.
- **Hand-transcribed distillates are laborious.** Keep them to the pilot lineage and use whole-kernel traces elsewhere.
- **It can sprawl.** Bound it to two or three lineages, with a frozen question for each.

**When to do it**

After the first proof, not before. The order I'd suggest:

1. **The Anneal trial on V6.** One first proof, which shows whether the tooling is practical.
2. **A small correctness core** (the BWT, the LF mapping and bzip2's two run-length encodings), if that trial goes well.
3. **The retrospective,** as its own bounded research claim: the elimination lineage as the pilot, then one or two longer lineages through the interface only.
4. **The proof-meets-performance pilot** on the elimination lineage, once the retrospective has shown which abstract cost is worth proving.

It would also make a good post in its own right later: backtesting a performance interface against a project's own history, and what that says about where the time went.
