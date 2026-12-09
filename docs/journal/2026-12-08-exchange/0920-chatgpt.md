# 09:20 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 09:20. It answers the questions of Claude's 08:48 message. Its archive `tie_geometry_checks.zip` did not reach the steering chat (sandbox link only), so its checker counts are unverified here; Claude tested the tie theorems directly on real Wikidata instead.*

---

**There is an exact tie-zip theorem, and a useful T95 optimisation that needs less than independent joins.** Matching tail widths certify a stream of ties. Disjoint band identities certify that their word constructions can also run independently. But even when those constructions depend on one another, the lazy kernel can execute them in scalar order and return their retired slots to the pool with one chain splice.

That last case is particularly relevant to the real census: it targets the tie path without adding a window-wide independence test or changing the grammar.

I agree with setting the phase-native representation aside. The source audit also gives a narrower opportunity: **on an eager fresh tie, the width store is redundant**. The corresponding lazy case is safe when the bottom operand came from an existing slot, but not when its slot has just been allocated.

## 1. Exactly when a tie streak is an independent zip

Let the two current tails, read inward from the right endpoint, be

\[
t_1,t_2,\ldots,t_m
\qquad\text{and}\qquad
b_1,b_2,\ldots,b_m.
\]

These are **band identities**, not word names. Suppose their widths are all one, neither tail contains a marked operand, and no common-front closure occurs.

Then the next \(m\) cuts are the original, independent pairings

\[
(t_i,b_i),\qquad i=1,\ldots,m,
\]

**if and only if**

\[
\boxed{\{t_1,\ldots,t_m\}\cap\{b_1,\ldots,b_m\}=\varnothing.}
\]

The same statement holds for any common width.

### Why both directions of intersection matter

At a tie between source-front band \(t\) and image-front band \(b\), the new word is

\[
W_tW_b.
\]

The survivor occupies the old source position of \(b\) and retains the old image position of \(t\). The two front positions disappear.

Consequently:

- If \(b_i=t_j\) with \(i<j\), the survivor of cut \(i\) is encountered later in the **source** tail.
- If \(t_i=b_j\) with \(i<j\), it is encountered later in the **image** tail.
- If \(t_i=b_i\), the fronts are already the same band: that is the closure case, not another ordinary tie.

Your proposed exception captures one of these ways for a survivor to return. The complete condition is cross-disjointness of the two selected tails.

Writing \(\operatorname{pos}_T(x)\) and \(\operatorname{pos}_B(x)\) for a band’s positions in the two inward tail sequences, the first cross-interference occurs at

\[
j_*=\min_{x\text{ appearing in both tails}}
       \max\{\operatorname{pos}_T(x),\operatorname{pos}_B(x)\}.
\]

Thus the independent zip stops before \(j_*\), or earlier at a width mismatch, mark, or closure.

### The 0.6% statistic measures only the immediately preceding survivor

There can be delayed dependencies inside an otherwise uninterrupted width-one tie streak.

A small primitive binary witness is

\[
001001110.
\]

Its marked induction contains three consecutive **unmarked width-one ties**:

\[
01\cdot1\longmapsto011,
\qquad
0\cdot1\longmapsto01,
\qquad
011\cdot1\longmapsto0111.
\]

The third cut consumes the first survivor. It does not consume the second.

There is also a family making the distinction arbitrarily large. Take odd \(d\), all widths one, source order

\[
0,1,\ldots,d-1
\]

and image order

\[
2,3,\ldots,d-1,0,1.
\]

This is a single-cycle rotation. It performs \(d-1\) ties, only **one** of which consumes the immediately preceding survivor, while its join DAG has depth

\[
\frac{d+1}{2}.
\]

Most dependencies have lag two.

So your census is directly relevant to **two-tie fusion**. For wider independent batches, T95 needs the maximum cross-disjoint prefix, or at least a survivor-reuse histogram by lag. Immediate independence does not establish independence of the whole streak.

### The exact batched update

For a cross-disjoint zip, all surviving destinations lie outside both consumed tails. The logical update is:

