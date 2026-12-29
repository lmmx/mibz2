# The same tour, observed at a boundary

**ChatGPT Astra chat · Tuesday 29 December 2026 · London**  
[Practical conclusions](README.md) · [Laws and counterexamples](laws.py) · [Corpus replay](evidence.py) · [Recorded results](evidence.txt)

## 1. A question about substituting fragments

Can we replace one part of the tour by another while preserving what a caller can observe? There are several possible callers. A fallback cares which version of the links survives. The page guard cares where the cursor first violates the reservation. The recorder cares how much work had occurred **at that point**. These questions induce different equivalences on the same execution.

I use the code and tables at [ec40a27](https://github.com/lmmx/mibz2/tree/ec40a27782fa9d818aacc018c9508707994148d0). The existing [five maps](../2026-12-29-storage-effects/effect-quantales.md) and [page profiles](../2026-12-29-evacuation-contract/investigation.md) both survive this investigation. A pair of them suffices for some clients. It loses information needed by others.

### Common description

Start from an **ordered execution with marked decisions**. This can be read off an existing walk. At a word we have its position and logical width, the actions before its guard, and the actions that occur if spelling proceeds. An action can read a demanded version, overwrite a range, or contribute a labelled access. Keep the destination, width and original byte identities when that distinction matters. A decision selects a continuation, such as continuing directly, evacuating a suffix, finishing locally, or declining with a particular recovery obligation.

An execution boundary has a control point and the state the next fragment can inspect. For example, it may include the cursor, valid page extent, code index, live versions and dispatch tag. The detailed model may retain a pending long word, page lists and settlement state. Weights are additive vectors of counts with specified sources and units. A read and a store each contribute their own width to traffic. Reserved capacity is a separate observation. It does not add like traffic.

One mathematical semantics for this is a relation of triples $(s,w,t)$ over boundary states and work vectors. A fragment denotes its possible transitions, including the exit tag in $t$. A stale demand reaches an explicit error state. Give it an absorbing continuation so that errors cannot disappear by being mistaken for an unavailable transition. Sequential composition joins the intermediate states, adds weights, and hides that intermediate state.

$$
A B=\{(s,u+v,t)\mid \exists r.\ (s,u,r)\in A,\ (r,v,t)\in B\}.
$$

Choice is union. The identity is the zero-weight diagonal. A control point distinguishes a normal return from a transfer to a handler. A fragment intended to run only on direct continuation must propagate other exits unchanged, or be connected to the appropriate handler explicitly. Dropping incompatible exits before checking legality can erase a failure.

For a chosen observation $O$, write $a\sim_O b$ when every admissible prefix and suffix, including the empty ones, yields the same observation for both fragments on every admitted input. Use sets of outcomes for exact choice and existential failure for safety. Fix the contexts before taking the quotient. This is a two-sided congruence by substitution of contexts. For deterministic within-page sequences below we can calculate canonical representatives explicitly. We do not claim to minimise the full relation on decoder states.

The two smaller algebras come from the same guarded computation **under restrictions**. A fixed path gives ordered storage actions. A fixed page and width stream give a parametric family of paths indexed by room. Erasing control and then multiplying unconditionally generally gives a different answer from selecting a path and then interpreting it.

## 2. Legality alone

Track one irreplaceable version of the whole link table, with states $L<D<X$ for live, destroyed and stale demand. A storage action has one of three elementary effects. Do nothing $I=(L,D,X)$, destroy $K=(D,D,X)$, or require the original $R=(L,X,X)$. A tuple lists the images of the three inputs. Products run left to right, so $fg=g\circ f$.

The remaining maps are $A=RK=(D,X,X)$ and $F=KR=(X,X,X)$. These are all monotone inflationary maps of the chain. The image of $X$ is fixed, the image of $D$ is $D$ or $X$, and the image of $L$ is bounded by that of $D$. This enumeration proves closure. Pointwise maximum is join. Function composition is associative and unital. Precomposition preserves pointwise maxima by evaluation, postcomposition because every monotone map on a chain preserves binary maxima. Thus both distributive laws hold.

**Exactness and necessity.** Starting live, use the contexts (empty, empty), (empty, require), (destroy, empty), (destroy, require). With 1 meaning failure, the four-bit signatures are as follows.

| Effect | I | K | R | A | F |
|---|---|---|---|---|---|
| Signature | 0001 | 0101 | 0011 | 0111 | 1111 |

Equal transformers are substitutable. The signatures separate all five. For unconditional nondeterministic paths taking the worst transformer answers whether *some* path can fail under a common continuation, by distributivity. The reduction presupposes that all stated combinations are feasible. Guard correlations are treated in §5.

The result is exact only for the old-version question with irreversible destruction. One overwrite and two overwrites both give $K$. One read and ten give $R$. Neither multiplicity nor byte extent survives. Conversely, identical byte counts cannot detect a read from the wrong origin or distinguish reading before a write from reading afterwards. In particular $RK$ and $KR$ have the same action multiset.

**Restoration changes the state space.** A correct backup can take a destroyed table back to live. Every element above is inflationary. There is no such restoration in the five maps. Even a map $D\mapsto L$ would need to know which bytes were saved and whether they survived. Use the [byte-origin checker](../2026-12-29-storage-effects/residual_search.py#L33-L154) there. A fully encapsulated save, overwrite and restore can preserve the original at its external boundary while being distinguishable from identity by its work or an internal demand. This qualification matters when interpreting the common description.

## 3. The geometry of a page

Use the [existing strict guard](../../../src/open/out_tail_tour.rs#L1237-L1342). At entry with $c$ codes, boundary $B$ and effective output position $D$, room is $s=B-D-16c$. If negative, transfer immediately. For an internal fragment assume $s\ge0$. After $j$ words let

$$
x_j=\sum_{i=1}^j (w_i-16).
$$

Only a long word can increase this. A hit occurs at the first $x_j>s$. The observation on a fragment is its length $n$, net excess $d=x_n$, and, for every nonnegative integer room, the hit index or pass. On a pass the new room is $s-d$. At a hit the triggering code has been consumed. The number still unread is the total code count less the entry index and the hit index.

The [canonical representative](../2026-12-29-evacuation-contract/contract.py#L50-L85) is $P=(n,d,H)$ with strictly increasing positive records $(h,j)$ in height-first order. Each wins at the previous height, with zero for the first. Each height is recoverable as one plus the largest integer room at which its index wins. A nonrecord never wins. These facts prove both sufficiency and necessity for this observation. A single known room requires much less.

To concatenate $a,b$, add lengths and excesses. Keep the left records. Shift the right records by $(d_a,n_a)$ and retain those above the left maximum, taking zero when empty. A discarded right prefix remains dominated after a constant shift. Thus the formula computes the profile of concatenation, proving associativity with empty identity. Length matters to locating a later hit. Net excess matters even with no records, since [15] and [16] behave differently before [17] at zero room.

There is no fresh entry test at an internal cut. A real next page needs its own length and reservation and may trigger settlement. The signed cursor supplied by [the settlement replay](../2026-12-29-evacuation-contract/contract.py#L111-L141) is sufficient at entry. Predicting that cursor can require the run bytes, seam carry and temporary expansion. Equal-width streams can expand differently. All monoid statements below use finite mathematical word lists, with the 256-code physical limit checked when instantiating a page. They do not identify a segment with a page.

## 4. A joint quotient for a stopping decision

**When the product works.** On an uninterrupted list of words, each with unconditional actions, the map to (page profile, whole-list storage effect, whole-list additive work) is a monoid homomorphism by the preceding proofs. Equality of these coordinates is precisely the equivalence for jointly observing those completed summaries. In the actual direct speller old links are untouched until evacuation. Given the layout, first hit, placement and continuation, the caller can decide the coarse link obligation externally. No per-word link map needs to be stored in this case.

**When the product loses information.** A guard can transfer control before actions already included in the full-list totals. Consider one word [17] at room zero. Place $K$ before the guard in one fragment and after it on the continuing path in the other. Both have the same $P$, total $K$ and full action count. A hit handler demanding $R$ fails only in the former. This is a separating abstract ordering test. The production tour does not speculatively destroy links at every word.

For the precise restricted joint observation, let a payload be an element of a monoid $T$. Here $T=Q_5\times\mathbb N^k$, multiplying effects in order and adding counters. Write $b_j$ for the actions through the test at word $j$ and $a_j$ for the remaining actions on normal continuation **of that word**, each interpreted in $T$. Define

$$
t=\prod_{i=1}^n b_i a_i,\qquad
p_j=\left(\prod_{i<j} b_i a_i\right)b_j.
$$

Observe the grade $(n,d)$, pass payload $t$ and the function returning either pass or $(j,p_j)$ at the first hit for each incoming room. The storage component can be probed with the four contexts of §2, and work is observed exactly. Underlying word bytes, post-hit branch work and the identity of a pending value are outside this observation. If a handler needs them it must receive them from the underlying execution.

**Representative and law.** Keep $(n,d,t,[(h,j,p_j)])$ only at the same record highs. With $H_a$ the largest retained height or zero, append to the left records

$$
[(d_a+h,\ n_a+j,\ t_a p)\mid(h,j,p)\in R_b,\ d_a+h>H_a].
$$

The new total is $t_a t_b$. A left hit does not execute the right fragment. A surviving right hit requires a full pass through the left and therefore receives exactly $t_a$. These two cases prove the rule. It is associative because summarisation commutes with list concatenation and payload multiplication is associative. The empty list gives $(0,0,1_T,[])$.

**Equivalence theorem.** Equal representatives give all the same observations and remain equal in all within-page contexts by the rule. Conversely the grade is observed, a sufficiently large room observes $t$, and the first-hit function recovers all heights, indices and payloads by §3. A different payload at any winning record is separated at its preceding height, with a storage context if needed. Thus these representatives classify exactly the stated equivalence on realised fragments. This is an information result, with no claim about minimum encoding size. In a restricted client, constant components such as pre-evacuation link identity can disappear.

A hit payload counts events already performed. It does not generically supply the remainder. Natural-number counters allow subtraction when the later path is known to perform the same remaining work. Storage transformers have no such cancellation, and alternate spell paths can change their access pattern. A pending long-word copy is a real example of an obligation across the cut.

## 5. Choice, feasibility and Gordon’s laws

I use [Gordon, TOPLAS 2021, Definition 3.1 and 3.8](https://arxiv.org/pdf/1808.02010#page=8) ([DOI](https://doi.org/10.1145/3450272)). An effect quantale needs a partial join semilattice, a partial monoid, and both distributive laws **including agreement of definedness**. Testing equations only when both expressions happen to exist misses a failure below. No iteration or residual operation is assumed.

| Carrier and meaning | Choice | Verdict |
|---|---|---|
| Five old-version maps | Worst map | Yes, §2 |
| Exact page or decorated deterministic summary with no specified join | None supplied | Monoid only |
| Same summary with join only on equality | Equal inputs only | Fails left distributivity by definedness |
| Geometry at a fixed length and net excess for each join | Earlier possible hit for each room | Yes, partial join across grades |
| Independent product of that geometry, five maps and additive counters | Envelope and coordinate maxima | Yes for componentwise bounds, loses correlations |
| Route using earliest hit and maximum work as a single outcome | Merge exit and work independently | Fails right distributivity |
| Finite nonempty sets of decorated summaries | Union | Yes for independent alternative sequences |
| Weighted relations with boundary states | Union | Yes for explicitly represented feasibility |

### Why equality-only join fails

Let $a=[17,15]$, $b=[16,16]$, $p=[15]$. The first two have equal grade but different profiles. Their equality-only join is undefined. Both $pa$ and $pb$ have length 3, net −1 and no positive record. Hence $(pa)\sqcup(pb)$ exists but $p(a\sqcup b)$ does not. Unit payloads give the same witness for decorated summaries. The join itself is partial associative, commutative and idempotent. The failed law is reflection of definedness by left multiplication. With a common right suffix, equality of concatenations implies equal left grades and equal original records by truncation, so the analogous equality-join issue does not arise on the right for bare geometry.

### An actual partial effect quantale of geometry

For $P$ let $H_P(j)$ be the highest nonnegative prefix excess reached by position $j$, including zero. A join exists exactly when the grades $(n,d)$ agree. Use the pointwise maximum of the two running-high functions and keep only its increases. This answers the earliest possible hit among the alternatives for every room.

**Closure.** Choose witnesses $x_j,y_j$ for the two actual excess paths. The pointwise maximum $z_j$ starts at zero and ends at their common $d$. Since each step is at least −15, so is each step of $z$. It therefore comes from positive integer widths. A common upper width bound is also preserved. Its running maximum is the required envelope. This is closure on the abstract width domain. There is no assumption that a particular dictionary contains these synthetic widths.

**Laws.** Maximum gives the semilattice laws inside each grade. Either bracketing of a triple join exists exactly for three equal grades. The running high of $ab$ in the right part at offset $j$ is

$$
\max(H_a(n_a),\ d_a+H_b(j)).
$$

For common prefix $a$, translation and maximum commute with the right join. For common suffix $b$, the joined left paths have equal $d_a$ and aligned positions, so maximum also commutes on that side. Grades add in $\mathbb N\times\mathbb Z$, which is cancellative. Therefore the grades on a distributed side agree exactly when the original pair of grades agree. This proves definedness in both directions as well. The envelope can combine points from different alternatives. It is not a set of all possible hit positions.

Taking the product with $Q_5$ and $(\mathbb N^k,+,\max,0)$ gives another effect quantale by componentwise laws. This makes a legal algebra of bounds for unconditional sequences. It supplies no theorem that one can route all alternative executions by the earliest hit and retain the worst feasible work.

### Why exit-conditioned observations need more

Consider the feasible pairs {(done, K), (short, I)} and {(done, I), (short, K)}. The exit sets and worst storage effects agree. The short handler requires the links and the done handler does nothing. Only the second set admits a stale demand from live. Forgetting the pairing and multiplying worst maps would also reject the safe first set. This is the same distinction the real caller makes when it handles a decline differently from a late failure.

There is a **numerical** distributivity failure for a tempting routed abstraction. At room zero take $a=[17,15]$ (hit) and $b=[16,16]$ (pass), both with zero counted work. Join by taking hit if either hits and the larger work count. Append a continuation $c$ charging one only after pass. Sequencing a hit skips $c$. Then

$$
(a\sqcup b)c=(\mathrm{hit},0),\qquad
ac\sqcup bc=(\mathrm{hit},1).
$$

All expressions exist. The left expression understates the maximum. This uses the **routed** sequencing rule. With unconditional coordinate addition we would have a distributive product but the wrong execution meaning for a stopped fragment.

### What works when exact alternatives matter

For any monoid of summaries, take finite nonempty sets, union and all pairwise products. The singleton identity is a unit. Associativity follows from the monoid, and pairwise multiplication distributes over union on both sides by membership. Unlike an early projection to independent maxima, a set retains the payload attached to each summary. All pairs presuppose independent choices. Repeated tests of a shared predicate require keeping that predicate or the corresponding state.

The weighted relations in §1 handle that dependency explicitly. Both expansions of a triple sequence quantify over the same two intermediate states and use the associative weight sum. Existential matching distributes over union in either argument. Empty relation and diagonal handle infeasibility and identity respectively. These are total laws on one state universe with control tags. A set of results directly representable by a particular Rust implementation need not be closed under union. Exact sets or relations can be expensive. The mathematical existence of a lawful completion is no reason to enumerate it in the planner.

## 6. Deciding which information matters in the real tour

### Recovery and the amount overwritten

The [packed helper](../../../src/open/out_tail_tour.rs#L1165-L1217) writes the current remainder followed by subsequent pages into a byte view of links. If $m$ codes remain, exactly $2m$ prefix bytes are replaced. With sufficient capacity and successful reads, the coarse effect is $K$ for any positive $m$ and $I$ for zero. [Plain finish](../../../src/open/out_tail_tour.rs#L1973-L1978) repeats locally. The [settled outcome contract](../../../src/open/out_tail_tour.rs#L26-L36) distinguishes an early decline with restored edges from a late retry from retained runs. Demanding the original links on that latter path would be wrong. The five maps alone cannot certify the runs, reconstruction or output contents.

The [archived four plans](../2026-12-29-storage-effects/tour_plan.py) use private u16 or reused u32 and repeat or demand the original. The old checker and the map interpretation agree on three admissions and the rejected reuse with retry. They use a different representation from the current packed-u16 link reuse. With source width 2, destination width $w$ and $k$ later reads out of $m$ evacuated codes, their source-level traffic is $2m+wm+wk$. Same link destruction may carry different widths. For an aligned $b$-byte backup, saving alone adds $2b$ transferred bytes plus $b$ bytes of capacity, restoring adds another $2b$. Recovering the original requires correct origins, save before clobber, restore after the last use of the evacuated version and before demand, and full coverage.

For the aligned prefix family with backup kept intact, saving and restoring the same length is sufficient iff $b\ge wm$, for **all** original values and within capacity. Sufficiency follows byte by byte. For necessity choose distinct old and replacement values at an uncovered byte. The executable checks exercise the existing byte checker, six invalid variants and 1,386 coverage combinations.

Now suppose a hypothetical packed fallback saves $2m_{\rm plain}$ bytes before a settled evacuation. [Replay results](evidence.txt) give the entire nonzero slack distribution.

| Block | Plain | Settled | Backup slack, bytes |
|---:|---:|---:|---:|
| 41 | 128,831 | 128,575 | +512 |
| 165 | 110,841 | 111,094 | **−506** |
| 166 | 54,838 | 54,821 | +34 |
| 301 | 35,471 | 35,215 | +512 |
| 425 | 31,442 | 31,186 | +512 |

The aggregate offers 1,064 surplus bytes, yet the per-block guarantee fails on 165. There the [previous crossing evidence](../2026-12-29-evacuation-census/blocks.tsv) gives raw room 71, displacement +48, leaving 23. At word 3 excess is 27, causing the settled hit 253 codes earlier. All 233 settled suffixes are nonempty. Every one has the same coarse $K$ under link reuse. For the backup question the relevant additional observation is the covered range compared with the actual overwritten range. This is a counterfactual use of recorded lengths. Production makes no such backup.

### Work at a transfer to evacuation

The [recorder](../../../research/distillate/src/tour.rs#L718-L776) reads long-word bounds **before** testing the reservation. On a crossing, evacuation precedes the long copy. For [LONGW](../../../research/distillate/src/tour.rs#L207-L237), write $w=32q+r$, $0\le r<32$, $w>16$. The copy does $q$ pairs of 32-byte records and $z=1+[r\ge16]$ pairs of 16-byte records. The last 16 bytes are always copied and may overlap. With the 8-byte bounds load, the triple (loads, stores, bytes) is

$$
(1+q+z,\ q+z,\ 8+2(32q+16z)).
$$

Consequently loads minus stores independently counts long visits for this recorder. No cache-line or elapsed-time model is involved.

Two **actual slices** were found by matching six-word profiles and total LONG work. Indices below are zero-based block, page and start within page.

| Source | Width sequence | LONG before a hit at word 3 |
|---|---|---|
| 19 / 390 / 118 | 7, 13, 48, 1, 21, 3 | (1, 0, 8) |
| 56 / 288 / 142 | 1, 19, 48, 1, 15, 9 | (4, 2, 80) |

Both have $(n,d)=(6,-3)$, just one record $(20,3)$, no old-link action in direct spelling and the same full LONG triple (7, 5, 208). In the second slice a 19-byte long word has already been copied. In the first, the other long word comes later. Every room from 0 through 19 distinguishes the work payloads at the identical hit. The slices and widths are real. A common incoming room is an intervention on the two **open fragments**, not an assertion about their actual positions at runtime. The replay extracts the slices anew. The counterexample holds even with equal triggering width.

This rules out deriving the stopped-prefix work from $(P,Q_5,\mathrm{total\ work})$. The narrower question of total LONG work over a successful full walk needs no such split. Even then $P$ alone is insufficient. For example [15,17] and [16,16] have identical grade and empty records but different LONG totals. On the reconstructed tours, 65,586 pages have a long word but no positive record.

### Work after the handoff

For [EVAC](../../../research/distillate/src/tour.rs#L574-L617), take lengths $l_i$ in codes for the current remainder and each subsequent page. Let $m=\sum l_i$, $f$ the number of subsequent pages and $g$ the number of later segments. Each separate copy starts a new group of 64-byte records. With $C=\sum_i\lceil l_i/32\rceil$ the triple is

$$
(C+2f+2g,\ C,\ 4m+4f+10g).
$$

Two 2-byte metadata loads per later page and an 8-byte and 2-byte load per later segment explain the extra terms. The current page’s metadata was read under SPELL. Copying 32 codes in one fragment versus two 16-code fragments changes the copy group count from 1 to 2. Losing the page cuts changes the answer even at fixed $m$. Keeping $m,C,f,g$ suffices for these totals. It does not recover physical addresses or dependencies. Merging all fragments into one copy undercounts stores on **every block**, by 3,094 in total.

The [page-tail investigation](../2026-12-29-tour-page-tail/investigation.md) gives the converse case. When the identical lookup rule spans both phases and counts are reported jointly, ownership of a visit by direct spelling or evacuation can disappear. That simplification depends on the observation.

## 7. Independent checks against recorded evidence

The [corpus script](evidence.py) uses the existing pinned reconstruction, page records as an oracle for the geometry, and committed settlement displacements. It computes the annotated hits, folds subsequent pages for EVAC and counts LONG operations from widths. It checks the [previous per-block crossing ledger](../2026-12-29-evacuation-census/blocks.tsv), [cost-map rows](../../../research/cost-map/results/block-costs.tsv) and [distillate footprints](../../../research/distillate/results/footprint-233.tsv) by block ID. This is a new work projection sharing the reconstruction with earlier studies. It is not an independent decoder.

| Across 233 successful Open blocks | Loads | Stores | Bytes | Status |
|---|---:|---:|---:|---|
| Settled EVAC | 340,341 | 257,675 | 32,775,394 | 233/233 recorded triples |
| LONG entire walk | 8,900,204 | 7,192,071 | 384,820,104 | 233/233 recorded triples |
| LONG before EVAC | 6,350,775 | 5,148,311 | 276,445,504 | Derived |
| LONG after EVAC | 2,549,429 | 2,043,760 | 108,374,600 | Derived by subtraction |

All 699 counts and crossing page ordinals agreed. The settled handoff occurred after a long word on 22 blocks and at entry on 211. The archived footprint table validates stage totals. It has no before/after LONG column. The split assumes the same successful full sequence of word visits and the recorder convention above. A clamp, short cycle or different lowering may invalidate that subtraction. We did not compare individual event addresses.

### An additional discrepancy surfaced by the interpretation

The cost map contains **1,707,792** `long_spells`. The recorder identity and the reconstructed widths independently yield **1,708,133**. The 341-visit difference is spread over 30 blocks. I traced it to one control path.

The [cost-count patch](../../../research/cost-map/patch_wt.py#L409-L462) inserts three probes in plain spelling. It covers the direct hit, evacuated fast hit and a chunk checked from entry. In [the plain evacuated loop](../../../src/open/out_tail_tour.rs#L1760-L1851), a chunk can start fast and switch to a nested checked tail immediately after a long word. The nested site calls `long_word(&slots[cw], long)` without the corresponding probe. The triggering long itself is counted.

To predict the gap, start at the **plain** first unread code. Rechunk the packed stream every 256 codes, independent of original page cuts. At chunk entry use the raw length as the boundary. If entry already fails, all long visits in that chunk are covered. Otherwise find the first post-long crossing within the chunk. Count only subsequent widths above 16 in that chunk. There were 35 transfers to the nested loop. This calculation predicts the gap exactly on **233/233 blocks**, including the 203 zeros. [The output](evidence.txt) lists all nonzeros. This comparison tests a specific path explanation against the committed artefacts. It does not establish a build history for the historical binary.

The distinction here is between a logical visit and a visit visible at an instrumented site. An observation should name the sites it covers. It is possible to use the same first-hit mathematics at this second level, with a different boundary and different cuts. A single global count loses the continuation chosen inside a chunk.

## 8. What an interface can safely promise

- **Legality.** For the old-table question on irreversible paths, retain a transformer per feasible exit when different handlers can observe it. For packed restoration, check which byte origins the caller demands and whether the modified extent is covered. For a rebuild, prove the retained run source is available. None of these proves the safety of every unsafe Rust access.
- **Deterministic work.** Record the input population, policy, observation sites, unit and scope together. Compute the suffix once from the guard. Use the actual cut to derive both the overwritten extent and the copy-fragment projection. Retain prefix work at winning records only for clients asking about the split. A streaming run at one known room can accumulate the selected work directly.
- **Bounds.** The envelope gives an earliest possible crossing at a fixed grade. A capacity may use a proved maximum over admissible paths. An average or a sum across blocks does not ensure per-block coverage. Correlated maxima need not be jointly attainable.
- **Prices.** The [planner](../../../research/cost-map/plan.py#L615-L668) uses empirical stage weights, with [release profiles](../../../research/cost-map/README.md) and machine-specific composition effects. A recorder load is not necessarily a retired instruction, DRAM transaction or cache miss. Replacing `long_spells` by logical visits changes a predictor’s input definition. First check the basis used to fit the coefficient and evaluate residuals on held-out measurements. No time correction follows from 341 visits or 3,094 copy groups. No fit, physical benchmark or production change was made.

The [existing Lean logical tour results](../../../research/composition-probes/decoder-algebra/Lanes.lean#L30-L66) concern concatenated readout. The missing refinement for this argument is from physical page slices to that ordered code stream, plus preservation of the first unread index across the handoff. A useful separate lemma would show that the packed destination covers exactly that suffix, with explicit disjointness and caller obligations. The composition proof in §4 could then transport a chosen work interpretation. It does not by itself prove that a logger or compiler implements it. These are mathematical arguments and executable finite checks, with no new Lean proof claimed.

## 9. Reproduction

Use Python 3.10+ with NumPy and assertions enabled from the repository root. [laws.py](laws.py) imports the existing plan, quantale, byte-origin, page and DSTL checks. It uses a temporary synthetic trace for the existing reader. It compares 108,242 decorated queries with direct prefix execution and tests every split in that finite family. It checks 17,576 geometry triples including undefined cases and 3,375 finite-set triples. The proofs above handle unbounded lists. The numerical sample is a regression check.

```sh
j=docs/journal/2026-12-29-tour-observations
python3 -B "$j/laws.py" | diff -u "$j/laws.txt" -
```

For the entire replay use the [pinned corpus](../../../bench/wikidata.json) or the directory of `wNN.bin` files extracted as in the [previous instructions](../2026-12-29-evacuation-census/README.md#reproduce). The replay verifies the reconstructed corpus digest. It uses no downloaded code, network, timing harness or Rust build.

```sh
python3 -B "$j/evidence.py" corpora/wikidata.bz2 | diff -u "$j/evidence.txt" -
```

Both comparisons should give an empty diff. [Finite output](laws.txt) · [Replay output](evidence.txt). The counterexamples and application to this tour are worked arguments here. Gordon supplies the algebraic criteria. No novelty claim is intended.
