# Inducing directly onto a sparse trigram interval

1 December 2026. Maintainer-requested preservation of the preceding mathematical and engineering discussion, as a research synthesis following the sparse return-band results and the relational permutation atlas proposal. This is a proposed construction, not a measured decoder speedup or a new research claim. The response is reproduced below without editorial revision; mathematical delimiters are adapted for GitHub Markdown, and one transient citation whose source could not be recovered is omitted. The surrounding repository links remain intact.

---

**Yes. There is an exact induction algorithm here, and it can use the repository’s existing elimination machinery.** The useful connection is more specific than “try induction on the trigram interval”:

> **Include the selected anchors’ transitions inside the interval-induction problem itself. Then read out the resulting return map directly, with its complete words.**

That removes the need to discover those returns by tracing individual anchors. It also removes the need to construct the current Open retained-row table before obtaining the trigram product.

I can establish four substantive things:

- The most frequent trigram interval can be selected in **$O(r+\sigma)$** time from the BWT runs.
- The proposed induction starts with **at most $r+6$ interval records**, and its live interval count never increases.
- It produces **exactly the same return destinations and words** as the sparse-trigram reference construction.
- Expanding every final interval’s word once requires **at most $n$ bytes of spelling**, even before deduplication.

Here $n$ is the block length, $r$ the number of maximal BWT runs, and $\sigma\le256$ the number of occupied byte values.

The remaining performance question is specific: **how many induction operations and grammar rules this construction creates, and whether their cost is outweighed by the construction work removed and the smaller residual traversal.**

## 1. What comes from the repo, and what is being connected here?

The general induction idea is already in the repo. The November 18 proof allows **any nonempty retained set containing the marked row**. It proves an auxiliary interval-exchange construction, endpoint elimination, and the resulting return words. Thin runs are the current implementation’s choice of retained set, rather than a mathematical requirement. [Existing induction proof](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-18-open-return/proof.md)

The newer research supplies a different retained set: all occurrences of a selected trigram, which occupy one contiguous BWT interval, plus the marked row. Synthesis 56 already points toward constructing this product directly in interval space. [Sparse-interval results](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-11-30-return-band-sparse-limits.md) · [Synthesis 56](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-11-30-synthesise-56.md)

The specific derivation below connects those results: a cheap selector, a modified auxiliary exchange that absorbs the retained transitions, and a readout that produces the required forward return map.

The broader connection between interval induction and return-word coding is also established mathematics. Our finite construction can be justified directly, including periodic and multiple-cycle cases.

One correction to my earlier framing: **the trigram product has demonstrated reductions in visits and representation size; its consumer speed has not yet been measured.** We can prove that induction preserves those structural advantages. We cannot transfer a timing result from another product merely because the visit counts are similar.

## 2. Define the exact object we want

Let

$$
q=\mathrm{LF},\qquad p=q^{-1}=\mathrm{FL}.
$$

The LF arrow leaving row $x$ carries byte $L[x]$. For forward decoding, define

$$
F[x]=L[p(x)].
$$

For a trigram $w$, its occurrence interval is

$$
I(w)=
\left\{
x:
F[x]\,F[p(x)]\,F[p^2(x)]=w
\right\}.
$$

Choose

$$
A=I(w)\cup\{o\},
$$

where $o$ is `orig_ptr`. Let $m=|A|$.

For every anchor $x\in A$, define its positive first-return time

$$
\tau_A(x)=\min\{t\ge1:p^t(x)\in A\}.
$$

The desired result is

$$
R_A(x)=p^{\tau_A(x)}(x)
$$

and the complete forward word

$$
W_A(x)=
F[x]F[p(x)]\cdots F[p^{\tau_A(x)-1}(x)].
$$

A return band groups consecutive anchors for which both $W_A(x)$ and $R_A(x)-x$ are constant.

**The constructor’s job is to compute this labelled map.** Its correctness is independent of whether the consumer later uses bands, direct edges, or further induction.

Also, “trigram” specifies the anchor set. It does **not** mean replacing FL by $\mathrm{FL}^3$. Overlapping occurrences such as `aaa` or `aba` can produce returns after one or two steps. The marked row can also interrupt an ordinary trigram-to-trigram return. The first-return definition handles both cases exactly.

## 3. Selecting the trigram does not require a row walk

