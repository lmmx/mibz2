# From instruction-level superoptimisation to bulk-operation synthesis

*20 December 2026, 23:10–23:43. A working conversation between Louis and an advisory session, recorded as close to verbatim as practical, with a review from a second session included. It follows [Counterexample-guided synthesis, superoptimisation and Lean cost proofs](2026-12-20-cegis-superoptimisation-and-lean-costs.md). The conversation starts from a proposed instruction-level pilot and ends with a plan to synthesise decoder stages from whole-array operations, anchored on Pass 1 → induction.*

## 1. Is there something to learn here?

**Louis:** well i mean im not an expert, and im willing to be guided here but i can see that there is something to be learnt here right…

**Response:** Yes, there is, and I'd put it like this.

**The lesson** is about where our method has a gap. Today we built two-thirds of a known, successful pattern without realising it:

- **The cost map** prices programs.
- **The decoder algebra** composes proven-equal programs and picks the cheapest.
- **What's missing is the part that *invents* new equal programs.** The algebra's own conclusion was that its law set was the bottleneck: it can only rearrange laws someone has already thought of.

Superoptimisers like Souper are exactly that missing part. They search mechanically for cheaper equivalents, verify them, and stop at the cheapest. And Lean now has the tools (`grind`, `bv_decide`) to certify what such a search finds without a human writing each proof.

**Honest expectations.** Souper-style search finds *local* wins: a few instructions shaved off a loop body, especially by exploiting facts the compiler doesn't know. On mibz2's hand-tuned AVX2 kernels those wins may be small, and today showed that instruction count isn't time on this machine. The bigger prize, the "drop a level" kind, would come from the same idea one level up: synthesising new *algorithm-level* laws on small blocks. That's the counterexample session, and it's riskier.

So I'd learn it cheaply before betting on it: one time-boxed pilot that runs the whole loop end to end on two hot loop bodies, measures what it finds, and tells us whether the approach earns more investment.

The first pilot prompt proposed:

