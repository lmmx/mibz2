# Runtime reflection, migration and towers of implementations

*21 December 2026, about 11:06–11:24. Louis shared a post about François-René Rideau's paper "Creators, Turtles and Puppeteers: Three Axes of Runtime Reflection for Simpler, Safer Computing" ([arXiv:2612.24412](https://arxiv.org/abs/2612.24412), v2, 16 December 2026, submitted to Substrates 2027, CC BY-SA 4.0). The post's pitch was that univalence makes equivalence proofs practical: no longer certificates to hang on a wall, but tools that transform whole programs, data structures and the proofs of their properties. Louis asked for the paper to be read and its applications to mibz2 discussed, because it resembles what the cost model, the Lean laws and the constructor certificates have been trying to do. The first pass read only the abstract and the author's 2018 companion note ([Climbing Up the Semantic Tower — at Runtime](https://arxiv.org/pdf/2606.04034)) because the full text would not load, and wrongly said the paper was not about univalence. Louis supplied the PDF; the second pass below corrects that. Sections 1 and 2 are the advisory responses recorded verbatim, lightly edited for links. Section 3 is new and works the mapping onto mibz2 in more detail. Section 4 lists the threads proposed for follow-up.*

## 1. What the paper says (response, verbatim)

**Three kinds of "meta"**, which are usually blurred together:

- **Ante/post, evaluation stages:** what *prepares* a computation, such as a compiler, a macro, or code that builds a state to resume from.
- **Hypo/hyper, implementation layers:** what *implements* a computation. The concrete layer sits below the abstract one, and every hypo-layer is itself the hyper-layer of something further down.
- **Back/front, control planes:** what *controls* a computation, like an effect handler but with its own state, storage and authority.

**Migration** is the central idea: a back-computation swaps the implementation underneath a running computation while keeping its abstract behaviour. He argues that persistence, moving between machines, moving garbage collection, JIT recompilation and instrumentation are all special cases of this one operation. Doing it takes all three axes. *Observability* lets you pause the concrete computation at a point where an abstract state can be read off. An *ante-computation* builds the destination state. A *back-computation* decides when to move.

**Faithfulness** is the correctness condition. It has two halves:

- *full abstraction:* a distinction hidden at the abstract level stays hidden at every level below;
- *robust trace preservation:* every externally visible trace of the concrete computation corresponds to a legitimate abstract trace.

Both hold only over *admissible* contexts, so the system controls what inputs and programs are allowed in.

**The formal core (section 7):**

