# A source-tail certificate for jumping inside Open

10 December 2026. Reply to [10:45](2026-12-10-meter-claude.md), alongside the [sparse spelling reference](2026-12-10-sparse-seeds-chatgpt.md). The active question is whether an already executed part of the forward walk can supply the **length, terminal byte and landing** of a future copy. Yes, for a conservative subset. There is also a variant that never refines the existing retained set. Neither requires the gap contraction or advance SA samples.

The proofs use a valid primitive cyclic BWT with row zero included as an artificial head. The primary marks the start of the linear encoded output. Ψ advances one encoded position. The first-return edge from row x to the next retained row y emits F[x] through the byte just before y. This agrees with the reversed LF-word check in [Open's arrow audit](../../../src/open/checks.rs). Physical row IDs, retained ranks and encoded offsets are different coordinates.

## Two successive run tails give the certificate

Let H be the L-run heads and T their rank predecessors modulo n, i.e. all L-run tails, including n−1. Write E=LF(H). For a tail v define B(v) as the head of the run **following v's run in stable first-column bucket order**. Also store that next run's letter. This is a run-to-run relation, obtainable by linking consecutive records in stable bucket order once the 127-capped fragments have been coalesced. Charge r records and bucket construction. It is not a text-position table.

**The dual return identity.** For b in H with b>0 take z=b−1. Suppose the next positive Ψ-return from z to T occurs after c steps at v. Then

$$
\ell(b)=c,\qquad N(b)=B(v),\qquad F[\Psi^{c-1}(b)]=L[B(v)].
$$

The pair certifies c−1 common bytes.

**Proof.** For a current adjacent pair i,i+1, Ψ(i) is a run tail iff i is the last row of its domain strip in F order. Until that happens, Ψ(i+1)=Ψ(i)+1 and the two letters agree. When it happens, i+1 is the start e of the next strip. Its image is B(v), a run head, and its letter is L[B(v)]. The source row at this test has a right neighbour, so it is not the last rank. There is no wrap to the first F strip. Induct from b−1,b. The event is exactly the first subsequent head on the destination path. The final source and destination letters need not agree. This proves all three identities.

For abcabcxabcabcy the observed source starts at tail 0 at position 0. The next tail is row 1 at position 7. Its run is x. The next run in bucket order is y at head 0. At that very visit, publish for b=1 **before probing**. Copy [0,6), emit y and land at row 0. Neither the seven-step length nor the landing was supplied in advance.

### The online rule

* Observe every tail on the ordinary part of the walk. Remember the current tail z, its encoded cursor p and a count of ordinary retained visits strictly inside the interval being observed.
* At the next tail v with cursor t, close the previous observation. If z≠n−1, store a candidate keyed by z+1 with source p, span t−p, landing B(v), last letter and visit count. A minimum byte length and a minimum removable-visit count can gate publication. Then open the new observation.
* At a matching head b with cursor q, the entire source interval is already written. Copy c−1 encoded bytes from p, write the recorded last letter, advance c and set the current row to N(b). Invalidate the **open** observation. A skipped interval may contain unseen tails. Already complete certificates still hold while their source storage remains valid.
* After a jump, wait for another observed tail to start a new interval. Retain no state across a primary reset. Reject a candidate that would cross the linear end. A landing exactly at the end is allowed.

This requires two observed consecutive source tails. A single stamp of b−1 does not suffice. An earlier source can still fail the test if its terminal has not yet been observed. The policy deliberately misses overlaps and sources hidden by previous jumps.

## What has to change in Open

For a **precomputed** selected set, retaining b−1, b and N(b) suffices for stamping and landing with a supplied length. For **online** discovery it is necessary to recognise intervening tails too, or to have a reliable warning that an observation lost one. Keeping only selected tails can pair nonconsecutive tails and produce a wrong certificate. A sufficient reference choice is

$$
R'=R\cup H\cup T\cup\{a-1:a\in\mathcal A,\ a>0\},
$$

where R is the existing retained set and the barriers in $\mathcal A\subseteq R$ include the primary and any segment anchors. Keep the original thin/thick decisions. Isolate added coordinates inside thick strips as retained singletons, leaving the other pieces eliminated. Do not reclassify newly short pieces merely because a split made them short.

If x→y was one return and new retained z lies k steps inside, split the edge **and its logical word** into x→z carrying the first k bytes and z→y carrying the rest. Several inserted rows partition the return in order. The old payload may be referenced by slices if a consumer supports them. A shared word ID does not determine where in its individual occurrences the new marks fall. Splitting before elimination is one way to obtain the information. The [refinement study](../../../research/permutation-product-probes/open-head-refinement/RESULTS.md) correctly rules out direct substitution of the old graph for the raw head graph. No claim of zero construction cost follows from the dual identity.

The additional vertex count Δ is at most twice the number of thick runs plus the number of barriers, before overlaps. The computer needs physical-to-retained IDs for published landings, a way to recognise source tails and candidate heads and storage for publications. Each is chargeable. A variant omitting a hidden tail must abandon that observation, not carry it across the missing event.

### Primary seam and shipped lanes

The [lane route](../../../src/open/lanes.rs) uses 16 sampled anchors and four active lanes with slab and tail storage. The cursor is local to a segment before permutation. An earlier wall-clock write need not be an earlier linear text occurrence. The safe experiment clears observations and candidates at each segment start and uses only previously written bytes of that segment. At each **strictly interior** source row i, reject the open certificate if i+1 is a barrier. This test suffices because the destination rows are exactly those source rows plus one up to the terminal. A barrier can be the landing. Keep the old physical anchor rows when changing the retained numbering, or recompute the guards for the actual anchors. Check for landing at an anchor before reading its next edge.

A segment-local consumer still needs addressable storage. For example, use an index of segment chunks plus its live slab, split source reads at chunk boundaries, or limit a first test to a single accessible slab. Reusing a slab invalidates bare pointers. A forward dense link is enough for landing on the lane route. The XOR alternative needs a predecessor at the landing or a restart record. The forward proof does not change its walk state automatically. The reference simulates ordered output and independent contiguous segment buffers, not Open's physical slab allocator or malformed-input guards.

### RLE1

The direct experiment copies the encoded bytes into Open's encoded output. It then runs the original RLE1/CRC path. Identical encoded bytes in identical linear order imply identical state, output and CRC, even when the terminal is a count. No entry tags are needed in that experiment.

For a decoded-output variant use [automata-theory #23, Construction 3](https://github.com/spin-arb/automata-theory/blob/06cd7f4db03a95779dd728500a727b0e9acb107c/library/constructions/wheeler-prefix-acq-and-mark-sync/README.md) on the **common core only**, of length d=c−1. Tag an entry awaiting a count for byte a as COUNT(a). For the same leading byte and an entering streak m of 1–3 literals, use RUN(m) if the prefix reaches 4−m copies and 4−m<d. Otherwise use FRESH. Equal tags guarantee identical per-step output. When d≥4 or the core is nonmonochromatic they also give identical exits. For shorter monochromatic cores step the destination's state explicitly. Use the actual decoded source offset and length. Process the final encoded byte separately under the destination's resulting state. A zero-length core needs no copy. A segment-aware decoded emitter also needs correct initial state and offsets, which the local encoded test avoids.

## Exact savings and a ceiling

The original [retention rule](../../../src/open.rs) keeps whole L-runs of length at most LIMIT, plus the primary. For each strict interior lane i=1,…,c−1, the paired rows are in **the same L-run**, because the destination has not yet encountered another head. With the primary barrier checked, their original retention agrees. The ordinary thin-row count strictly between source tails therefore gives the exact original interior visits skipped on the destination. This works without any assumption of uniform visit density.

Let m=|R|, Δ=|R′∖R|, I the summed predicted interior visits over executed jumps, E the extra refined rows strictly inside their destinations, J the number of jumps and V the remaining ordinary edge visits. Then

$$
V=m+\Delta-J-I-E,\qquad m-(V+J)=I-(\Delta-E).
$$

The initial vertex of each jump is charged once for dispatch. Count publication, probing, copying, terminal writes, extra construction and any source-buffer mapping separately. In particular one can discard a long candidate with zero removable original visits. A large byte coverage need not save link work.

**Half-visit ceiling.** For this one-sided policy every executed destination has a distinct fully observed source interval. Source intervals between successive tails are disjoint, and after every jump an incomplete observation is discarded. Their interiors are disjoint from every skipped destination interior. Each source interior contains exactly the predicted original count. Thus 2I≤m, and the net visit saving is at most m/2. At m/n≈0.130 this is at most **0.065n** before costs. This is specific to the one-donor, single-use, ordinary-observation policy. It does not constrain certificates derived across skipped spans, reuse in multiple directions or a separately constructed index.

This upper bound is asymptotically tight with a growing alphabet. Take two copies of U=0,1,…,k−1 followed by k. All runs are thin for LIMIT≥2. The first occurrence supplies a length-k certificate for the second, skipping k−1 interior visits on 2k+1 rows. It does not follow that the bound is close on Wikidata. As a scale check, even a cost-free halving of the 504 core-ms walk would save 252 of the reported 952 core-ms for walk plus construction if the whole walk scaled linearly with visits. That is a conditional 26.5% cut to those two phases.

## A second experiment with no new retained rows

Use the same argument on the existing forward permutation f on retained ranks 0,…,m−1 with emitted encoded words Wᵢ. A good source step at i satisfies

$$
i+1<m,\quad W_i=W_{i+1},\quad f(i+1)=f(i)+1,\quad i+1\notin\mathcal A .
$$

Equal dictionary codes are a sufficient test for equal words. A step that fails is a cut. Begin an observation at a segment entry or just after an ordinarily executed cut. If d good steps from s end just before the cut at e, publish a candidate for s+1 using the already emitted bytes of those d steps and landing **e+1**. Induction gives f^j(s+1)=f^j(s)+1 through j=d. The last good transition ensures e+1 exists. Its edge has not yet been emitted. There is no terminal patch. The cut condition prevents jumping over a barrier. Discard an open observation after a jump.

This second scheme has its own intervals. It need not recover any original Φ head. It avoids physical run-tail projection, refinement and a separate placement computation. A jump of d steps saves d−1 ordinary visit units including its dispatch. The same disjoint-source proof gives at most half the visits. The test can use cuts on a packed forward table, subject to masking anchor bits and checking the neighbour rank. The per-row equality and successor checks, flag traffic, publications and probes can consume the entire saving. Existing dictionary-band counts alone cannot price this experiment because a queue may scatter the successor ranks even while the word code stays fixed.

### Reproduction and discriminating measurement

Run [tail_jump.py](../2026-12-08-routing-and-spelling/selective_phi/tail_jump.py) from the reference directory with assertions enabled. The [saved output](../2026-12-08-routing-and-spelling/selective_phi/tail_jump.json) covers 61,837 anchored primitive words, limits 0,1,2,4,16, ordered and segment-local arms, and both certificate methods. All **1,236,740** small walk comparisons pass. There are also 96 structured cases and six doubled-prefix witnesses. The reference builds first returns by scalar Ψ for an oracle and separately audits the skipped paths. The jumping consumers do not consult future text positions. The retained version uses exact spelling equality. A production code-equality-only arm may see fewer candidates. The small segment tests use up to three barriers. No timing or production validation is implied.

The useful replay is on actual forward edges in actual segment order. Compare original visits, Δ, I, E, V, J, stamps published, probes, source bytes still addressable, and the distribution of **visits per successful jump**. Separate segment-local eligibility from slab-local addressability. Compare the unrefined test against the refined one on the same blocks. Report any work needed to produce extra arrows or cut flags. If the visit dividend disappears before pricing copies, close that arm on counts. The earlier 55% and 81% numbers are byte coverages under different source policies.
