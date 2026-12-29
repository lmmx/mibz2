# Residual-driven generation on the out-tail tour

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** Following the [five-effect calculation](effect-quantales.md) and Louis’s discussion with Dot. [Practical reading](residuals-in-practice.md) · [Executable comparison](residual_search.py) · [Output](residual-results.txt)

**Verdict.** I would retract my earlier recommendation to prioritise a residual-driven generator. Give the complete-plan checker versioned copy operations first. At the point of choosing a speller, grouping by the caller’s contract bought all the pruning that the residual bought. The stronger result is that one description of the copies rejected bad retries and supplied a priceable work delta for a valid alternative outside the old grammar.

This is a comparison of design decisions and symbolic work. It measures no elapsed time, agent tokens, model quality, compiled code quality or decoder throughput.

## 1. Fix the boundary before comparing workflows

The [archived model](tour_plan.py) starts on a nonempty crossing. The order of unread codes is already available. Each code denotes a nonempty word. After evacuating $m$ codes, the speller consumes $k$ of them. Here $m$ is a suffix count, **different from the cost map’s block-wide `m`**. Use `evac_codes` for the suffix. Normal completion has no subsequent link demand. The short path in this model consumes all $m$ codes, then repeats the nonempty marked cycle or returns control to a caller. A retry means the caller discards partial output and needs the old table. All its other restart inputs are assumed intact.

There are three important distinctions in the source.