This is an important part of making the proposal concrete. The current diagnostic builds full `fl`, `lf`, and `f_byte` arrays, then examines each row’s two- and three-byte itinerary. We can replace that selector with a run-level construction. [Current reference selector](https://github.com/lmmx/mibz2/blob/master/research/permutation-product-probes/return-bands-sparse-limits/src/main.rs)

Define

$$
C[c]=|\{j:L[j]<c\}|,
\qquad
\operatorname{rank}_c(t)=|\{j<t:L[j]=c\}|.
$$

If the interval for word $v$ is $I(v)=[l,h)$, then

$$
\boxed{
I(cv)=
[C[c]+\operatorname{rank}_c(l),
 C[c]+\operatorname{rank}_c(h))
}
$$

when that interval is nonempty.

**Why:** take a row $y\in I(v)$ with $L[y]=c$. Its predecessor rotation $x=\mathrm{LF}(y)$ begins with $c$, and $\mathrm{FL}(x)=y$. Hence the forward word at $x$ begins $cv$. Stable matching maps precisely those $c$-rows to the interval above.

### Enumerate all extensions with a merged scan

The nonempty length-$k$ word intervals partition $[0,n)$. Suppose there are $p_k$ such intervals.

Merge their boundaries with the boundaries of the $r$ BWT runs. This produces at most

$$
r+p_k-1
$$

intersection fragments.

Within each word interval, accumulate the widths of the bytes encountered. Each encountered byte produces one backward extension. A 256-entry working array and a list of touched bytes suffice; there is no alphabet-wide scan for every interval.

Group the outputs by prepended byte, preserving the previous interval order within each group. This puts the new intervals into BWT order without comparison sorting.

Consequently,

$$
p_{k+1}\le r+p_k-1.
$$

Starting with the $\sigma$ nonempty byte buckets,

$$
p_2\le \sigma+r-1,
\qquad
p_3\le \sigma+2(r-1).
$$

The two extension passes inspect at most

$$
\boxed{3r+2\sigma-3}
$$

run/interval fragments.

During the second pass, retain only the widest trigram interval. Break ties by the smaller starting coordinate, matching the reference selector. There is no need to store the complete trigram partition.

Thus, **for fixed trigrams**, selection takes $O(r+\sigma)$ time and space. Reading and coalescing the decoder’s capped run records is a separate sequential input cost.

This gives us both an exact selector and a realistic accounting of its work. Selection is cheap in run space; it is not free.

## 4. The direct induction construction

The cleanest implementation uses LF internally, because that matches the existing endpoint engine.

Let

$$
\rho:A\rightarrow[0,m)
$$

be increasing rank within the anchors. Because $A$ has at most two contiguous components, rank and inverse-rank are piecewise translations with only a few boundaries.

Construct an auxiliary permutation on

$$
[0,m)\ \sqcup\ [m,m+n).
$$

The prefix represents anchors. The suffix represents original rows. Define these three families of arrows:

| Source | Destination | Label |
|---|---|---|
| $\rho(x)$, for $x\in A$ | $m+q(x)$ | $L[x]$ |
| $m+x$, for $x\notin A$ | $m+q(x)$ | $L[x]$ |
| $m+x$, for $x\in A$ | $\rho(x)$ | Empty word $\epsilon$ |

These are **interval coordinates**. We do not allocate an array of $n+m$ individual states.

### What this changes relative to current Open

Current Open opens the retained arrows, computes the complementary paths, and then composes those paths with the retained subcolumn’s stable LF map. Its final composition is wired into per-retained-row edges.

Here, the first family already contains each retained row’s labelled LF transition. That transition participates in induction from the beginning.

The auxiliary exchange therefore computes the **complete return**, rather than a complementary path that still needs retained-row wiring.

### Why this is exactly the desired LF return map

Start at terminal $\rho(x)$.

1. The first arrow performs the original transition $x\to q(x)$, including its byte.
2. Ordinary LF arrows continue while the original row is outside $A$.
3. At the first subsequent anchor $y$, an empty exit arrow reaches $\rho(y)$.

Therefore the first return to the terminal prefix is precisely

$$
\rho\circ q_A\circ\rho^{-1},
$$

including every byte of the original LF return.

The auxiliary map is bijective: the first two families fill all shifted-original destinations, while the third fills the terminal destinations.

### How many records initialize it?

An $L$-run $[s,s+\lambda)$ of byte $c$ is one LF translation:

$$
[s,s+\lambda)
\longmapsto
[C[c]+\operatorname{rank}_c(s),
 C[c]+\operatorname{rank}_c(s)+\lambda).
$$

Split these runs only where membership in $A$ changes.

Let $a$ be the number of components of $A$, and $e$ its internal membership boundaries. Then

$$
a\le2,\qquad e\le2a.
$$

Splitting gives at most $r+e$ run pieces. Every piece becomes either an ordinary complementary arrow or a labelled entrance arrow. Add one empty exit arrow per component:

$$
\boxed{
K_0\le r+e+a\le r+3a\le r+6.
}
$$

There is one additional sentinel in the linked-list implementation.

Source order comes from original row order and anchor order. LF image order comes from stable byte buckets. Initialization is another $O(r+\sigma)$ operation.

## 5. The existing endpoint elimination applies directly

The exchange consists of two ordered lists of paired intervals:

- the order of their sources;
- the order of their images.

Each record has the same width in both lists.

Let $X$ be the last source interval and $Y$ the last image interval, with widths $u$ and $v$. Remove

$$
t=\min(u,v)
$$

coordinates from the right end.

When $X\ne Y$, the removed region is entered through the corresponding suffix of $Y$, then left through the suffix of $X$. Splice those two transitions.

For ordinary LF words, the composition is

$$
W_YW_X.
$$

The existing engine stores words in reverse LF order, so the new stored word is

$$
\operatorname{rev}(W_X)\operatorname{rev}(W_Y).
$$

That is exactly the current operation:

```text
join(word(X), word(Y))
```

The shorter interval’s record holds the composite. The longer interval shrinks. If the widths are equal, a record disappears.

When $X=Y$, this tail is a closed component of the current induced map, disconnected from the protected prefix. It can be removed.

These are the existing endpoint operations. [Endpoint implementation](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint.rs)

### Why it stops at precisely the anchors

Initially, coordinate $m$ is an explicit boundary in both orders.

Each elimination changes an interval by replacing or splitting it **within its existing extent**. Thus that protected boundary survives. While a suffix remains, both tail intervals lie entirely in the suffix.

Therefore the chosen removal width cannot overshoot the remaining suffix. Run the engine with

```text
remaining = n
```

and it finishes with exactly the $m$-coordinate terminal prefix.

The same argument preserves the component boundaries of $A$ inside the prefix. This will make conversion back to original coordinates straightforward.

### Why intermediate intervals cannot proliferate

Every ordinary step either:

- reuses the shorter record and shortens the longer;
- removes a record on an equal-width splice;
- removes a closed component.

Hence

$$
\boxed{K_{\mathrm{live}}\le K_0\le r+6}
$$

throughout construction.

This is stronger than observing a small final band count. **For this particular algorithm, an explosion of intermediate interval records is ruled out.**

## 6. Read the result as forward FL returns

Suppose an LF return follows

$$
x=x_0\to x_1\to\cdots\to x_\tau=y.
$$

The engine stores

$$
L[x_{\tau-1}]\,L[x_{\tau-2}]\cdots L[x_0].
$$

That is exactly the forward FL word from $y$ back to $x$, since

$$
F[y]=L[\mathrm{FL}(y)]=L[x_{\tau-1}].
$$

Therefore, for each surviving auxiliary interval:

- its **image interval** is the FL source;
- its **source interval** is the FL destination;
- its stored word is already the correct forward word.

No string reversal pass is needed.

An efficient readout is:

1. Assign prefix coordinates along the surviving source order.
2. Store each record’s source coordinate in its now-unused source-list fields.
3. Traverse the image order.
4. Emit each FL interval with its source position, stored destination position, width, and word handle.

This is linear in the surviving record count and yields FL intervals in source order.

There is one important code change: **the current dictionary finisher appends a retained byte to the complementary word. This construction already included that byte in its entrance arrow.** The new finisher must materialize the complete handle without appending another byte.

The reusable core is the endpoint links, elimination, word rules, and repeated-step acceleration. The input assembly and finalization change.

### A small example of the sharing

For the cyclic text

```text
abcXabcYabcZ
```

the `abc` occurrence interval consists of rows $3,4,5$. Its returns are:

| Source | Destination | Word |
|---:|---:|---|
| 3 | 4 | `abcX` |
| 4 | 5 | `abcY` |
| 5 | 3 | `abcZ` |

An equivalent direct interval-induction schedule first combines `b` and `c` over width three, then combines `a` with the shared `bc`, then attaches the three different following letters.

The shared `abc` is constructed once for three trajectories. This illustrates the computational benefit of interval width: **a record represents many identical path computations, while the word grammar shares their spelling.**

## 7. Word construction has a useful bound too

Let the current interval records have widths $b_i$ and word lengths $\ell_i$.

Initially,

$$
\sum_i b_i\ell_i=n,
$$

because every original LF arrow contributes one byte, and the added exit arrows contribute zero.

A distinct-tail splice preserves this quantity. Algebraically, the affected contribution becomes

$$
(u-t)\ell_X
+t(\ell_X+\ell_Y)
+(v-t)\ell_Y
=
u\ell_X+v\ell_Y.
$$

Deleting a closed component can only decrease it.

Therefore, throughout construction,

$$
\sum_i b_i\ell_i\le n.
$$

Since every surviving width is an integer at least one,

$$
\boxed{
U_{\mathrm{raw}}
:=\sum_i\ell_i
\le n.
}
$$

**Expanding every final raw interval’s word once cannot require more than $n$ spelling bytes.**

That is substantially different from spelling the complete return separately for every anchor.

### Keep words symbolic during induction

This bound concerns final materialization. Copying the growing strings at every intermediate concatenation can still repeat work excessively.

The right representation during induction is the existing grammar machinery:

- literals;
- concatenation handles;
- repeated-word constructions for batched steps.

Expand complete words during finalization.

To recover the census’s globally deduplicated dictionary, compare words by content. Different grammar parses can represent identical strings. Likewise, maximal original-coordinate bands require merging adjacent intervals with equal word content and equal displacement.

The current small direct-mapped dictionary caches do not guarantee global deduplication. An exact dictionary implementation can hash candidates and verify equal spellings; the hashing and comparison work belongs in the constructor cost.

### What the bounds do—and do not—say about time

The ordinary loop removes at least one suffix coordinate per step, so it has the straightforward bound

$$
S_{\mathrm{plain}}\le n.
$$

The live-record bound does not improve that automatically to $O(r)$. A small interval exchange can undergo many successive width subtractions.

The existing engine already contracts certain repeated patterns using a quotient and word powers. That optimization is directly applicable here. It is a concrete mechanism for avoiding repeated identical elimination work, although it does not establish a global $O(r\log n)$ bound.

A useful cost description for a direct-edge output is

$$
C_A=
O(R+r+S+G+U_{\mathrm{raw}}+m),
$$

under ordinary expected hash-table costs, where:

- $R$ is the input capped-run record count;
- $S$ is executed induction work, including batched operations;
- $G$ is the number of grammar rules created;
- $U_{\mathrm{raw}}$ is final spelling work;
- $m$ is the number of final edge entries written.

This identifies the optimization targets precisely. In particular, **$r+6$ bounds interval state, not the accumulated grammar history $G$.**

## 8. Where the expected speed benefit comes from

Because the construction computes exactly $R_A,W_A$, it preserves the sparse-trigram product’s structural results.

Across the 116 held-out blocks:

| Quantity | Current thin-run anchor product | Trigram anchor product |
|---|---:|---:|
| Anchor visits | 13,525,480 | 2,832,044 |
| Reconstructed bytes per visit, aggregate | 7.72 | 36.86 |
| Four-byte edge-entry storage | 54.10 MB | 11.33 MB |
| Accounted direct representation, including dictionary and directory | 58.73 MB | 36.823 MB |

The byte-per-visit and edge-entry figures are arithmetic from the recorded counts. The underlying population contains 104,398,845 reconstructed bytes. [Sparse-interval census](https://github.com/lmmx/mibz2/blob/master/frontier/atlas/products/2026-11-30-return-band-sparse-limits.md)

The proposed 12-byte balanced-band layout takes **35.919 MB** under the same payload and eight-byte dictionary-directory convention. That accounting excludes headers and allocator rounding. It is a static layout calculation. [Packed-layout audit](https://github.com/lmmx/mibz2/blob/master/docs/notebook/2026-11-30-synthesis-fifty-fifth-pass/README.md)

There are three distinct sources of potential improvement.

### Fewer dependent return transitions

The new map has

$$
\frac{13{,}525{,}480}{2{,}832{,}044}
\approx4.78
$$

times fewer anchor visits: a **79.1% reduction**.

The same output is emitted in larger chunks. The opportunity is to amortize dependent transition loads and per-word dispatch over roughly 37 bytes instead of roughly eight.

All output bytes still have to be written. The prediction concerns the expensive navigation and dispatch surrounding those writes.

### Less retained-edge construction

If the final consumer uses direct edges, the edge arrays contain about **42.77 MB fewer entry bytes** across those blocks.

More importantly, the proposed constructor goes directly from runs to the new anchor map. It does not first build the old anchor table and then discover a contraction of it.

Relative to the diagnostic implementation, it also avoids full per-row LF/FL arrays and individual return trajectories. Current production Open already avoids that diagnostic approach, so that particular saving should not be counted twice when comparing against production.

### Interval computation and grammar sharing

During construction, equal neighbouring trajectories are handled together. Concatenations build shared word structure. Final words are materialized per interval or dictionary entry, rather than per anchor.

These savings exist before making any claim about the final consumer’s timing.

### My first consumer choice would be direct sparse edges

Induction and the final storage format are separate decisions.

For each surviving FL record in packed anchor coordinates,

$$
[s,s+b)\longrightarrow[d,d+b)
$$

with word code $c$, direct-edge output simply writes

$$
\operatorname{edge}[s+t]=(d+t,c),
\qquad 0\le t<b.
$$

That is a sequential fill of $m$ entries.

This form needs neither band balancing nor maximal-band merging. It still benefits from exact word deduplication. The constructor can remain entirely in interval and grammar space until this final fill.

On the held-out data, direct edges cost only about **2.5% more accounted storage** than the proposed packed bands. They remove the band-location and fast-forward work. That makes them a particularly clean first implementation choice.

The packed-band consumer remains useful: it avoids expanding the map into $m$ entries and has a smaller accounted footprint. Its additional navigation and balancing costs are a separate tradeoff.

## 9. The construction cost that can rise—and an exact alternative schedule

There is a real engineering distinction between this proposal and today’s Open.

Current Open induces only the thick complementary strips and their gaps. The direct construction above starts from approximately **all $r$ runs**.

The repo’s historical example block has:

- $n=899{,}931$;
- $r=51{,}184$;
- 3,448 thick complementary strips;
- 7,786 auxiliary induction nodes;
- 11,215 endpoint steps.

Our direct construction on that run geometry starts with approximately 51,184 nodes, plus at most six—about **6.57 times as many initial nodes**. This compares the initial problems; it is not a measurement of the new constructor’s runtime. [Recorded block counts](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-18-open-return/evidence/blocks.csv)

That is the strongest reason to separate “smaller final map” from “cheaper constructor.”

The existing endpoint implementation also uses 16-byte nodes while IDs fit in 16 bits, and 24-byte nodes otherwise. A larger initial problem can cross that threshold. The new $r+6$ bound should therefore be used for allocation and link-width selection, rather than reusing the old conservative bound for arbitrary gap arrangements. [Endpoint representation](https://github.com/lmmx/mibz2/blob/master/src/open/endpoint.rs)

This does not force us to abandon the target. It gives us a second exact construction schedule.

### Preserve the current first induction, then induce further

Let $S_0$ be the current Open retained set and define

$$
S=S_0\cup A.
$$

First-return induction is transitive:

$$
\boxed{(q_S)_A=q_A.}
$$

An $A$-return is exactly a sequence of $S$-returns, ending at the first one that lands in $A$. Concatenating their words gives the same original excursion.

This permits the following construction:

1. **Induce the thick complement to $S$.**  
   This preserves the current small auxiliary problem. Adding the trigram interval only introduces cuts at its few endpoints.

2. **Compose the result in interval space.**  
   The existing factorization is
   $$
   q_S=P\circ \mathrm{LF}_{L|_S},
   $$
   where $P$ is the open complementary map.

   The stable LF of the retained subcolumn has a run representation. Compose its image intervals with $P$’s source intervals by common refinement.

   If those partitions have $r_v$ and $B_P$ pieces, their common refinement has at most
   $$
   r_v+B_P-1
   $$
   pieces. This composition does not require a dense retained-row edge table.

3. **Keep grammar handles between stages.**  
   The second induction consumes the first stage’s labelled intervals directly.

4. **Induce from $S$ down to $A$.**  
   Because $S$ contains every row of the trigram interval, that interval remains contiguous in $S$-rank coordinates. The marker adds at most one component.

The second mathematical induction works on at most $|S_0|+m$ retained positions, and removes at most $|S_0|$ of them.

This route changes the elimination schedule while preserving the final product exactly. It could retain the benefit of today’s efficient thick-strip induction while avoiding its per-row wiring.

I would regard the direct construction as the simplest exact baseline, and this staged construction as a serious alternative with a precise reason to exist. Neither requires returning to individual anchor-path discovery.

## 10. If the goal is to eliminate the residual walk entirely

There is also a fully inductive continuation.

Since $o\in A$,

$$
\boxed{(p_A)_{\{o\}}=p_{\{o\}}.}
$$

After inducing to the trigram anchors, we can induce the resulting labelled interval exchange again, down to the marked singleton. Its word is the complete marked period. Expanding that grammar and repeating the period when necessary reconstructs the block.

So the two options are:

| Stopping point | Constructed result | Final consumption |
|---|---|---|
| Trigram anchors $A$ | Sparse return map and return words | Traverse $A$, copying words |
| Marked singleton $\{o\}$ | Grammar for the marked period | Expand grammar |

For the second option, retain grammar handles through both inductions. There is no reason to flatten a dictionary between them merely to rebuild a grammar.

However, the structural benefit must be interpreted differently:

- For the sparse consumer, fewer anchors directly mean fewer return visits.
- For the whole-period grammar, the relevant quantities are total induction work, grammar size, and expansion cost.

Also, the small **maximal** band count is not automatically the raw record count emitted by induction. Achieving those maximal bands may require word-equality checks and coalescing. A further induction can operate correctly on the raw refinement, but it should not be credited with the census’s smaller canonical band count unless that reduction has actually been performed.

Thus the fully inductive version is mathematically complete and implementable. Its performance case is separate from the established reduction in residual visits.

## 11. What has actually been established in this analysis

I checked the constructions with exact finite models, comparing complete strings rather than hashes:

- **18,030 cyclic texts:** every computed trigram interval matched the intervals obtained from sorted rotations, including periodic texts.
- **110,090 binary-column / interval / marker cases:** the proposed terminal construction matched every explicit first-return destination and complete word.
- An independent generic-permutation check also verified the terminal construction, inverse orientation, protected-boundary invariant, and word-area bound.

These checks support the algebraic arguments above; they are correctness evidence rather than performance measurements.

The proposed implementation can now be stated compactly:

```text
runs, byte_totals = coalesce_input_records(records)

interval = select_most_frequent_trigram(runs, byte_totals)
anchors = interval union {orig_ptr}

exchange = build_labelled_terminal_exchange(runs, anchors)
endpoint_eliminate(exchange, remove = block_length)

assign_final_source_coordinates(exchange)

for record in final_image_order(exchange):
    code = intern_complete_word(record.word)
    emit_return_range(
        source = record.image_coordinate,
        destination = record.source_coordinate,
        width = record.width,
        word = code
    )
```

For a direct-edge consumer, `emit_return_range` fills the final sparse edge array. For a band consumer, it collects intervals for exact coalescing and balancing.

**My engineering judgment is to pursue this as an induction constructor for the sparse trigram map, initially with direct sparse edges as the consumer.** The reasons are concrete: exact run-level selection, reuse of the endpoint core, bounded live interval state, complete words produced without per-anchor tracing, elimination of the old retained-row wiring, and 10.69 million fewer return visits on the held-out population.

The performance condition is equally concrete:

$$
\boxed{
C_A-C_0<E_0-E_A,
}
$$

where $C$ is complete construction cost and $E$ is emission cost.

We have not proved that inequality. We have established an algorithm whose costs can be attacked individually—selection, induction scheduling, grammar creation, materialization, and final representation—while preserving the same favourable target product throughout. That is enough conceptual resolution to implement it without guessing what “inducing onto the trigram interval” is supposed to mean.