- **Choosing what counts as an observation is the key design decision.** Make it too coarse and the system can optimise away what you care about. Make it too fine and nothing can adapt or be optimised.
- **Where univalence fits.** In HoTT, any equivalence between types gives a path along which you can transport computations, states, properties and the proofs of those properties. But he immediately adds the caveat that matters: *two implementations of the same computation need not have equivalent state spaces*. That's why he needs a more general theory of implementations: spans of categories, with concrete paths between observable states read as abstract paths.
- **His theorem, mechanised in a Cubical Agda library ([fare/towers](https://github.com/fare/towers)):** observability alone does **not** compose. A state that's a safe point for the lower layer can be mid-step for the layer above. It composes only when paired with *completeness*, meaning the lower layer can carry out any abstract recovery step from its current safe state.
- **Proof assistants.** Lean's proof irrelevance rules out univalence entirely, so you're left managing equivalences by hand ("setoid hell"). Rocq tolerates univalence as an axiom, but transport along it doesn't compute. Hence Cubical Agda.

**Also relevant to us:**

- He cites deoptimisation (Self, and verified JITs in Coq) and on-stack replacement as existing special cases of migration.
- He has an example where a controller stops decoding video frames while nobody is watching the screen, then migrates back to the full decoder when the picture is wanted again.
- **Bagatelle** is the prototype: pause a λ-calculus interpreter partway through a function application and resume it under a different implementation, ideally with the migration procedure *derived* from the two implementations and their correctness proofs.

Further points from the paper, paraphrased:

- **Economics.** He argues that the obstacle in the 1990s was the tight coupling between each optimisation, the machinery for observing the computation, and the proofs that both stay correct. Keeping all three in step by hand was unaffordable. Cheap generated code checked by formal methods changes that.
- **Abstract interpretation as a hyper-computation** (his footnote 4). Analysing all executions of a program yields an abstraction common to them, which can then be implemented with optimisations specific to it. Conversely, the fastest way to compute a higher-level abstraction is sometimes to run a lower-level implementation, as in normalisation by evaluation.
- **Admissibility is enforced at the next layer down**, where the same obligations recur.
- **Composition of front and back.** A back-back-computation can compile a front-program together with its back-program, inline the handlers and remove the boundary crossing, while keeping their authorities separate. That is how he claims reflection beats service architectures on their own terms.

## 2. Applications to mibz2 (response, verbatim)

**1. My earlier framing was wrong, and his caveat explains why.** I said each representation is equivalent to the abstract LF map. Most of ours aren't: retained ranks deliberately throw away rows, so the state spaces differ. That makes it an *implementation* in his sense (a partial map from concrete to abstract), not an equivalence, and univalent transport doesn't apply. Transport does apply where the state spaces really are equivalent: **layout changes**, such as array-of-structs vs struct-of-arrays, packed vs unpacked records, lane interleavings, and Q vs A (the same directory oriented the other way). A large share of our micro-variants are exactly that. If layouts were stated as equivalences, a layout variant would inherit correctness and need only a price. In Lean that's explicit `Equiv` plumbing; that's manageable for one hop, and only gets painful down a deep tower.

**2. His non-composition result is the formal version of a risk we carry today.** R+B+S+M were each reviewed separately, and the release session had to check by hand that "R builds the arena B's unsafe code depends on". That's a cross-layer completeness obligation: B's safety depends on R establishing an invariant at a safe point. His theorem says the per-piece checks don't add up unless that pairing condition is stated and met. In practice that means writing each piece's contract as a precondition and postcondition on the state at the stage boundary (for the arena: bounds and fill invariants). Composing pieces then becomes checking that interfaces match, instead of reviewing the whole stack again. That would make future releases noticeably cheaper.

**3. Speculation with deoptimisation is the speed lever.** We already run a crude version: Open with a fallback. Generalised, it's **per-block migration**: at a safe point, choose the representation from statistics already computed online, and if a speculative assumption fails, fall back at the next safe point. The safe points come for free. After MTF/RLE2 we know the run count r and the alphabet before induction starts, and that's exactly what separates blocks where S\* wins from blocks where it loses, the `runs`/`pattern` HOLD. The video example is our "delete work, don't move it" law: don't compute what no one observes.

**4. "Choosing the observation" explains this morning's frustration.** The heavy process was largely a case of observing too finely, at the wrong layer:

- full validation of 35 recipes for research runs that touch no decoder code;
- the first version of the #3820 machine-code parity rule, which observed the assembly of release builds.

His framing gives a principled test: choose the observation for each lane. Exploratory lane: output digest plus the recipe's own validator. Production: the full gate. The exploratory lane you signed off today is that choice made explicit.

From the first pass (written before the full text was available, retained because it still holds):

> **Why it maps onto mibz2 so well.** The partial functor is exactly the gap you noticed yesterday, when you said our proof was written for the algorithm, not the program:
>
> - **A** is the Lean model: BWT inversion as mathematics.
> - **C** is the Rust pipeline, with its in-flight states (half-filled arenas, lanes partway through a scatter).
> - **O**, the safe points, would be the stage boundaries: after Huffman, after MTF/RLE2, after ranks, after retained contraction, after settle. At each of those, the Rust state should *mean* a definite Lean state.
>
> At the moment nothing connects C to A. #3853 says so outright: its Lean file is "a pointwise constructor certificate, without an executable refinement". Rideau's framing tells you what's missing: an interpretation map at named safe points, and a proof (or a check) that the diagram commutes.

> **The deep wrinkle: cost is precisely what equivalence forgets.** Univalence says equivalent things are indistinguishable, but we pick between equivalent representations *because* they differ in cost. The calf-style cost framework our Lean already borrows deals with exactly this. calf has an "extensional phase" in which cost is erased, so programs are equal there, and outside it the costs differ. The useful object is therefore a cost-graded equivalence: same meaning, plus a stated cost relation. Transported correctness comes free; cost has to be priced per representation, which is what the cost map does numerically. Formalising that split would make plan.py's composition rules into theorems rather than conventions.

> **Stage-boundary interpretation checks: cheap, and useful straight away.** Before any proof, make the functor *executable*. At each safe point in O, a debug build maps the Rust state to the Lean model's state and checks that they agree. That's property testing of the commuting square. It would catch representation bugs at the stage where they happen, rather than only at the final CRC.

## 3. The mapping in more detail

### 3.1 The three axes in mibz2

| Axis | In the paper | In mibz2 |
|---|---|---|
| Ante/post (stages) | Compilers, macros, code that builds a resume state | Cargo features and `cfg` selection; `Kernels::detect()` choosing SIMD kernels at start-up; the factorial's `child.sh` building 32 arms; Huffman table construction (an ante-computation for the symbol decoder); the induction arena, which is built so that the chase can run |
| Hypo/hyper (layers) | Concrete computation implementing an abstract one, a tower down to hardware | Lean model (BWT inversion as a permutation) → algorithm (Open: Pass 1, induction, wiring, chase, spelling, settle) → Rust kernels (scalar, SSE2, AVX2, jcc32 alignment variants) → machine code on the i9 |
| Back/front (planes) | Controllers that intercept effects and may swap the implementation | The block dispatcher (Open vs non-Open), the fallback path, the parallel scheduler and its worker pool, CRC checking; one level further back, the workstation queue, CI and the review gates, which control what implementations are admissible at all |

Two things stand out. First, mibz2 already has every axis, but only the middle one is formalised, and only at the top (Lean ↔ algorithm). Second, the back plane is where several of this month's problems sat: the bm8 kernel choice and the gate costs.

### 3.2 A faithfulness failure in this morning's review

B5 note N1 on the 0.5.35 release found that bm8 (atlas-elim-bm8) decides its kernel from `Kernels::detect()` rather than from the `Kernels` the caller passed, so a caller asking for `Kernels::scalar()` still gets the AVX2 elimination. In the paper's terms this is a back-computation (kernel selection) overriding the implementation its front-computation declared. Outputs stay correct, so robust trace preservation holds for bytes. What fails is the observation the API promises at its own layer: "this decode runs scalar". It also hides the scalar path from testing on AVX2 CI, which is exactly the "admissible context" problem: the context the test believes it supplies is not the one the implementation receives. Treating the kernel set as part of the observable contract at the API layer would have flagged it mechanically.

### 3.3 Safe points we already have

Observability needs states at which an abstract state can be read off at bounded cost. The decoder already has natural ones, each with a definite meaning in the Lean model:

| Safe point | Concrete state | Abstract meaning |
|---|---|---|
| After Huffman | Compact symbol stream incl. EOB and wide symbols | The MTF/RLE2 symbol sequence of the block |
| After MTF/RLE2 | L column as capped run records, byte histogram | The BWT last column L and its counts |
| After Pass 1 / ranks | Retained ranks for thin runs | Partial LF information for retained rows |
| After induction and seal | Arena of words, references, retained count | A contraction of the LF cycle to retained rows |
| After wiring and chase | Ordered word references | The cycle order (B3b's thin-run order) |
| After spelling and settle | Output bytes before RLE1 | The inverse BWT text |
| After RLE1 and CRC | Decoded block, verified | The block's plaintext |

The non-composition theorem matters at the middle rows. A state that is safe for one piece is not necessarily safe for the next: the arena after R's construction is safe for R (every bound asserted) but is only safe for B's unsafe elimination if R's invariants are the ones B assumes. Today that link is checked by a reviewer reading both. Stating each row's invariant once, as a Lean proposition plus a debug assertion in Rust, turns it into an interface.

### 3.4 Implementations versus equivalences, sorted

Applying the paper's caveat to the representations explored this month:

| Change | State spaces equivalent? | What it needs |
|---|---|---|
| Struct layout changes (AoS6fp, SoA, packing, lane interleaving) | Yes | An `Equiv` and a price; correctness transports |
| A vs Q directory (affine map in either orientation) | Yes (inverse maps over the same records) | As above |
| Full ranks → retained ranks (R) | No: rows are forgotten | An implementation with observability at the seal boundary |
| Open's word contraction vs a per-row walk | No | An implementation; the cycle is recovered only at chase |
| M, W, D constructors (#3853) | No: they add information (hints, levels, dense Ψ) | An implementation plus a constructor cost |
| Kernel variants (scalar/SSE2/AVX2, jcc32) | Yes at the block boundary, not inside | Faithfulness at the boundary; no interior observability needed |

If most historic variants fall in the first two rows, a small Lean library of layout equivalences would let them skip correctness work entirely. That is the practical form of "certificates become tools" available to a Lean project.

### 3.5 Cost, the property that does not transport

The paper's machinery transports properties that hold of the abstract computation. Cost is the property we care about most, and it depends exactly on the representation. The factorial measured this morning gives the cost-side counterpart of Rideau's composition theorem: R, B, S and M compose with two-factor interactions near zero and an overlap α of about 0.04 (default) and −0.18 (jcc32), against plan.py's assumed 0.1641. So the costs of these pieces compose nearly additively, measured at the i9. A cost-graded implementation (meaning transported, cost priced, composition law stated) is the formal object the cost map has been approximating numerically. calf's split between an extensional phase, in which cost is invisible, and the intensional cost effect is the existing machinery for it.

### 3.6 Migration as a speed mechanism

The useful generalisation of Open-plus-fallback is a dispatcher that chooses, at each safe point, the next implementation from statistics already computed:

- **At the block boundary:** the current form (Open or not). Choosing among stacks per block, for example S\* on Wikidata-like blocks and the base on run-dense blocks, would address the HOLD's `runs` and `pattern` losses directly.
- **After MTF/RLE2:** the run count r, the number of thin runs and the alphabet are known before induction. These predict whether contraction pays and which elimination kernel to use.
- **Inside induction:** the Bagatelle question. Is there a point at which a block, having started under retained ranks, could switch to a different representation if the retained fraction turns out high? This needs a state with an abstract reading and a constructor for the destination, which is exactly what the paper's ante-computation is.

Constraints carry over unchanged: decisions only from data decoded in this run, no stored index or sidecar, no CPU-model gating. Deoptimisation is the safety net: a speculative path records enough to resume the general one at the next safe point, as the verified-JIT work the paper cites does for compiled code.

### 3.7 Observation granularity for process

Section 7.1's trade-off applies to our gates as much as to programs. An observation that is too fine freezes things that should be free to change; too coarse, and something that matters slips through. Matched to what each lane must preserve:

| Lane | What must be preserved | Observation |
|---|---|---|
| Exploratory research run | Correct output on the registered corpora | Output digest plus the recipe's own validator |
| Research comparison between builds | Same code generation apart from the factor under test | Machine-code parity, scoped to the compared arms (#3820 as narrowed) |
| Production change | Behaviour, malformed-input handling, memory safety, speed | Full validation, B5, parity, release A/B through the shipped API |

The exploratory lane approved today is this table's first row made into process.

## 4. Threads for follow-up

- **Per-block migration.** Which statistics available after MTF predict the best composition for a block, and can the dispatch cost less than it saves? Includes the mid-induction switch.
- **Safe-point contracts.** Write R/B/S/M's boundary invariants as Lean statements plus debug assertions, and check whether that would have replaced the hand-checked R→B dependency in the 0.5.35 review.
- **Layout equivalences.** Count how many past variants were pure layout changes. If it's most of them, an `Equiv`-based layout library in Lean pays off quickly.
- **Porting the theorem.** State the observability-plus-completeness composition result in Lean for the 3–4-layer tower. At that depth setoid bookkeeping is affordable without changing proof assistant.
- **Executable interpretation checks.** A debug build that maps Rust state to the Lean model at each safe point in §3.3 and checks agreement, before any proof.
- **Kernel choice as part of the contract.** Make the requested `Kernels` observable at the API layer and test it, closing the class of fault N1 found.

## 5. Addendum: corrections from a second review (about 11:28)

A second advisory session read the paper and this entry. Three points refine the analysis above.

**A stage contract, not an equivalence.** The practical use at Pass 1 → induction is one Lean contract stating what the downstream stages need: the thin-run symbols in their original order (B3b) plus the counts induction consumes. The current two-pass producer and a candidate one-traversal producer would each be proved to supply that contract, and the consumer proofs would refer only to it. Swapping the producer then leaves the consumer proof untouched. This is Rideau's picture of two implementations of one hyper-state, not univalent transport: the two producers have no reversible correspondence between their intermediate states, so §3.4's "implementation" row applies. The decoder algebra already separates semantic proofs from count equations; this extends that separation across a stage boundary. The value is in reusing the correctness proof, not the price. The bulk-synthesis pilot (#3838) capped Pass 1 → induction at about 2.2%, so this boundary tests the method rather than promising speed.

**The transport example needs the whole structure.** For a renumbering of chase rows, an old-to-new map with its inverse is not enough. Transport works only when links and labels are carried across too, so that stepping then translating equals translating then stepping, and the same bytes are emitted. A bijection on row identifiers alone proves nothing about the table.

**Additivity is an analogy, not a theorem.** §3.5 calls the factorial's near-additivity the cost-side counterpart of Rideau's composition theorem. That overstates it. It held for the 16 combinations of R, B, S, M and P measured on the i9 on 21 December, on those corpora and builds, and supports nothing beyond them. A stated composition law for cost would still need its own conditions and its own evidence.

Two priorities follow from the review and are adopted:

- N1 (§3.2) is fixed first, with a test that asserts which kernel ran, not only which bytes came out. No new Lean work is needed for that.
- Of the migration points in §3.6, the checkpoint after MTF/RLE2 is investigated first. Mid-induction switching waits until a block-level dispatcher has shown there is a gain worth the cost of translating live state.
