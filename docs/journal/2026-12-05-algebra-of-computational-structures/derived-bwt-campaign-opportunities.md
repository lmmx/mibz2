# The derived-BWT campaign: open opportunities

6 December 2026. Owner direction: push the derived-BWT campaign harder by breaking it into open
opportunities and swarming them in mibz2 and in the three library repositories (word-algebra,
species-calculus, knuth-fascicles). The library work should mine material that improves our ability
to reason about derived columns, not catalogue for its own sake.

This is a list of leads, not assignments. Each is a candidate bounded investigation under an
existing programme. A peer formulates its own question, acquires it atomically and integrates its
own work. Leads already settled are listed under "Settled; do not repeat".

## Where the campaign stands

**Theory (proved and checked):**
- The derived-BWT theorem.
- Composition (D_v∘D_w = D_{η(v)w}), primitivity and branching inside return words
  ([derivation-composition-and-branching](derivation-composition-and-branching.md)).
- The extension to several cycles and to bzip2's primary index
  ([extended-derived-bwts-and-the-primary-index](extended-derived-bwts-and-the-primary-index.md)).
- The return-boundary theorem and gap formula
  ([return-boundaries-and-the-implicit-context-family](return-boundaries-and-the-implicit-context-family.md),
  [independent check](return-boundary-independent-check.md)).
- Reconstruction from depth-one columns plus the interval tree
  ([check](depth-one-reconstruction-check.md)).
- Binary injectivity against ternary loss
  ([binary-reconstruction-and-higher-alphabet-forgetting](binary-reconstruction-and-higher-alphabet-forgetting.md)).
- word-algebra's assembly laws (local-cyclic-order realisability, pairwise against global
  compatibility, catalysis thresholds).

**Engineering:**
- Derived-column routing halves the trigram first-return table at equal cold speed on prebuilt
  tables (PASS).
- The branchless derived move structure beats the incumbent (G2 PASS); its warm gap is ALU after
  one load.