- The [historical failure](https://github.com/lmmx/mibz2/blob/908b157b/research/composition-probes/osf-production-port/README.md) is a stock retry after reuse. The [v0.5.25 tour](https://github.com/lmmx/mibz2/blob/v0.5.25/src/open/out_tail_tour.rs) and the archived generator use widened 32-bit evacuation for the overlay example.
- At the [inspected head](https://github.com/lmmx/mibz2/blob/7085db618563a435c1bdd307478b26592995f042/src/open/out_tail_tour.rs#L1164-L1217), `evacuate_to_edges_u16` packs two bytes per code into the byte view of the link table. Its source is a succession of page fragments. [Plain completion](https://github.com/lmmx/mibz2/blob/7085db618563a435c1bdd307478b26592995f042/src/open/out_tail_tour.rs#L1973-L1977) clamps and repeats.
- [SettleOutcome](https://github.com/lmmx/mibz2/blob/7085db618563a435c1bdd307478b26592995f042/src/open/out_tail_tour.rs#L26-L35) distinguishes `NotApplied` with restored edges from `RetryFromRuns` with potentially spent edges. [One caller](https://github.com/lmmx/mibz2/blob/7085db618563a435c1bdd307478b26592995f042/src/open.rs#L859-L875) reseats strips and reconstructs ranks from untouched queues before walking. [Another](https://github.com/lmmx/mibz2/blob/7085db618563a435c1bdd307478b26592995f042/src/open.rs#L1826-L1832) propagates failure on that outcome. A rule equating every retry with an immediate read of old edges would misclassify real code.

The experiment models the first two storage widths and a stock retry contract. It checks that a different restart source can remain available with a one-token `Need("runs", 1)` witness. It does not reconstruct ranks, implement settlement or prove any production exit valid. The stock-retry policy used below is a design control, not a proposed change to master.

## 2. Three ways an agent could work

| Workflow | Information the agent or tool must provide | Work before a candidate reaches Rust | What still falls on the agent |
|---|---|---|---|
| 1. Propose one complete design and price it | Algorithm, construction, state retained, guards, block counts, intended machine, route and comparable baseline | Account for changes to counts and prices, or produce a trace. Inspect assumptions and sensitivity. | Justify every fallback, remember omitted work and identify the relevant price regime. An arbitrary `IdeaSpec` has no check for stale links. |
| 2. Generate complete plans and check them | A finite vocabulary of placements, widths, spelling inputs, exit policies and their obligations | Construct a whole plan. Run the forward checker. Only admit valid plans to access accounting, pricing and optional emission. | Define correct primitives and caller requirements. Prove anything the checker abstracts away. Group plans if only the lowering changes. |
| 3. Restrict a partial design | All the same contracts plus a prefix state, suffix requirements and a guarantee about what the unbound middle may change | Execute or summarise the prefix. Pull each exit’s demands backwards. Filter the menu before selecting a lowering. Recheck the resulting plan when it acquires more detail. | Maintain summaries, branch correlations, failure explanations and a way to admit unsupported ideas. A filter can only select among choices it knows about. |

These are conceptual workflows, not three separate existing tools. In particular, the [archive](tour_plan.py) already calls `check` inside `sites`. Iterating `interface` on the bad plan raises `Stale`. Its `rust` emitter checks too. An agent using that interface already gets workflow 2 for a proposed plan. In contrast, the [cost planner](../../../research/cost-map/plan.py) accepts numerical deltas without a semantic proof. A bare count fold would give exactly the same evacuation bill to legal overlay/repeat and illegal overlay/retry. Equal work in this slice cannot settle legality.

For one new idea there may be only one candidate. A single forward pass is then hard to improve upon. A generator earns its keep only if an avoided binding entails real work, such as constructing a specialised trace, synthesising an adapter or requesting a kernel, and the same work would survive a simple factoring of workflow 2.

### Replay the four plans

The [archived quantale](quantale_check.py) tracks live, destroyed and faulted states. Write $K$ for destroying the old table, $R$ for demanding it, $I$ for no change, $A=R\triangleright K$ for the greatest bound safe from live entry and $F=K\triangleright R$ for failure. The residual is the greatest permitted remaining effect when it exists.

$$
x\sqsubseteq p\backslash A\quad\Longleftrightarrow\quad p\triangleright x\sqsubseteq A.
$$

| Prefix | Bound on remaining effects | Local repeat | Stock retry |
|---|---|---|---|
| Private, $I$ | $I\backslash A=A$ | Pass | Pass |
| Overlay, $K$ | $K\backslash A=K$ | Pass | Reject |

The move destroys a version. Spelling the new codes is neutral **only for the old-link observation**. Its own input needs checking. The forward checker examines four plans. The residual version can compute two bounds and test two exit effects under each, giving three complete plans. One avoided tuple saves no Rust compilation. The archived residual even enumerates all five effects per query unless cached. A two-row table or one caller precondition expresses this case fully.

`four()` checks all four decisions against the original `check` and `residual`, compares 12 ordered event streams at $k=0,1,255,256$ and $m=256$ with `interface`, and matches the three accepted Rust bodies as text in [tour_variants.rs](tour_variants.rs). The $k$ values test interface boundaries, not reachability of every exit. No Rust was compiled.

## 3. A positive control the five maps cannot express

Consider the following policy. Before overlay, copy precisely the link bytes that will be overwritten to a private backup. Spell from the overlay. Only on short exit, restore those bytes and request the stock walk.

A storage blunder here would be to invent an unconditional effect $D\mapsto L$. It lies outside the original extensive maps and would let a plan restore a value it never saved. More fundamentally, after either a saved or unsaved overlay the table itself has been destroyed. A suffix reading the backup distinguishes the two states. The original observation deliberately forgot that location. Even if one records the save’s read as $R$, a read followed by discarding the value has the same old-link effect as a read followed by keeping it. Only one supplies the required evidence.

### A small operational extension

[The executable](residual_search.py) uses byte addresses of the form (region, offset). Initially each original byte has its own identity. A different address with equal data on one input is insufficient evidence of equality on every input. The three operations are these.

| Operation | Value interpretation | Work interpretation |
|---|---|---|
| `Copy(src,dst,count,read,write,start)` | Transfer source identities in order, with zero extension for widening. Source and destination regions are distinct. | For each element, one read of `read` bytes and one write of `write` bytes. |
| `Spell(region,width,k)` | Require the first $k$ encoded values, including zero high bytes if widened. Preserve the two storage regions. | One logical read per consumed code. Dictionary and output are outside this slice. |
| `Need(region,size)` | Require the original identities of a prefix at the caller boundary. | A precondition. The caller’s eventual accesses are outside this slice. |

Save, evacuation and restore are all instances of `Copy`. The prefix moves the unread codes, then the speller runs, then the exit policy applies. On ordinary completion the suffix is empty. On the short branch it may include copies followed by a demand. No operation recognises a whole implementation. The menu of candidate sequences is still supplied by us. The tool does not invent saving.

The forward interpreter propagates identities. The backward interpreter starts at the end with no demands. A demand adds an equality, and incompatible equalities fail. A copy replaces an obligation on its destination with the corresponding obligation on its source. Every actual source read needs an initialised byte even if the destination is dead. A zero extension discharges a requirement for constant zero and contradicts a different required origin. Unwritten addresses keep their obligations.

For this deterministic fragment, with the stated layout assumptions,

$$
s\models \mathrm{requirements}(c)\quad\Longleftrightarrow\quad
\mathrm{run}(s,c)\ \text{has no missing or stale read}.
$$

For a single copy this is substitution in the postcondition plus source initialisation. Nonaliasing makes the substitutions simultaneous. Reads conjoin equalities and leave the state unchanged. Applying the argument backwards over the list proves the claim by induction. This argument assumes adequate writable capacity and the model’s disjoint allocations. The Python checker creates destination entries implicitly. It does not establish a Rust allocation, alignment or borrow proof.

**Precisely which residual is this?** For an initial state $s_0$ let $G$ be the language of safe operation sequences from it. After a feasible prefix $p$, the admissible continuation language is

$$
p^{-1}G=\{c\mid pc\in G\}.
$$

This is the left quotient of a language by a prefix. Under concatenation with the prefix on the left, it is the right residual of the singleton language $\{p\}$ against $G$. The code decides membership for a finite menu via the precondition above. It does not construct a greatest map in a new finite effect quantale. The five-map result is used directly only on its original fragment. If the middle is unknown, skipping it requires a separately justified promise that it preserves the suffix’s required values and has valid inputs. If the promise is missing, defer the decision.

### What was falsified

The forward and backward checks agree with an independent coverage criterion over **1,386 combinations** of suffix lengths 1–9, two destination widths, save sizes and restore sizes. For aligned byte prefixes in this test the criterion is $wm\le r\le b$, where $r$ is restored length and $b$ is saved length. An extra restore byte beyond the saved prefix is an uninitialised read. The experiment also makes a concrete 514-byte round trip against a byte array with an untouched tail.

For 257 packed codes the first failing obligations are instructive.

| Deliberate defect | Witness |
|---|---|
| Direct retry after reuse | Edge byte 0 contains code byte 0 |
| Restore one byte too few | Edge byte 513 still contains code byte 513 |
| Save starting one byte late | Edge byte 0 receives original edge byte 1 |
| Reuse the backup for a copy of the overwritten table | The restored origin is a code |
| Restore before spelling | The speller finds links where it expects codes |
| Restore after requesting retry | The demand has already failed |

The Python implementations share the byte mapping and demand definitions. Agreement alone cannot detect a shared modelling error. The coverage formula, concrete example and archive comparisons constrain that risk. None establishes correspondence to the actual page iterator.

## 4. Can we prune a meaningful family?

The [spelling screen](../../../research/explorations/hot-loop-chain-spelling/spell-screen/src/main.rs#L3127-L3136) registers T0–T6. These are real alternative implementations, including unrolling, SIMD packing and different long-word paths. The script reads the seven registrations, checks for each evacuation speller and checks the 14 calls to the shared packed evacuation routine. The [study](../2026-12-19-hot-loop-chain-spelling.md) describes the original comparison.

Our cross-product is hypothetical. It asks which adaptations one would request if all seven could be made to consume the same evacuated slice and leave the relevant storage intact. The actual routines contain more than that slice. They are not demonstrated to be interchangeable, to cross at the same offset or to expose our proposed exit choices. In particular the script binds **names**, without generating seven kernels or treating them as seven distinct traces.

| At the crossing | Short exit | Candidate bindings | Admissible |
|---|---|---:|---:|
| Packed overlay | Local completion | 7 | 7 |
| Packed overlay | Stock retry | 7 | 0 |
| Save, packed overlay | Local completion | 7 | 7 |
| Save, packed overlay | Stock retry without restoring | 7 | 0 |
| Save, packed overlay | Restore then stock retry | 7 | 7 |

The menu excludes restore without an allocated backup up front for every strategy. Saving followed by local completion is legal but wasteful in this slice. Keeping it demonstrates that safety is not profitability.

- **Flat complete enumeration** binds 35 requests, checks 35 complete plans and admits 21.
- **Grouped complete enumeration** checks five complete representative plans, then binds 21 requests.
- **Early restriction** evaluates two prefixes, checks two common speller inputs and tests five exit requirements, then binds 21 requests. All three methods return the same set. The last two generate the same ordered list.

The grouped and early comparisons use the extended forward and backward interpreters respectively. The old checker has no save operation. It would be misleading to call these 35 runs of that checker.

There is a real family to remove. If an upstream decision requires stock retry and the prefix has committed to destructive reuse without a surviving copy or a permitted constructor, no speller preserving that state can rescue it. Stop before requesting any of the seven adaptations. If local completion or rebuilding remains possible, pruning the entire prefix is unsound. A required restore after saving also rules out every lowering that uses the backup as scratch before its last read.

**The additional advantage over grouped checking was zero bindings.** Even the flat checker can reject all invalid candidates before pricing or code generation. A residual can guide the conversation earlier if constructing a complete representative itself requires expensive design work. This experiment provides no evidence that it does here. In particular, multiplying 14 by the cost of compiling a kernel would invent a saving.

A useful break-even test is to count only work avoided relative to the best grouped baseline. Let $D$ be design or analysis work spent on representatives that a partial check could have avoided, and $H$ the extra cost of authoring and maintaining the partial contracts, querying them and correcting false exclusions. Prefer incremental search when $D>H$ over repeated uses. Neither quantity is measured by a plan count. In this slice a simple requirement on the exit is likely cheaper than a new search engine.

## 5. Work, bounds and prices

### Exact for the stated operations

Write $w$ for bytes per destination code, $m$ for evacuated codes, $k$ for consumed codes, $b$ for saved bytes and $r$ for bytes actually restored. There are $2m+wk+b+r$ read bytes and $wm+b+r$ written bytes.

$$
B=2m+w(m+k)+2b+2r.
$$

The caller demand has no event. Executing a new stock walk or rebuilding the table would add work. A private destination needs $wm$ bytes of separate payload, an overlay needs none, and a dedicated backup adds $b$. These are simultaneous dedicated capacities in the model, excluding existing storage, padding, allocator rounding, page faults and concurrent workers. A pre-existing free range could change the incremental allocation. Its disjoint lifetime would need evidence.

At $m=k=256$, the effects of width and placement separate cleanly.

| Realisation | Dedicated payload | Access bytes without restore | Access bytes if restored |
|---|---:|---:|---:|
| Private 16-bit | 512 | 1,536 | — |
| Private 32-bit | 1,024 | 2,560 | — |
| Overlay 32-bit | 0 | 2,560 | — |
| Overlay packed 16-bit | 0 | 1,536 | — |
| Saved overlay 32-bit | 1,024 | 4,608 | 6,656 |
| Saved overlay packed 16-bit | 512 | 2,560 | 3,584 |

For the packed example at 257 codes, 514 bytes touch 129 link words. A byte-preserving backup takes 514 bytes. A whole-word backup would take 516. Both can be valid with sufficient capacity. Saving 128 words leaves two bytes uncovered. Where backup and private scratch require identical fresh space, private storage beats the saved overlay on this traffic metric and also permits retry. That is a useful reason to deprioritise a control despite its correctness. It is not a machine-speed ordering.

### Conservative bounds

For an exact-size save, $b=wm$ and $r$ is either zero or $b$. With $0\le k\le m$ the saved plan touches at most $2m+6wm$ bytes in the slice. For the observed block multiset the all-restore sum bounds this slice under fixed $m$ values. It cannot bound re-inversion, another decoder pass, additional crossings or altered block routing. A probability of retry is unnecessary for the bound. For an expectation one needs the size-weighted retry mass $\sum_i b_i\Pr(\mathrm{retry}_i)$, which a count of failed blocks alone does not determine.

### Apply the actual planner, with a deliberately narrow interpretation

The [cost-map rows](../../../research/cost-map/results/block-costs.tsv) have **233 Open blocks, 8,143,545 evacuated codes, 115 odd lengths and a maximum of 130,359**. The [spelling study](../2026-12-19-hot-loop-chain-spelling.md) reports 8,139,476 across 233. The difference is 4,069. I have not established its cause. All sums below use the TSV alone. They are conditional calculations holding evacuation counts fixed, with $k=m$, not predictions that an alternative scheduling policy preserves those counts.

| Packed 16-bit case | Logical access bytes | Maximum dedicated bytes for one block | Additional copy payload vs bare overlay |
|---|---:|---:|---:|
| Bare overlay | 48,861,270 | 0 | 0 |
| Private | 48,861,270 | 260,718 | 0 |
| Save, never restore | 81,435,450 | 260,718 | 16,287,090 |
| Save, always restore | 114,009,630 | 260,718 | 32,574,180 |

Whole-word rounding would add 230 bytes to the **sum of saved payloads**. The maximum block capacity would rise by two. Summed payload, peak storage and access volume are different quantities.

The script loads [`CostPlanner(release="0.5.35")`](../../../research/cost-map/plan.py#L160-L217), verifies the same Open rows and calls `price_ops_ms_x1` in `1t` mode with just the additional `seq_memcpy_dram_byte` payload. The [i9 table](../../../research/cost-map/results/i9-prices.json) prices one payload byte at 0.0282 ns. A memcpy price already includes reading and writing. Multiplying it by both sides of the copy would double-charge.

- One packed save over these blocks gives **0.459296 ms** under that price.
- Saving and restoring on every block gives **0.918592 ms** under that price.

These are applications of a calibrated DRAM throughput coefficient. There is no evidence here that the individual backup copies operate in that regime. Scalar byte events specify work, not emitted instructions. A bulk copy could have different granularity, cache residence, overlap and first-touch behaviour. The zero entries in [the output](residual-results.txt) mean no *extra backup payload* charged, never a free implementation. Widening, the speller, caller recovery and changes to other stages remain unpriced. No entire-decoder prediction, speedup, calibration update or physical benchmark follows.

For a planner integration use `IdeaSpec.extra_ops_x1` only for justified, incremental operations. Keep a changed stage’s existing cost out of the increment. Replacing the consumer may require a new stage model. Preserve block routing, release, machine and composition assumptions from the [cost-map guide](../../../research/cost-map/README.md). Do not infer that a stage price is current just because the planner accepts it.

### What the performance interface actually sees

The descriptor supplies region, direction, width, count and offset. `counts` folds these without materialising an event per byte for the corpus. `events` expands the same sites when ordering matters. At 257 packed codes with restore, a temporary [`dstl 1`](../../../research/projectors/FORMAT.md) stream round-trips through the [existing NumPy reader](../../../research/explorations/projected-ideas/scripts/dstl.py). All 2,827 records and 3,598 access bytes reconcile. Synthetic contiguous addresses use no load-dependent addressing. This checks serialization and agreement of the model’s fields only.

The [actual distillate tour](../../../research/distillate/src/tour.rs#L574-L617) records page-chain loads, segment metadata, source fragments, address dependencies and chunked copies. The small trace omits them. A backup’s value dependency on a previous store does not belong in `dstl.dep`, which names an earlier load used to compute an address. Keep value origins and guarded exits beside the trace. Sending the synthetic stream to a cache projector as a production trace would lose both the address behaviour and the counterfactual continuation.

## 6. Where Wend fits

The relevant precedents are [Wend’s relation semantics §15.1–3](https://github.com/lmmx/wend/blob/b3bd497547e6e45abb168e8bdfe89232f958cd32/docs/SEMANTICS.md#151-the-bindings-considered), [EffectGraph §15.4](https://github.com/lmmx/wend/blob/b3bd497547e6e45abb168e8bdfe89232f958cd32/docs/SEMANTICS.md#154-effects-across-steps) and [obligations §15.6](https://github.com/lmmx/wend/blob/b3bd497547e6e45abb168e8bdfe89232f958cd32/docs/SEMANTICS.md#156-what-a-requirement-relies-on). I inspected the declarations and [fact-forgetting and discharge code](https://github.com/lmmx/wend/blob/b3bd497547e6e45abb168e8bdfe89232f958cd32/src/wend/effects.py#L846-L915). This comparison is by source inspection. No Wend code was executed or changed.

**Symbolic families.** Wend asks about equality and containment under shared bindings, retaining `always`, `sometimes` with an example, `never` and `unknown`. Use the same discipline for memory, with a common allocation identity and a shared binding for $m$, the branch and the layout. Two half-open ranges $[a,b)$ and $[c,d)$ on that allocation overlap iff $\max(a,c)<\min(b,d)$. The packed write $[0,2m)$ touches link $j$ iff $4j<2m$ for nonnegative $j$. At $j=128$, $m=256$ misses and $m=257$ hits. Those two bindings make a useful explanation. A proof of coverage needs the same $m$ on both sides. Prove branch feasibility separately to avoid a vacuous universal statement.

Memory ranges can partly overlap without either containing the other. Address calculation also needs allocation bounds, overflow, alignment, aliases and sometimes modular splitting. Comparing names as path strings cannot establish any of this. Distinct region names in our script are an assumption. A real implementation must justify that assumption before using it to prove independence.

**Dependencies and hazards.** The save reads old edges before reuse destroys them. Evacuation supplies codes to spelling. Spelling must finish before restoration destroys those codes. The save supplies the backup read by restoration. Restoration supplies the old value required by the caller. Multiple writes to the same bytes need an order. A graph keyed only by the name `edges` cannot say which writer a reader needs. Distinguish logical versions even when physical ranges coincide. Include the guard so a short-exit obligation does not impose a restore cost on normal completion.

**Discharge.** Wend retains a fact until an intervening effect may invalidate it. Preserve the witness and the invalidating step, and distinguish these outcomes.

| Judgement for a memory obligation | Example |
|---|---|
| Discharged | A covering restore from the surviving backup delivers every demanded origin. |
| Refuted in this model | Byte 513 still has code provenance when the caller demands the old table. |
| At risk | A speller may use some backup bytes as temporary storage. Its footprint is unknown. |
| External | A caller promises the retained queues needed for reconstruction. The fragment cannot prove that promise. |

Unknown overlap must block an unconditional safety claim. It is not evidence that a particular execution fails. A logical version mismatch refutes the origin contract, even when two byte values happen to agree. To permit reconstruction by a different computation we need an equality theorem for what the caller observes. Reusing an address or proving the storage exists is insufficient.

A graph gives order constraints between declared effects. A residual asks which continuations meet a contract after a choice. Neither supplies the missing copy or a proof that a re-inversion is equivalent. The useful precedent in Wend is the separation of symbolic relation, invalidation and evidence for a requirement, including uncertainty. The experiment implements concrete substitutions only, without a symbolic alias solver or automatic scheduling.

## 7. Lean, new ideas and the next decision

There is already a more relevant integration point than a new language. [`Cost.lean`](../../../research/lean-bwt/LeanBwt/Cost.lean#L450-L550) gives `tourWords_tourLength_spec`, `tourReadout_eq_take_tourLength` and spelled-length results. [`Program.lean`](../../../research/composition-probes/decoder-algebra/Program.lean#L153-L226) separates the decoder equality `correct`, structural `Work`, `work_spelled`, `Traffic` and schedule-dependent counts. Those records do not determine which bytes the caller can still read. The single-cycle theorem requires its single-cycle hypothesis and cannot justify the short-cycle fallback by itself.

For this tour, I would add the following obligations at the handoff, before expanding the list of primitives.

1. **Meaning.** Relate the page order, already spelled prefix and remaining codes to the marked readout. Show that local completion or a restart produces the specified result, including failure behaviour. The assumption that a partial output can be discarded belongs in the caller contract.
2. **Storage.** For a write footprint $W$, saving the old bytes on a covering set $S$, preserving that backup and restoring it yields the old table if $W\subseteq S$ and the complement was unchanged. Prove this pointwise inside and outside $S$. Require spelling to consume the evacuated version before its last copy is lost. Prove bounds and nonaliasing for the Rust layout separately.
3. **Work.** Add the crossing count, consumed count, transfer widths and guarded copies to a local count record. Prove the width sum of its events equals the count fold by composition. Connect the values to the actual loop bounds. Do not derive the evacuation count from `work_spelled`.
4. **Realisation.** Audit an emitted implementation against these contracts. Compare an independently observed access stream with the predicted footprint before trusting new prices. This step is outside the present no-benchmark investigation.

What happens when the agent has a genuinely new idea?

- If it merely changes placement, spelling order within a proved contract, or the extent of an existing copy, reuse the same legality and count rules. A different order still needs evidence if it changes the meaning of the readout. Our little Python model supports prefix copies and widths, not arbitrary reorderings.
- If it reconstructs the original links from retained queues, record a new producer with that precondition and a claimed output relation. Reuse downstream checks once the relation is established. The reconstruction needs a semantic witness, an account of its accesses and a price that applies to those accesses. Forcing it into a byte copy would be wrong.
- If it invents a traversal with no comparable evacuation boundary, start with its mathematical contract and an independent work estimate. Reuse existing downstream observations where possible. A fundamentally different constructor may require new proofs, instrumentation and calibration. Mark these gaps explicitly. Excluding it just because the old vocabulary cannot express it would bias the search against discovery.

A common description helps when the same fact currently has to be transcribed several times. Here the source and destination, widths, access order and surviving versions determine checks and costs. It does not make a semantic proof, a physical implementation and a fitted price interchangeable. In this experiment there are still two interpreters to maintain, plus the connection from them to real source. Generalising them before a second use could increase agent work.

**Decision.** Keep complete plans grouped by the commitments that affect their callers. Offer the backwards query as an explanation for an unfinished design. Before investing in incremental search, record cases where a partial query prevented expensive work that a grouped complete check would actually have required. Count generated variants, price projections, agent effort and unsupported proposals separately. A smaller enumerated Cartesian product alone is insufficient evidence.

## Reproduce

In a checkout containing this entry, from the repository root, use Python 3.11+ and NumPy with assertions enabled.

```sh
python3 -B docs/journal/2026-12-29-storage-effects/residual_search.py
```

The [recorded output](residual-results.txt) used the repository inputs at [7085db6185](https://github.com/lmmx/mibz2/tree/7085db618563a435c1bdd307478b26592995f042). The script checks the historical bodies and the spelling screen’s source shape, so later source changes can invalidate that comparison. It reads the committed calibration files, refuses missing inputs, writes a temporary synthetic trace and performs no timing, decoder build, Lean build, kernel generation or network calls. The only new implementation is a journal experiment that produces and filters plans. There are no production changes.
