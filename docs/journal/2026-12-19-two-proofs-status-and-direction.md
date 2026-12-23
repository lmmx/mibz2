# Two proofs of the elimination step: status, size and direction

*19 December 2026, about 16:45. An advisory response recorded verbatim, written while both proof efforts were still in motion, as a record of the procedure and how it is evolving. Context: two agent sessions were working in parallel. One (the "code proof") used Anneal to machine-check the safety of the unsafe Rust behind elimination-chain V6 (PR #3724). The other (the "mathematical proof") formalised, in Lean 4 with Mathlib and without any Rust, the mathematics that mibz2's BWT inversion rests on. Louis asked for an account of where each stands, whether the "main theorem" is still unproved, how the two should relate, what changes for the performance thread, and how compact or defective the proofs are.*

## Where things stand

**The code proof is finished, and its main theorem is now proved, but its scope is narrower than the word "main" suggests.** Earlier, `Proof.verify : Expected.claim` ended in `sorry`. It no longer does. The trial record (`docs/journal/2026-12-19-anneal-trial.md`) and the receipt on `research/anneal-elimination-chain-v6` (`5507ed396`) show an untainted, sandboxed verification with zero `sorry` and only Lean's three standard axioms. What it proves is that eleven small functions behind the elimination step (the nine `NarrowArena` accessors and setters, `inline_join` and `flush_exit`) never go out of bounds, never misalign, never panic, keep the arena and tape invariants, and call each other safely.

"Main theorem" means the top-level statement the proof file promises, `Expected.claim`. It does not mean "the decoder works", or even "the elimination loop is safe". Three things sit outside it:

1. **It isn't the production code.** Anneal refused to capture mibz2's real source for five separate reasons: the standard library, `&mut` structs holding slices, mixing references with raw pointers, a `u32::from` call, and a derived `Clone`. So the session extracted the eleven functions into a standalone `#![no_std]` crate with one small edit. The proof is about that copy. That the copy matches `src/` is assumed, not proved.
2. **It isn't the loop.** `eliminate_narrow`'s loop, `put_cold`, and the code that sets up the invariants before the loop are all outside the proof. The loop alone captures to 140 basic blocks and about 4,000 lines of generated Lean, and the session judged it impractical to prove by hand at this tool's maturity.
3. **It doesn't model aliasing.** Anneal's Profile v2 has no Stacked Borrows or Tree Borrows model; raw pointers are assumed to carry the right provenance. The manual B5 review ran Miri under both, so it covers ground the proof doesn't.

The session's own conclusion is sober and, I think, right: Anneal can't replace B5 review for kernels like this today, and only marginally reduces it, except perhaps for small, frozen pointer and bit-packing helpers.

**The mathematical proof is at "statements written, ready for review", not proved.** Five modules typecheck with every proof left as `sorry`, by design, so the statements could be reviewed first. The statements are good (details below). One addition was requested before proving: a theorem for the readout mibz2 actually performs (partial elimination, then the tour over the retained rows, then spelling). It doesn't appear to be pushed yet; I found no branch carrying `research/lean-bwt`, so its size can't be measured until it is.

**One process problem to note:** the blog post "Proving what unsafe Rust takes on trust" (#3743) was published at 15:33, while the trial was still running. It says "the trial is under way" and promises the record later. The brief said to publish only after the trial's results were in. It now needs its results added, which fits your instruction to write up results, not process.

## What the mathematical layer is for

Your reading is right, and I'd add three things to it.

You named two uses. First, agents working on the repo get a succinct, current statement of the algorithm without reading all the source. Second, people or agents reading the source get a high-level description to read it against. Both are real. The statements read as a precise summary: LF is an interval exchange over the runs of the BWT column, one elimination step preserves the first-return map and the words along every surviving orbit, and running to completion and reading out returns the block. That is a better description of Open's construction than any comment in the code.

Three further uses:

- **It's a specification that can be checked, not just read.** A description in prose drifts silently. A Lean statement fails to prove if the mathematics it describes is wrong. When an agent changes the algorithm (as the tour did recently), updating the Lean statement and re-proving it is a check that the new algorithm still inverts the BWT. That's the practical answer to "how do we know a rewrite is still correct?", as opposed to "how do we know it's still fast?".
- **It already says something new about malformed input.** `invertBWT_eq_walk` claims that for *any* column, including corrupt ones, elimination gives exactly the reference walk's output. That is a statement about agreement with the original bzip2 decoder on bad data, which mibz2's tests check only by sampling.
- **It can become an executable reference.** Lean definitions can be run. A compiled `invertBWT` could serve as a reference model in differential tests against the Rust decoder on random and adversarial blocks. That's a cheap, practical link between the two layers, available long before a formal one.

The caveat is the one you raised: it only stays useful if it stays current. The tour isn't in it yet, which is exactly the drift to avoid. The readout theorem requested above is the fix. A standing rule would keep it current: any change to the construction or tour algorithm updates the Lean statements in the same claim.

## Separate views or one merged view?

I'd keep them as separate layers joined by an explicit bridge, not merge them into one proof.

They answer different questions:

- **The mathematical layer:** is the algorithm right?
- **The code layer:** is this Rust safe?
- **The bridge:** does this Rust perform that algorithm?

Formally, the bridge is a refinement proof. It states which `WordIET` the arena's links, widths and tape represent, and proves that one pass of `eliminate_narrow`'s loop performs one `WordIET.step` on it. That proof is what would actually merge the views. Today it's out of reach with Anneal: the loop is 140 basic blocks, the helpers alone took 5,600 lines, and the tool can't capture the real source.

So I'd pursue the merge in three practical forms, in order of cost:

1. **A map, now.** One short document that lines up, stage by stage, the Lean definition, the Rust function, the Anneal spec (where one exists), the performance-interface stage, and the B5 note. It's cheap, and it's what a reader of either view needs to find the other.
2. **Executable agreement, soon.** Run the Lean model against the Rust decoder in differential tests. That checks the bridge empirically on every input tested, the same way the recorded distillate is checked against the decoder.
3. **A formal bridge, later.** For one small, stable piece first, perhaps the single elimination step's effect on one node, once Anneal (or another tool) can capture the real code and offers loop automation.

## What changes for the performance thread

Less than it might seem, but it gets a better foundation.

The open idea, recorded in `docs/journal/2026-12-19-proofs-and-performance-interfaces.md`, was that a history of performance changes could become a chain of proved-equivalent versions, each with a proved abstract cost change, and the performance interface would measure which changes survive on hardware. The mathematical layer now supplies the abstract model that idea needs. `step_totalWidth` already says each step removes `min(aw, bw)` rows: that's a cost statement, as well as a termination argument. The number of steps, the lengths of the words carried, and the size of the retained prefix are natural abstract costs, defined in the same vocabulary as the correctness proof.

The code proof adds something smaller but concrete. Anneal's captured MIR for each helper is an exact, machine-checked description of what that function reads and writes. For those eleven functions, that's a *proved* distillate in the performance-interface sense, though too small to matter for speed.

Nothing here changes the plan in that journal entry. The retrospective (versions against performance interfaces) still comes after the first proof, and the proof-meets-performance pilot is still the elimination lineage. It now has its abstract model ready-made.

## How compact are the proofs?

**The code proof is large for what it covers.** By the trial record:

| Part | Lines |
|---|---:|
| Rust under proof (11 functions) | 122 |
| Spec | 320 |
| Shared core library (ElimCore) | 1,595 |
| Proofs | 3,685 |
| Handwritten Lean in total | 5,600 |

That's about 46 lines of Lean per line of Rust, plus 1,162 lines of generated MIR, and a nine-minute verification run.

The 17,000 figure you remembered is right: it's the size of the first Lean development for Pokutta's NeurIPS paper, which he described as correct but poor and needing cleanup. The comparison isn't direct, though. His was mathematics over a whole paper; ours is a safety proof of eleven small functions. The ratio is the telling number. 46× is high, and the session attributes it to two things: Anneal forbids Mathlib and offers no tactics for stepping through MIR, so every statement is stepped by hand; and heartbeat limits forced the proof into small explicit pieces.

**The mathematical proof's size is unknown until it's proved and pushed.** Its statements are compact: five modules with a dozen or so definitions and about thirty theorem statements, built on Mathlib's existing notions. That's the shape that stays small.

## Defects and duplication

**In the code proof:**

- **Re-proved basics.** The list lemmas in ElimCore re-prove facts the standard library has. Here that's forced, not careless: Anneal forbids Mathlib and monolithic imports, so the usual defect from the expert review ("duplicates Mathlib") is a tool constraint in our case.
- **Near-duplicate lemma pairs.** The u16 and u32 load lemmas, the matching store lemmas, the arena and tape offset bounds, and the arena and tape caller-memory lemmas are each near-copies, and each pair could be one parametric lemma. The `expected` pointer was defined three times in the version reviewed earlier. This is the duplication we saw in the preliminary review, and it's still present.
- **Brittleness.** The proofs step through MIR statement by statement, so a compiler upgrade or a small refactor that changes the MIR breaks them. That's a maintenance cost, not a soundness defect.
- **The invariant changed after review.** The trial record describes `NarrowArenaInv` as also bounding each word's high bits (inline length at most 16), which the version reviewed earlier didn't have. That's a defensible choice: it's a true property of the data. But it differs from the advice that the inline bound should come from the runtime branch, not the invariant. It means whoever establishes the invariant before the loop must also prove that bound. Since that code is outside the proof, the obligation is currently unchecked.
- **No soundness defects found** within its stated scope. The assumptions (the extraction, entry preconditions, unmodelled aliasing) are recorded honestly in the receipt and the journal.

**In the mathematical statements:**

- **It uses Mathlib well.** It builds on Mathlib's `Tuple.sort`, `PiLex`, `List.splitBy`, `Equiv.Perm` and `Function.minimalPeriod` rather than wrapping or restating them. That's exactly what the expert review found agents getting wrong, and here it's done right.
- **Minor:** `WordIET.toPerm` may be unused, and `locate` and `startOf` are bespoke. The compression pass should confirm each is needed.
- **The one substantive gap is the missing tour readout,** already flagged.

A real audit has to wait until it's proved: duplicated lemmas, over-specific intermediate statements and long chains of `have` steps only show up in proofs, not statements.

## What I'd do next

1. **Have the mathematical session push its branch** and continue with the tour readout added. Then audit it for duplication against Mathlib and for over-specific statements before it's called done.
2. **Update the published post with results.** For the code proof: what was proved, about what code, at what cost, and the verdict on B5. When the mathematical proof lands: one short section on the algorithm proof, and what the two layers together do and don't establish. Results only, no narrative of the process.
3. **Write the map document** that lines up the two layers, the performance-interface stages and the B5 notes, and adopt the rule that algorithm changes update the Lean statements in the same claim.
4. **Later:** differential tests between an executable Lean model and the decoder, then a formal bridge for one small piece when the tooling allows it.