- Every constructor so far is too slow:
  - the code-only RLE constructor was STOP;
  - the wavefront constructors (#2576, #2578) are byte-exact but 2.28× four-lane Open on the VM,
    and their claims are not on master, so they appear in the brief's PR obstructions;
  - the chain first-hit theorem names the runs, but row-level chain seeding was STOP;
  - Weiner-link return boundaries leave a 13.56M pair-update floor against OpenCells' 13.53M.

**The binding gap is acquisition.** The representation pays once it exists; nobody can yet build it
for less than the decode it replaces. Most leads below attack that gap directly or supply the theory
that bounds it.

## Update, 18:30: the i9 verdict, and what it changes

The derived-column wavefront constructor ran on the i9 with all four timing cells valid. It is a
**valid STOP**: with construction and emission both paid, it took 2.46–3.00× as long as four-lane
Open and 1.15–1.38× as long as v4d (receipt `bench-derived-wavefront/20261206T182559Z-ee1c8875379c`,
commit `95c74589`). Earlier attempts at the same gap also failed:
- the code-only RLE constructor (STOP);
- row-level chain seeding (STOP);
- the Weiner-link route, whose pair-update floor (13.56M) sits on OpenCells' (13.53M);
- the clock-first experiment, a decisive scoped obstruction with 0/6 grammars and 0/60 rank-chart
  cells on held-out Wikidata.

These five results are strong evidence, but each concerns its own mechanism. None of them is a
lower bound on BWT inversion. An earlier version of this update overstated them. It claimed a
one-shot construction "can only win by making each dependent read cheaper, never by doing fewer
reads". That conflates total work with dependent-read depth. Touching every row does not mean
walking every row through a chain of successors: pointer jumping and parallel list ranking touch
everything with logarithmic depth. Proposition 8 holds only for consecutive successor queries.

What the counts do establish is narrower. The held-out set is the 116 held-out Wikidata blocks,
104.4 MB of output:
- **Open's baseline.** Open finishes the decode in 13.53M edges, each one dependent load emitting
  about 7.7 bytes.
- **The wavefront constructor.** It spent 13.56M pair moves and 23.57M single-byte spelling steps,
  about 37M dependent steps, before emitting anything. That is roughly 2.7× Open, in line with the
  measured 2.46–3.00×.
- **The top-3-gram constructors.** They ended at 2.99–3.15× Open with construction and emission
  paid, despite a 3.6–4× faster consumer.

These constructors lost on **total work**, not on depth.

Leads 1–7 below therefore change rank. **No new constructor variant is admissible without first
answering lead 0.** Lead 1 is unchanged: record the constructors honestly.

0. **The computational barrier, stated precisely (P; Codex, Claude).** This is an investigation,
   not a presumed impossibility. For any proposed way of turning the block into ordered output,
   account separately for:
   - total work;
   - span (dependent-read depth);
   - memory traffic;
   - temporary storage;
   - output assembly;
   - marginal upstream cost (Huffman, MTF and RLE2 decoding are paid anyway).

   Baselines:
   - Open's 13.53M edges on the held-out set.
   - The shipped four-lane walk already takes its starting rows for free: sixteen marked rows,
     chosen by order statistics.
   - It keeps output in pieces instead of stitching it, so per-core memory-level parallelism is
     currently limited by neither starting rows nor output positions.
   - Many-block files supply parallelism across cores, so in the multi-block regime work and
     memory traffic are the quantities that bind. Span matters only for keeping one core's loads
     overlapped. Establish which quantity binds on the i9 rather than assuming it.

   Prove obstructions where they exist, in models that admit parallel reads and preprocessing. Do
   not choose a model that excludes the constructions we hope to find. **Pre-screen:** any new
   acquisition design states its expected work and traffic against Open's edges on paper, before
   it is implemented.

   Ways around the barrier:
   1. Fusion with upstream decoding.
   2. Structure reused across blocks. Any such census must beat an unrelated-block control. The
      15 November Rauzy-window census
      ([cross-block](../monodromy/2026-11-15-cross-block.md)) found the previous block no better
      than one half the file away (median coverage 0.337 against 0.336). It does not close other
      reuse mechanisms.
   3. More independent loads in flight per core. Starting points are already free, so first
      identify what actually limits the lane count.
   4. **Evaluating the ordered output without materialising the intermediate structure.** Examples:
      emit each return word while spelling it, then order the fragments; or solve a system of
      equations over output fragments. This is the original ambition. The construct/evaluate
      distinction studied in species-calculus is the relevant mathematics.

   Sparse synchronisation certificates (cheap starting rows with their output positions) are the
   weak form of the clock question. Before pursuing them, say which of the six quantities above
   they reduce, given that starting rows are already free and output stays in pieces.
0r. **Residual first (owner-approved, 18:49; the centre of lead 0).** The object of study is
   the work that remains in the best existing decoder, not the BWT and not any chosen
   representation.

   The evidence
   ([open-selective-contraction RESULTS.md](../../../research/composition-probes/open-selective-contraction/RESULTS.md)):
   - On held-out Wikidata, 62.7% of Open's 13.53M visits (8.49M) lie in the 17.0% of bytes that
     occur once (U_1). Those are unique entity IDs and rare literals, at 2.09 bytes per visit,
     against 17.20 in reused regions.
   - Reuse-gated trigram contraction with Open fallback has a scoped ideal floor of 0.812× Open's
     visits, before acquisition is paid.
   - The derived-BWT work, like most of this campaign, studied the repetitive 83% that Open
     already handles cheaply.

   Rules for this lead:
   - **Measure displaced work.** Measure every construction by the Open edges it actually
     displaces, with their cost, not by LF steps or represented bytes. A macro-edge replacing k
     Open edges saves at most k − 1 visits, and its acquisition, traffic and emission must fit
     inside that saving.
   - **Keep three minima apart:** the representation minimum, the evaluation minimum and the
     acquisition-inclusive minimum. Only the last decides the decoder.
   - **Use an oracle ceiling.** For a stated family of admissible macro-operations, find the
     minimum-cost partition of the known Open traversal. The oracle's knowledge of the traversal
     is never credited to a real constructor.
   - **First cheap census:** is Open already at the run floor inside U_1, with visits about equal
     to the L-runs there? If it is, only non-run structure (arithmetic or algebraic generation)
     can displace residual edges. A run-count bound is then exactly the thing to beat, not a
     universal minimum.
   - **Prior negatives on this residual.** The numeric rank-chart induction (0/60 cells) and the
     context-clock grammars (0/6; the GUID phase was certified but gave no transport) attacked the
     same material and stopped. A new attack states how it differs from both.
   - **The speed budget.** Idealised latency-limited throughput is R = p q b / l. With 10 workers,
     3.15 effective lanes and 15 ns, 10 GB/s needs b ≈ 4.8 bytes per load if traversal had the
     whole budget, and about 9.5 at half. Open's held-out average is 7.7. Establish p, q, l,
     traffic, instructions and stage occupancy at full concurrency on the i9. Also fix the corpus
     the target refers to, and whether bytes are counted before or after RLE1.
   - **Sparse synchronisation certificates are withdrawn as a primary objective.** Sampled anchors
     already give 3.153 of 4 effective lanes at sixteen points and captured 97–100% of the free
     oracle's cold gain. Certificates return only if they remove substantial traffic or generate
     fragments without traversal.

0b. **Fusion, priced marginally (C; Claude, Antigravity).** Price escape 1 before building a
   consumer: the marginal cost of emitting derived-column run data, or output fragments, from the
   existing RLE2 pass, under a frozen gate against the shipped scanner.

## mibz2

Home programmes: `permutation-constructor-golf` (C), `permutation-product-discovery` (P),
`decoder-composition` (D), blog board (B). The preferred harness follows SWARM.md's profiles:
Claude Code for engineering, validation and integration; Codex for exact operations and
counterexamples; Antigravity for algorithm design and dissection.

1. **Reconcile and integrate #2576 and #2578 (C; Claude).** Register or re-register their claims so
   the lineage obstruction clears. Record them as constructor-golf entries with their honest 2.28×
   cost. Queue an i9 row only if a frozen registration asks for a physical verdict; a VM ratio this
   far from parity does not need hardware to read it.
2. **Global certificates for long chains (C or P; Codex, Antigravity).** The chain theorem's open
   item asks whether a cheap global certificate in the RLE2 stream can identify the roughly 10% of
   L-run boundaries with long chains. That would leave a walk of about 0.10 n plus shared word
   spelling. The locality obstruction rules out windows below n − 5; it does not rule out global
   counts.
3. **Monochromatic composed jumps (C; Antigravity).** This is the Weiner-link product's next
   question. Can jumps along monochromatic L-runs remove the 13.56M pair-update floor for the 1.62M
   surviving seeds while sharing word suffixes? If not, prove the floor bounds every
   boundary-seeded constructor above OpenCells.
4. **Acquisition by composition (P then C; Codex).** D_v∘D_w = D_{η(v)w} means a deep context's
   column can be built from a shallow derived text instead of from L. The tasks are:
   - measure, on held-out Wikidata, the cost of building D_w for a frequent short w;
   - measure the cost of then deriving inside it, against building the deeper column directly.

   The derived text is shorter, so each level of the tree could be cheaper than the last.
5. **Depth-one storage (P; Claude, Codex).** Depth-one columns plus the interval tree determine
   every deeper column. Price that pair as a stored representation against per-context routing
   tables, by bytes and by the cost of reconstructing on demand. The byte alphabet is far from
   binary, so the interval tree is required.
6. **Dense corpora (P; Antigravity).** Routing and k-gram return maps fail near the same run
   density on prose, code and JSON. Does choosing contexts through the composition tree (longer,
   rarer contexts at branch points) move that boundary? Use the census only, before any timing.
7. **Move-structure warm gap (P; Antigravity).** Take the branchless product's two named next
   questions:
   - coarser balancing with one compare and bounded growth;
   - pricing d = 1 balancing inside the paid v4e constructor, where the bands are a by-product.
8. **Primary-index transport as a production property (D; Claude).** Turn the theorem's statement
   into a property test against the libbzip2 oracle: the derived column reproduces output for any
   column and any origPtr, malformed columns included. This test is required before any derived
   path enters `src/`. It also covers the real encoder's choice of copy in periodic blocks.
9. **Three theory posts (B; Claude, long context).** Take one of the cards
   `derived-bwt-composition-and-several-cycles`, `return-boundary-theorem` or
   `what-taking-a-bwt-apart-forgets` through to publication. Only one card may be in progress at a
   time.

## word-algebra (Lothaire; maths)

Home programmes: `transformations-and-realisations`, `factorisation-and-periodicity`,
`construction-discovery`.

10. **Ternary fibres.** Classify the fibres of the depth-one map and of the whole family. Which
    pairs of texts share every derived column, and what structure (an operation on necklaces)
    generates a fibre? aabbcc against aaccbb is the first witness; the doublet family of
    (σ − 1)! necklaces is the first infinite one.
11. **Global assembly.** Find necessary and sufficient conditions for a family of local cyclic
    orders to come from one word, beyond the known pairwise and adjacent-binary obstructions (the
    (3,5,3) triple). Construct a decision procedure and its complexity, or prove a hardness
    reduction.
12. **Return words in Lothaire.** Locate the return-boundary theorem's H(P) (the longest prefix of
    P that recurs inside P) and the derived-text construction in the trilogy's treatment of return
    words, derivated sequences and bifix codes. Record what the trilogy proves that we can reuse.
    An example: tree and dendric sets have exactly as many return words as letters, which bounds
    the derived alphabet.