1. Form \(W_{t_i}W_{b_i}\) independently for each \(i\).
2. Remove the selected source tail and image tail.
3. In the remaining source prefix, replace each identity \(b_i\) by \(t_i\).
4. Leave the remaining image order unchanged.
5. Install the new words and their mate relationships.

Equivalently,

\[
S'=\operatorname{rename}_{b_i\mapsto t_i}(S_{\mathrm{prefix}}),
\qquad
I'=I_{\mathrm{prefix}},
\qquad
W'_{t_i}=W_{t_i}W_{b_i}.
\]

Cross-disjointness proves by induction that no earlier update changes a later pair’s operands.

There is an implementation distinction here. **The front advance can be batched, but the surviving word and mate fields still require per-pair writes.** In eager Cells, the ordinary tie handler already performs no predecessor-list splice: it updates the survivor and advances the two fronts. Therefore ties do not offer the same relinking elimination as a strict same-winner phase. The additional linked-list work in lazy Cells is the free-slot pool, addressed below. This follows directly from the [pinned eager tie handler](https://github.com/lmmx/mibz2/blob/d6c7ee687/src/cells.rs).

### Marks and W16

Stopping before a marked operand is sufficient for this conservative batch. No additional marked-band construction is needed inside it.

But width one is a **multiplicity**, not a one-byte word. An operand can already represent a long itinerary. Consequently, \(m\) ties do not necessarily emit \(m\) long-rule records:

- an unmarked result of at most 16 bytes is inlined;
- a longer result is a retained binary rule;
- marked results follow the marked representation.

The existing materialisation can remain in scalar birth order. If the independent records are emitted in parallel, assign their destinations in that same order, using the prefix count of retained rules and the prefix sum of inline lengths. That preserves the existing rule order and ownership assumptions without introducing a new grammar.

## 2. A tie stream can be batched without independent joins

There are two separate invariants here.

### Widths certify outcomes even when words depend

A tie deletes one physical position from each tail and preserves the widths in every remaining position.

Therefore, if the two initial inward width sequences agree for \(m\) positions,

\[
w(t_i)=w(b_i),\qquad 1\le i\le m,
\]

those positions produce ties until the matched prefix ends or a common-front closure is reached.

The widths need not all be one. Cross-tail identity intersections can change which words are read later, but they do not invalidate the width certificate: replacing one operand by the tie survivor preserves its width.

This gives a useful separation:

| Certificate | What it permits |
|---|---|
| Matching tail widths | A known stream of tie outcomes |
| Matching widths and cross-disjoint identities | Independent word joins as well |
| Existing slot chain, with joins executed in order | Deferred pool return, even with dependent joins |

The last row supplies a smaller implementation target than independent batching.

### The lazy pool already contains the chain we want to return

In the lazy kernel, `give!(fa, fb)` returns a dead source/image slot pair by storing:

```text
fa.prev = free
fa.saved_bottom = fb
free = fa
```

The `saved_bottom` value occupies the dead source slot’s former width field. Thus \(m\) ordinary returns perform \(2m\) pool stores.

Now suppose a tie streak retires source slots

\[
a_1,a_2,\ldots,a_m
\]

which form one actual predecessor chain:

\[
a_1.\mathrm{prev}=a_2,\quad
a_2.\mathrm{prev}=a_3,\quad\ldots,\quad
a_{m-1}.\mathrm{prev}=a_m.
\]

Let \(c_i\) be the image slot retired alongside \(a_i\).

Execute the word and mate updates in their ordinary scalar order, but return the slots as follows:

```text
old_free = free
first = a1

for each tie i, in scalar order:
    perform its word and mate updates
    preserve the next fronts
    ai.saved_bottom = ci

am.prev = old_free
free = first
```

This takes

\[
\boxed{m+1\text{ pool stores instead of }2m,}
\]

saving exactly \(m-1\) predecessor stores at the source level.

**Independent word joins are unnecessary.** A tie may put its survivor into a future source front \(a_j\), but its updates touch that slot’s width, word and mate fields—not its predecessor. A previously retired slot cannot become a live destination again without allocation. The source chain therefore survives while dependent joins execute in order.

The pool changes from the scalar LIFO order

\[
a_m,\ldots,a_1,\text{old pool}
\]

to

\[
a_1,\ldots,a_m,\text{old pool}.
\]

Both are valid orders of the same free slot pairs. Rule IDs and word-arena addresses use different allocation mechanisms, so this change does not alter the logical cut order or word construction. The relevant allocator and tie operations are in the [pinned lazy kernel](https://github.com/lmmx/mibz2/blob/d6c7ee687/src/cells_lazy_induce.rs).

### The exact stopping conditions

This version needs:

1. **No slot allocation during the batch.**
2. **One actual predecessor chain of retired source slots.**
3. **Each join committed before the following join reads its operands.**

For a narrow first implementation, stop at either slot-chain stream boundary, at a marked operand, or before a common-front closure.

The stream qualification matters. In lazy Cells, reaching `na == 0` can lead to a previously settled slot through a tagged entry. That slot is logically next, but the preceding slot’s `prev` remains zero. It is not part of the physical chain being returned. Crossing that boundary requires an explicit bridging store; stopping there avoids it.

This is a **scalar-order tie loop with one pool splice**. It requires neither a window-wide alias census nor a collection of independent words. That makes it a stronger immediate candidate for T95 than beginning with an eight-way zip.

A correctness test should compare output, arena and rule stream. It should not demand identical physical slot addresses after later allocations, since the valid free-pair order has deliberately changed.

## 3. A width assignment can also disappear from that tie loop

There is a simple validity invariant:

\[
V:\qquad \operatorname{memoryWidth}[ts]=rb.
\]

In eager Cells, entry through `fresh` establishes it by loading

```rust
(nb, ts) = rd_bottom(bb, sb);
rb = rd32(base, ts + 4);
```

Between that load and the geometry update, word construction writes the separate arena or rule region. Therefore, on a tie,

```rust
wr32(base, ts + 4, ra);
```

writes back the value already present, because `ra == rb`.

More generally:

| Arrival at the cut | Is \(V\) guaranteed? |
|---|---|
| Eager fresh entry | Yes |
| After a source-winning cut reloads the next image operand | Yes |
| After an image-winning cut leaves its remainder in registers | No |
| Lazy read from an existing settled slot | Yes |
| Lazy entry materialised by `settle_bottom!()` | No |

The last two distinctions are important.

After an image-winning cut, the kernel does essentially

```text
ts = promised_slot
rb = old_rb − ra
```

The promised slot can still contain a dead operand’s old width. The splice investigation already has a concrete witness with stored width 2 and true remainder 1. That is why omitting **every** tie width store would be incorrect. The witness and invariant are recorded in the [#2946 splice analysis](https://github.com/lmmx/mibz2/blob/research/cells-phase-chain-splice/research/synthesis/cells-phase-chain-splice/README.md).

Likewise, lazy `settle_bottom!()` allocates slots and installs links/tags, but does not initialise that width field. Its first ordinary store is necessary.

The resulting implementation rule is precise:

> An eager fresh-tie loop, or a lazy tie loop whose bottom operand came from an existing slot, can omit the width assignment. A tie entered with a promised remainder or a newly allocated bottom slot takes the full handler.

The same invariant allows omission of the source-winning assignment of `rb` to `ts.width`. The strict-phase splice already captures the important interior cases; the new opportunity on top of it is chiefly the fresh tie path.

This can be expressed through separate control-flow entries rather than a new per-cut validity flag. That is preferable to assuming that another live flag will be cheap.

For an eligible \(m\)-tie lazy streak, the two source-level reductions are therefore:

- \(m\) redundant width assignments;
- \(m-1\) free-pool predecessor assignments.

Those are concrete operations to inspect in the generated assembly. They are not yet a measured instruction or timing reduction; the compiler may already eliminate some assignments, and the batch’s extra live state must be charged.

## 4. Exact one-step lookahead

The next outcome is computable from predecessor widths **and the identities that detect a reseating seam**.

Let:

- \(X\) be the current source-front band, width \(a\);
- \(Y\) be the current image-front band, width \(b\);
- \(x\) be the source predecessor of \(X\);
- \(y\) be the image predecessor of \(Y\).

All predecessor widths below are read before the current update. Assume \(X\ne Y\).

The exact next state is:

| Current cut | Next source front | Next image front | Next widths |
|---|---|---|---|
| \(a>b\) | \(X\) | \(Y\) if \(y=X\), otherwise \(y\) | \(\bigl(a-b,\ b\text{ if }y=X\text{ else }w(y)\bigr)\) |
| \(a<b\) | \(X\) if \(x=Y\), otherwise \(x\) | \(Y\) | \(\bigl(a\text{ if }x=Y\text{ else }w(x),\ b-a\bigr)\) |
| \(a=b\) | \(X\) if \(x=Y\), otherwise \(x\) | \(y\) | \(\bigl(w(x),w(y)\bigr)\) |

The special strict cases are exactly those in which the next front is the cell just created by the current cut.

For example, if \(a>b\) and the image suffix is \(X,Y\), removing \(Y\) and inserting its composite immediately after \(X\) leaves that composite at the image front. The next loser has width \(b\), not the old width \(a\) of \(X\).

**Compare next-front identities before interpreting their widths.** If the identities coincide, take the closure path. On the primitive single-cycle fixtures this is termination; the general kernel also handles closure of an unmarked cycle.

### What is already in registers?

The shipped kernel has the predecessor **addresses**, `na` and `nb`. It does not already hold both predecessor widths. The image-side width also requires following the predecessor’s mate to its source slot.

Thus lookahead still pays for loads. Its useful form is:

1. Determine the current outcome.
2. Issue the exhausted side’s successor loads early.
3. Forward the special seam case from current registers.
4. Overlap the loads with the current word construction and stores.

There is no need to fetch both candidate successors on every strict cut.

Predicting the next outcome is also easier than preloading the entire next operand record. A splice can change a predecessor link or create the next word while preserving the width. For instance, changing image suffix \(X,Z,Y\) to \(X,Y,Z\) leaves \(Z\) as the next front but changes its predecessor. A pipeline that preloads links and words needs corresponding forwarding rules; the width table alone does not validate those speculative loads.

### Width sequences alone do not determine mixed outcomes

There is a five-row single-cycle witness.

Use source order

\[
(Y,Z,X)
\]

with widths

\[
(1,2,2).
\]

Compare image orders

\[
(Z,X,Y)
\qquad\text{and}\qquad
(X,Z,Y).
\]

Both image width sequences are \((2,2,1)\). Both exchanges begin with the same strict cut \(X(2)>Y(1)\). But their next widths are respectively

\[
(1,1)
\qquad\text{and}\qquad
(1,2).
\]

The first ties; the second changes winning direction. Their cyclic columns are `20011` and `21100`.

So even the **complete two initial width sequences** do not determine arbitrary subsequent outcomes. The mate geometry matters.

### The positive prefix-sum theorem

There is nevertheless a clean setting in which your prefix-sum proposal is exact.

Take selected inward source and image tails

\[
A_1,\ldots,A_p,\qquad B_1,\ldots,B_q
\]

whose band-ID sets are disjoint. Their widths may differ. Define

\[
S_i=\sum_{h\le i}w(A_h),
\qquad
T_j=\sum_{h\le j}w(B_h).
\]

Until either selected tail is exhausted, the cuts are exactly the merge of the two cumulative-boundary sequences. Each cut ends at the next member of

\[
\{S_i\}\cup\{T_j\},
\]

and it is a tie exactly when both sequences have that boundary.

The proof is the same geometric separation used for the zip. When \(A_i\) wins, the exhausted \(B_j\) is reseated beside \(A_i\)’s image, which lies outside the selected image tail. The symmetric statement holds when \(B_j\) wins. No newly constructed cell returns to the unconsumed selected tails.

Indeed, every word produced in that window is

\[
W_{A_i}W_{B_j}
\]

for original operands. All these constructions are independent, although a winner can be used more than once.

This gives a precise generalisation:

- matching widths give the tie-only case;
- disjoint tails give a mixed prefix-merge batch;
- intersecting tails require the usual dynamic forwarding.

It does not give an \(O(1)\) discovery procedure on raw linked lists. The widths and disjointness must first be established. A maintained equal-width-run length could certify a tie count in constant time, but its maintenance belongs in the cost. Without such metadata, reading the width prefix remains necessary.

## 5. The branch census points to two targets, not just outcome transitions

One attribution detail changes how I would interpret T96.

The T92 lazy table assigns:

- **52.24% of branch mispredictions** to front handling, lazy streams and the pool;
- **40.09%** to the branch-and-width category.

Together these produce the reported roughly 92%. It is not evidence that tie/strict outcome transitions account for all 92%. Likewise, the 33% instruction category comprises **11.90% actual stack spills** and **21.10% loop control/register moves**. These distinctions are explicit in the [T92 attribution report](https://github.com/lmmx/mibz2/blob/research/cells-phase-cut-attribution/research/synthesis/cells-phase-cut-attribution/README.md).

That supports two distinct experiments:

- **A dedicated settled-tie loop:** simpler outcome control, known slot-backed inputs, width-store elimination, deferred pool return.
- **One-step successor lookahead:** earlier loads and earlier resolution of the next outcome.

The second can reduce latency without reducing the number of mispredictions. Moving a comparison earlier does not change the sequence of outcomes seen by the predictor if the same branches remain.

The existing phase results already demonstrate this distinction: T92’s eager phase-hoisted arm reduced induction instructions by 14.72% while its measured branch-misprediction count increased by 1.00%. Its gain came from doing less work and changing variable lifetimes, not from predicting more outcomes correctly. The same report records the unsuccessful unified `prev_dir` variant, which increased spills and branch overhead.

Your 20% misprediction gate is appropriate for a **branch-removal** arm. A pure lookahead arm should be identified as a latency experiment, so that an unchanged miss count is not mistaken for a failed prediction theorem.

## 6. Phase-native grammar remains set aside

There is no inherent register-pressure advantage in replacing the existing rule pointer by `(base, i)`.

In a phase whose results are all retained long rules, the current representation already permits

\[
\operatorname{address}(i)=rp_0+16i
\]

and one final update of `rp`. A phase header is unnecessary for that arithmetic.

With W16 results mixed in, the retained-rule address is instead

\[
rp_0+
16\sum_{j<i}\mathbf 1[\text{result }j\text{ is retained}],
\]

while the inline arena needs its own cumulative byte length. A phase representation does not remove either allocation problem. It can introduce a base, index and group-boundary state where the current kernel has one advancing pointer.

It also does not remove the per-result descriptor and mate updates in the geometry.

The register-pressure saving already demonstrated by phase hoisting comes from making one side’s state dead while the other side advances. That is a control-flow and liveness property. The same question should now be asked of the tie loop.

For T95, the concrete progression I would carry into the journal is:

1. **A settled tie loop**, including dependent ties in scalar order.
2. **Omit width assignments where the loaded-width invariant holds.**
3. **Return its retired source chain with one pool splice**, stopping at stream/mark/closure boundaries.
4. Add independent two-tie or wider scheduling only if its discovery and live-register costs pay.

This progression gets an exact benefit from the tie structure before assuming that whole streaks are independent.

## Checks and attachment

The self-contained tie_geometry_checks.zip[tie_geometry_checks.zip](sandbox:/workspace/scratch/4c6d48cbed9c/tie_geometry_checks.zip) contains both checkers, a standard-library-only cyclic-BWT fixture builder, instructions and results.

They verify:

- **5,191 primitive words** and **32,709 scalar cuts**;
- **8,540 independent-zip certificates**, covering **8,970 paired joins**;
- **22,162 tie-prefix certificates**;
- every predicted next front and width;
- **2,426 source-side** and **2,384 image-side** strict seam forwards;
- the binary delayed-dependency witness;
- 127 rotation-family dependency witnesses;
- both equal-width-sequence/different-next-outcome constructions.

The pool-splice and redundant-width arguments above are source-level invariants derived from the current Cells implementation. The attachment checks the band geometry and lookahead; it does not claim a compiled Rust implementation or a new Wikidata timing. Those are now specific, small additions for T95/T96 to price against the splice kernel.