> Owner direction: a time-boxed pilot of synthesis-driven optimisation, end to end, to learn whether it earns more investment. Read docs/journal/2026-12-20-cegis-superoptimisation-and-lean-costs.md first.
> 1. Pick two hot loop bodies from the current fastest path (for example one elimination step in src/open/endpoint/out_scratch_flat.rs and one MTF update), extract their LLVM IR from a rustc 1.99.1 release build, and list the facts Lean already proves about their inputs (research/lean-bwt: monotone buckets, elimination invariants, admission conditions, the Observability quotients). These are the path conditions.
> 2. Search for cheaper equivalents: run Souper on the IR if its LLVM version can be made compatible, otherwise a small counterexample-guided loop with an SMT solver over the loop body, with an outer loop over instruction budgets (Souper's iterative deepening) and the Lean-proved facts supplied as path conditions. Record what the compiler's own output already achieves.
> 3. Certify any candidate in Lean: bv_decide for bit-level equivalence of the loop body, grind for any equational step, with the path conditions as hypotheses.
> 4. Hand-apply the best candidate in Rust behind a feature, confirm machine-code parity between arms, verify exact output on 233/233 Open blocks, and measure it in a real-data kernel (default and jcc32), priced with plan.py against its actual parent.
> Report, whatever the outcome: what the search found, what the facts from Lean contributed beyond what the compiler knew, how long each step took, and whether the loop is worth running across all hot loops or lifting to algorithm-level laws. A clear "small wins only" is a useful answer. Time-box: one session.

The key line was "what the facts from Lean contributed beyond what the compiler knew". If the answer is "something", that is the distinctive advantage of this project's approach, and the reason to scale it up.

## 2. What exactly would each tool do?

**Louis:** I dont really see much inspiration from cegis or souper or grind or anything here … oh wait yeah there it is. ok so then we say use souper otherwise roll our own, ok fair enough, and then you say use bv_decide, but can we think first what exactly we are expecting it to do by this?

**Response:** Good instinct to stop here. Spelling out what each piece would actually do shows the pilot needs sharpening.

**What the search (Souper or our own) does.** It takes one loop body as a small function (say 20–40 instructions: a few loads, comparisons, selects, stores) and asks: *is there a shorter sequence that gives the same results for every input where the path conditions hold?* LLVM already optimises this code well, so the search only wins where it knows something LLVM doesn't. That is the whole bet: **the Lean facts.**

**Where that bet is weak.** Souper's path conditions are *local value facts*: "x is never zero", "a ≤ b", "w fits in 16 bits". Most of our Lean facts are *structural*: "the buckets are monotone", "this is a permutation", "the elimination invariant holds across iterations". They only help if they can be turned into a local fact at the exact point in the loop where code compares or masks something. Some will translate ("this width is ≥ 1", "this side is always the shorter one when that flag is set"); many won't. So the first real finding of the pilot is **how many of our proved facts can be expressed as local value facts at all.**

**Where the upside actually is.** Not instruction count, which today showed is a poor proxy for time on this machine. It's **branches.** Induction and wiring lose a large share of their time to bad speculation (about 28%). If a Lean fact proves a branch always goes one way, or makes a select safe to compute unconditionally, the search can remove a misprediction. That is worth far more than shaving two instructions.

**What `bv_decide` adds, honestly: not much in this pilot.** It doesn't find anything. It re-proves, inside Lean, that the rewritten loop body equals the original for all inputs satisfying the hypotheses. The SMT search already established that, and the 233/233 exactness check tests it on real data. The one thing it adds is a single trusted chain: Lean proves the fact holds at that point, and `bv_decide` proves the rewrite is correct given the fact. That is nice, but optional. Its value grows if this becomes routine; for a pilot it's a final checkbox.

**The prediction:** most likely, little to nothing on instruction count. The real question is whether any Lean fact removes a costly branch.

The second pilot prompt, rewritten around that prediction:

> Owner direction: a time-boxed pilot of synthesis-driven optimisation, to learn whether it earns more investment. Read docs/journal/2026-12-20-cegis-superoptimisation-and-lean-costs.md first.
> The bet is narrow: a superoptimiser beats the compiler only where it knows something the compiler does not, and here that means facts proved in research/lean-bwt. Expect little from instruction count alone; the likely upside is removing branch mispredictions (induction and wiring lose a large share of time to bad speculation). Register this prediction before starting, and record whether it held.
> 1. Choose two hot loop bodies on the current fastest path by measured bad speculation and cycles, not by guess (for example the elimination step in src/open/endpoint/out_scratch_flat.rs and one wiring or MTF step). For each branch, compare, select and mask in them, list which Lean-proved facts (monotone buckets, elimination invariants, admission conditions, the Observability quotients) can be stated as a local value fact at that exact point (non-zero, ordering, range, one branch always taken under a condition). Report how many facts translate and how many are structural only. This count is a finding in itself.
> 2. Search: extract the bodies' LLVM IR from a rustc 1.99.1 release build. Use Souper if its LLVM version can be made compatible; otherwise a small counterexample-guided loop with an SMT solver over the loop-free body, with an outer loop over instruction budgets (try k instructions, then k+1) and the translated facts as path conditions. Cost candidates by branches removed and by measured instruction prices, not instruction count alone.
> 3. Certify the winner in Lean with bv_decide under the facts as hypotheses, citing the Lean theorems that establish those facts at that point.
> 4. Hand-apply it in Rust behind a feature, confirm machine-code parity between arms, verify exact output on 233/233 Open blocks, and measure it in a real-data kernel with branch-miss counters (default and jcc32), priced with plan.py against its actual parent.
> Report: facts that translated versus not, what the search found and why, mispredictions removed, measured effect, how long each step took, and whether this is worth scaling (to all hot loops, or up to algorithm-level laws). "Lean facts rarely reach the instruction level" is a useful answer. Time-box: one session.

## 3. Not peepholes: the grain changes

**Louis:** Hmm I'm unsure whether to side with you here, I am not after "peephole optimisations" (small sliding windows") I want to ideally find more significant operations that can be rewritten not shave tiny little slivers of performance…

**Response:** That's right, and it means the pilot was aimed at the wrong grain. Souper is a peephole tool by nature: it only handles small, loop-free fragments, so even run perfectly it shaves slivers.

The idea behind Souper doesn't have to be used at the instruction level, though. Souper descends from **component-based synthesis**: you give the synthesiser a set of components and it searches for the cheapest wiring of them that meets the spec. Nothing says the components must be machine instructions. Make them **whole-array operations**: histogram, prefix sum, stable sort by key, scatter, gather, segmented scan, run-length encode, copy a phrase. Then a "program" is a stage written as a short straight-line sequence of bulk operations, the way an array language like APL or Futhark would write it.

That changes everything about the scale:

- **The rewrites are algorithmic.** For example, the classic inverse-BWT construction is already a bulk program (histogram → prefix sum → stable scatter). A synthesiser searching that space could find different constructions of the same table, or a pass that produces what two stages need at once.
- **The loop-free restriction disappears,** because each bulk operation hides its loop. The program is straight-line at the level that matters, so Souper's machinery applies directly: try programs of 1 operation, then 2, then 3; check candidates on small blocks; feed counterexamples back.
- **It matches today's laws.** Bulk operations are uniform and contiguous, which law 1 of the big-leaps session says wins, and they reduce instructions per symbol, which law 2 says is the only lever in issue-bound stages.
- **The cost map prices them properly.** Each bulk operation's price is measured once on the i9 and reused, which avoids today's 30–120% optimism about new operations.
- **Lean's role is the spec and the certificate.** The stage specifications from the decoder algebra define "correct", and `grind` certifies the equational steps of a winner.

The honest limit: the chase, following the permutation one dependent step at a time, is the part that doesn't express naturally as bulk operations. A synthesiser could still find a way to shrink it or replace it (pointer-jumping-style formulations exist, but cost more total work), and exploring that trade-off is exactly what the cost model is for.

The first bulk-operation prompt:

> Owner direction: synthesise decoder stages from whole-array operations. Read docs/journal/2026-12-20-cegis-superoptimisation-and-lean-costs.md first. Instruction-level superoptimisation is too small a grain for what we want; apply the same method (component-based, counterexample-guided synthesis with an outer loop over cost) at the grain of bulk operations.
> 1. Components: define a small language of whole-array operations with costs taken from research/cost-map (measure any missing one on the i9 in a small kernel first): histogram, exclusive prefix sum, stable sort or counting sort by key, scatter, gather, segmented scan, run-length encode and decode, copy a phrase, and the existing stage primitives as black boxes. A program is a straight-line sequence of these over a block's arrays.
> 2. Specifications: take each stage's and each adjacent pair of stages' input-output relation from the Lean specifications used by the decoder algebra (docs/journal/2026-12-20-decoder-algebra.md). Express today's implementation of each stage as a program in this language, with its cost, as the baseline.
> 3. Synthesis: for each target (single stages first, then adjacent pairs such as MTF with Pass 1, Pass 1 with induction, wiring with chase), search programs in increasing cost order: try the cheapest budget first and raise it until a program fits. Check candidates by counterexample-guided search over exhaustively enumerated small blocks (up to about 8 rows) plus sampled real Wikidata blocks, feeding every counterexample back. Record every program cheaper than today's, on which inputs it is correct, and what it deletes or fuses.
> 4. Promote only programs that are correct on all inputs: certify them in Lean (grind for the equational steps, with the stage specifications), count their work on the 233 Open Wikidata blocks, and price them with plan.py against the actual parent, overlap included. Build a real-data kernel only for one that clears 3% on paper.
> 5. Report what the search found, including where the chase resisted expression as bulk operations and what a bulk formulation of it would cost. Export every certified program as a law for the decoder algebra.
> Time-box: one session, then report.

## 4. The proofs were already at the algorithm level

**Louis:** yes this is true: and I would have thought that we would have already been imagining a routine at this level because our proof was the one written for the algorithm not the program… i can't really read your prompt like that can you state it hierarchically as nested bullet points with bolded key ideas so i can agree or disagree or nudge

**Response:** Yes, that's the right observation. The Lean work proves things about the **algorithm**: the permutation, the induction, the word structure. It says nothing about specific instructions. So the natural place to search is at that level too, with bulk operations, where the specs already exist. The instruction-level pilot was mismatched with what our proofs can actually say.

The plan as an outline:

- **Goal: find new ways to compute stages, not shave instructions**
  - Same method as Souper (component-based, counterexample-guided, cheapest first)
  - But the **components are whole-array operations**, not machine instructions
- **1. The building blocks**
  - A small language of **bulk operations**: histogram, prefix sum, stable/counting sort by key, scatter, gather, segmented scan, run-length encode/decode, copy a phrase
  - Existing stages usable as **black boxes**
  - Each operation priced from **the cost map**
    - any missing price **measured on the i9 first** (avoids today's forecast optimism)
  - A program = a **short straight-line sequence** of these over a block's arrays
- **2. What "correct" means**
  - Specs come from **the Lean stage specifications** (the decoder algebra's)
  - Targets: **single stages**, then **adjacent pairs** (MTF + Pass 1, Pass 1 + induction, wiring + chase)
  - Today's implementation written in the same language → **the baseline cost**
- **3. The search**
  - **Cheapest first**: try a budget, raise it only if nothing fits (Souper's outer loop)
  - Check candidates on **every small block** (up to ~8 rows) plus **sampled real Wikidata blocks**
  - **Counterexamples fed back** into the search
  - Record every **cheaper program**: where it's correct, what it **deletes or fuses**
- **4. Promotion**
  - Only programs **correct on all inputs**
  - **Certified in Lean** (`grind` for the equational steps)
  - **Counted on the 233 Open blocks**, priced with `plan.py` against the real parent
  - **Kernel only if it clears 3%** on paper
- **5. Report**
  - What it found, and **where the chase resisted** bulk form (and what a bulk version would cost)
  - Every certified program **exported as a law** to the decoder algebra
- **Limits**
  - **One session**, then report

## 5. Review from a second session

Louis passed the outline to a second session for review. Its feedback, verbatim:

> You're heading in the right direction on the big picture. Pivoting from LLVM instructions up to whole-array operations fixes the core mismatch: your Lean proofs are about algebraic and structural properties, so searching at the bulk-operation level is the only place those proofs actually have leverage. Pricing ops from your real i9 cost map and gating kernel work at 3% on paper are also smart guardrails.
>
> That said, if you hand this outline to an agent as-is, it is going to hit **four concrete friction points** that will either stall the session or produce a shallow result:
>
> **1. "CEGIS" is the wrong search mechanism for this DSL.**
> Souper uses an SMT solver to *synthesize* bit-level instructions from counterexamples. You cannot practically ask an SMT solver to synthesize a 4-step sequence of `stable_sort`, `segmented_scan`, and `scatter` from array examples. If you tell the agent to do CEGIS here, it will either waste half the session trying to encode sorting in Z3, or write a naive brute-force loop that blows up at length 3.
>
> * **The fix:** Tell it to use **bottom-up enumerative search with observational equivalence** (generate programs in increasing cost order, execute them on a fixed suite of ~20–50 small blocks up to 8 rows, and deduplicate any two sub-programs that produce the exact same output arrays on those test blocks). Only run the exhaustive 8-row + Wikidata check on candidates that match the target output. That is vastly faster and naturally fits a bulk-array DSL.
>
> **2. A straight-line bulk DSL can find *deletions*, not *fusions*.**
> The outline hopes to find "what it deletes or fuses" (e.g., a pass that produces what two stages need at once). But if every primitive in your language (`histogram`, `prefix_sum`, `scatter`) is an isolated whole-array pass priced from a microbenchmark, a straight-line sequence of them *cannot express loop fusion*—it will always pay the full memory-pass cost of each op separately.
>
> * **The fix:** Either accept that this pilot is strictly looking for **fewer/cheaper bulk ops** (algebraic simplification, not fusion), or explicitly include a couple of multi-output / fused primitives (or a cost-model discount when two consecutive ops stream the same array).
>
> **3. The scope is too wide for a one-session time-box.**
> Right now, one session is expected to: design the DSL, benchmark missing ops on the i9, encode all stages and adjacent pairs, build the synthesizer, run the search, certify winners in Lean with `grind`, run `plan.py` on 233 blocks, and export laws. Under a one-session cap, an agent will rush the DSL and search just to check all the boxes.
>
> * **The fix:** Narrow the pilot to **one adjacent pair** (whichever pair you suspect has the most redundant work—likely `MTF + Pass 1` or `Pass 1 + induction`), and **defer Lean certification** until *after* a candidate beats the baseline on paper by >3%. Checking correctness on exhaustive small blocks + 233 real Wikidata blocks is more than enough to filter out false positives during discovery.
>
> **4. Watch out for "existing stages as black boxes."**
> Including existing stages as black boxes is fine if you're trying to synthesize *around* an unbreakable stage (like the chase), but if you include them when trying to optimize `Stage A + Stage B`, the synthesizer can't look inside them to cancel redundant work. Only expose a stage as a black box when it isn't the thing you're trying to crack open.
>
> If you tighten those four points—bottom-up observational equivalence instead of SMT-CEGIS, clear expectations on fusion, and a single target pair for session one—the pilot becomes genuinely sharp and achievable in one run.
>
> Which adjacent stage pair do you think has the most redundant work right now (`MTF + Pass 1`, `Pass 1 + induction`, or `wiring + chase`), so you can anchor the first session on it?

## 6. Response to the review, and the target pair

**Response:** All four points are right, and the second matters most. Every win this week (`par_fused`, SplitMTF, retained ranks) was a fusion, and a language of separate whole-array passes literally cannot express fusion. Without fused primitives, the search would be structurally blind to the one kind of rewrite we know works. Point 1 is right too: an SMT solver cannot sensibly synthesise sequences of sorts and scans. Bottom-up enumeration, de-duplicating programs that give identical outputs on a fixed test suite, is the standard technique for exactly this kind of language.

**Which pair:** Pass 1 → induction, with wiring's needs as part of the target. The evidence points there from three directions:

- **It's the biggest cluster.** The big-leaps session's backward budget put the constructor at 359 ms of CPU ×4, the largest share.
- **Two sessions independently hit the same wall there.** The decoder algebra named the missing law: one pass that feeds induction *and* supplies the thin-run order wiring needs. The backward-observability work found that induction alone could forget the thin-run bytes, but wiring needs them back.
- **The alternatives are weaker.** MTF + Pass 1 was already tried twice (SplitMTF, then B3-fuse, which lost on the queue scatter cost). Wiring + chase is where the ordered lane fusion lost, and the chase resists bulk form anyway.

The revised outline:

- **Goal: find a cheaper way to build what induction and wiring need**
  - **One target: Pass 1 → induction**, with **wiring's needs in the output spec** (the thin-run order must survive)
  - Whole-array operations, **not instructions**
- **1. Building blocks**
  - Bulk operations: histogram, prefix sum, stable/counting sort by key, scatter, gather, segmented scan, run-length encode/decode
  - **Fused primitives included** (e.g. histogram+prefix sum, scan+scatter), or a **cost discount when consecutive operations stream the same array**, so fusion is visible
  - Prices **from the cost map**, any missing one **measured on the i9 first**
  - **Black boxes only outside the target** (MTF before, chase after). Pass 1 and induction are fully open.
- **2. Correctness**
  - **Today's Pass 1 + induction (+ wiring inputs) as the reference** implementation and baseline cost
  - Spec from the **Lean stage definitions**
- **3. Search**
  - **Bottom-up enumeration, cheapest first**
  - **De-duplicate programs with identical outputs** on a fixed suite of ~20–50 small blocks
  - Only candidates matching the target go on to the **full check: every block up to 8 rows plus real Wikidata blocks**
  - Record every **cheaper program**, what it **deletes or fuses**
- **4. Promotion**
  - Count work on the **233 Open blocks**, price with `plan.py` against the real parent
  - **Lean certification only after** a candidate clears **3% on paper**
  - **Kernel only then**
- **5. Report**
  - What it found, what the language **could not express**
  - Certified programs **exported as laws** to the decoder algebra
- **Limits**
  - **One session**