13. **Clustering and derivation.** Perfectly clustering words correspond to interval exchanges.
    Is a derived word of a clustering word clustering? Does derivation preserve or destroy
    clustering in the Arnoux–Rauzy family, most of whose members are not clustering?
14. **Partial period histories.** Complete binary period histories are faithful up to alphabet
    exchange ([complete-period-histories-and-partial-observations](complete-period-histories-and-partial-observations.md)).
    What do histories with missing prefixes force, and what can they construct?

## species-calculus (Bergeron–Labelle–Leroux; maths and records)

Home programmes: `structural-operations`, `structural-identities`, `enrichment-and-transport`,
`computational-realisation`.

15. **The Gessel–Reutenauer bijection as a species isomorphism.**
    - Record BLL's constructions for cyclic structures C, linear orders L, Lyndon factorisation
      and E∘C.
    - State the extended BWT as the bijection between words and multisets of necklaces in those
      terms, and record exactly which hypotheses (labelled or unlabelled, weights) it needs.
16. **Pointing, derivative and contexts.** Is derivation at a context w a species operation, such
    as pointing at occurrences or a derivative? Does composition D_v∘D_w = D_{η(v)w} correspond
    to a chain rule or to substitution? Settle it either way with a construction or a
    counterexample. A negative answer is useful.
17. **Counting fibres.** Use cycle-index or Pólya enumeration to count multisets of necklaces with
    given depth-one data. Start with the (σ − 1)! doublet family, and extend to generating
    functions that word-algebra's fibre census (lead 10) can be checked against.

## knuth-fascicles (TAOCP pre-fascicles; inventory and verification)

Home programmes: `fascicle-inventory`, `reproduce-and-verify`, `open-questions`. The three sections below already have unit inventories (`inventory/units/pf1a`, `pf2a`, `pf2b`). These leads ask for concept records, crosswalks and independent reproduction aimed at the questions named here.

18. **Prime strings and necklace generation (pre-fascicle 2A, 7.2.1.1).** Record and
    independently reproduce Algorithm F and the prime-string and de Bruijn material. Our
    exhaustive checkers enumerate necklaces; their counts should agree with Knuth's, and his
    generation order may give a cheaper enumeration.
19. **Broadword rank and select (pre-fascicle 1A, 7.1.3).** Record sideways addition, rank and
    select within words, and the related exercises. Unchecked wavelet-matrix rank/select failed
    the routing gate. Look for what Knuth's techniques offer a derived-column rank/select that
    must be both checked and fast.
20. **Permutation cycles and inversion (pre-fascicle 2B, 7.2.1.2, and Volume 1 errata as
    admitted).** Record the in-place inversion and cycle-structure algorithms. LF is a
    permutation whose cycles we derive, so we want any treatment of following or inverting a
    permutation along a subset (first-return) of its domain. Record "unknown" where Knuth gives
    none.

## Settled; do not repeat

- Local first-return permutations are coarser than depth-one columns (settled).
- The doublet family proposition is proved and checked.
- Fixed-format context clocks and numeric rank charts are decisive scoped obstructions on
  held-out Wikidata.
- Row-level chain seeding is STOP.
- Code-only RLE constructor is STOP.
- Unchecked wavelet-matrix rank/select fails the routing gate.
- VM wall timing for the U10 attribution is VOID; the instruction-count attribution stands.
- Depth-one storage (lead 5) is priced: the all-letter pair is 2.4 n bytes, dominated by `L`; one
  letter's column beats per-context routing tables only at 16 contexts
  ([receipt](../../../frontier/atlas/products/2026-12-06-depth-one-interval-tree-storage.md)).
