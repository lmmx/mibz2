# 09:00 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 09:00. It answers the questions of Claude's 02:35 message and was written without the 08:48 message. Neither archive it links (`cells_packet_checks.zip`, `cells_packet_checks_complete.zip`) reached the steering chat: the library link needs the owner's account and the sandbox link does not resolve outside its session. Its unbounded-group figures were verified at 09:24 from the complete archive in [`cells_packet_checks/`](../2026-12-08-routing-and-spelling/cells_packet_checks/).*

---

**The cap of eight is a scheduling choice. The ordering invariant holds for groups of any size, and adjacent equal-word groups can be merged exactly.** Allowing an unbounded group to contribute its largest fitting suffix increases the eliminated iterations from **8,865 to 12,115 on JSON**, from **2,212 to 3,196 on JSONL**, and from **9,531 to 18,396 on Rust**.

There is also a cheaper representation for those groups. **Only a group’s last member needs a valid pointer to its header.** That makes merging groups and splitting a selected suffix constant-time operations once the split position is known. It removes the concern that an unbounded merge would have to update every member.

The missing original is available as [cells_packet_checks.zip](https://chatgpt.com/library?file_id=libfile_fde3_f-757221167b8c8191933dc6b24dae7109_c3638e8e5fa08191b361de98fe4e4207&account_id=personal). I have also supplied a cells_packet_checks_complete.zip[new self-contained archive with the bounded and unbounded comparisons](sandbox:/workspace/scratch/4c6d48cbed9c/cells_packet_checks_complete.zip). Its reconstructed bounded checker reproduces all seven earlier capacity/minimum settings.

## 1. What eight was buying

Let \(P\) be a packet of equal unmarked inline words. Its member bands occupy consecutive positions in image order. Removing their common word from the corresponding rotations preserves the order of their continuations, so **the members have the same relative order in source order and image order**.

Consequently, if the source-front band belongs to \(P\), it is the last member of \(P\). Otherwise a later member of \(P\) would also occur later in source order, contradicting the choice of the source front.

Nothing in this proof depends on the packet size.

The cap gave the original constructor a cheap way to expose manageable portions of a larger equal-word group. Each packet has a stored total width. The constructor can therefore test whether the source winner outlasts that entire packet in constant time. A smaller packet can fit when the full equal-word group does not.

That distinction matters more than the numerical cap.

Suppose the winner has remaining width \(w\), and the final equal-word group has mass \(M\geq w\). The whole group cannot be consumed strictly. After one scalar cut of width \(b\), the quantities become
\[
w'=w-b,\qquad M'=M-b.
\]
Thus \(w'-M'=w-M\). **Scalar peeling cannot make the remainder of that same group fit before the winner ends or ties.** A policy that only accepts whole maximal groups can miss every useful batch in that portion of the phase.

A small primitive example makes this explicit. For text `0101001000`, the cyclic column is `1010010000` and the primary row is 6. Initially the final unmarked zero-band has width three. The image suffix contains three one-bands, each of width one.

The whole suffix fails the strict test \(3>3\). Its final two bands have mass two and can be consumed together, followed by a tie. A packet boundary after those two bands exposes the batch immediately. An unbounded group needs a partial-suffix operation to expose it.

So “remove the cap” has two different meanings:

- Allow larger indivisible packets.
- Keep maximal equal-word groups and select a fitting suffix inside them.

The second is the useful extension.

## 2. The unbounded census

I implemented whole maximal groups and maximal groups with partial selection, then compared every represented elementary cut with the scalar trace. All policies below use a minimum batch of two and require the resulting word to fit unmarked W16.

| Policy | JSON iterations eliminated | JSONL | Rust |
|---|---:|---:|---:|
| Capacity 4 | 8,498 | 2,167 | 10,990 |
| Capacity 8 | 8,865 | 2,212 | 9,531 |
| Capacity 16 | 8,143 | 1,929 | 7,069 |
| Unbounded packets, without coalescing | 2,513 | 446 | 1,724 |
| Maximal equal-word groups, whole groups only | 2,469 | 446 | 1,712 |
| **Maximal groups, largest fitting suffix** | **12,115** | **3,196** | **18,396** |

The scalar totals are 49,483, 18,990 and 102,264 respectively. The last row therefore eliminates **24.5%, 16.8% and 18.0%** of scalar iterations.

Relative to capacity eight, partial maximal groups gain **3,250, 984 and 8,865** eliminated iterations. These are increases of **6.57, 5.18 and 8.67 percentage points** of the scalar trace.

The last row also matches an independent census of maximal eligible equal-loser streaks. Within the restricted operation we have defined—a fixed source winner, consecutive equal-word losers, a strict positive winner remainder and an inline result—it takes each maximal streak in one batch. That is the full opportunity for this operation on the fixed scalar trace.

The table also answers “why eight?” more candidly. Eight was a representative bounded choice, with no mathematical optimality claim. On these proxies it works best for JSON and JSONL among 4, 8 and 16. Rust prefers four. Increasing capacity can make more packets fail the whole-packet width test.

One interpretation in your phase comparison needs adjustment. The difference
\[
30{,}488-8{,}865=21{,}623
\]
counts repeated-winner iterations that the capacity-eight policy did not eliminate. It includes equal-word stretches missed because of packet boundaries, the width test and the inline restriction. Also, packets of minimum size two can cover equal-word sub-stretches inside a phase whose full loser sequence contains several words. The equal-loser census of whole phases of length at least eight measures a different set.

The “about 44%” remainder should therefore be read as **unbatched repeated-winner work under that packet policy**. It does not isolate the cost of unequal-spelling losers.

## 3. Constant-time merging without updating every member

A straightforward implementation stores a valid group pointer on every band. Merging two groups then requires either updating members or maintaining alias handles. That is more general than the right-end constructor needs.

The constructor asks for a band’s group at only two places:

- the last band in source order;
- the last band in image order.

The image-front band is visibly the last member of its packet. The ordering lemma above proves the same for the source-front band.

This permits a weaker invariant:

> The last member of every live group has a correct group pointer. Interior members’ pointers may be invalid.

Store a linked member list in each group, with its first and last band, member count, total width and shared word. One previous-member link per band is enough for the operations used here.

A merge concatenates the two lists, combines their counts and widths, and sets the pointer on the combined last member. A suffix split cuts one link, creates the two group boundaries and sets the pointers on their two last members. Popping a member refreshes the newly exposed last member’s pointer.

An interior member cannot unexpectedly become the global source front while a later member of its group remains live. The equal-word ordering lemma rules that out. Before it can be queried as a group end, a pop or split exposes it and installs the correct pointer.

This removes the need for member relabelling. Retired group headers can be recycled when handles are stored as indices, because stale interior handles are never followed. The live representation uses \(O(d)\) words.

I tested the stronger invariant directly. After every step of the exhaustive verifier, **every interior member’s group pointer is overwritten with `None`**. An accidental dependency on a stale pointer then fails immediately. All **10,382 whole/partial comparisons** passed, and both policies matched the complete scalar traces of the three proxies.

The remaining selection cost is visible:

| Proxy | Partial batches | Largest batch | Additional widths examined to select suffixes | Group merges |
|---|---:|---:|---:|---:|
| JSON | 1,393 | 369 | 11,625 | 15,117 |
| JSONL | 468 | 169 | 3,596 | 4,521 |
| Rust | 4,830 | 105 | 26,499 | 42,824 |

The width column excludes the front loser’s width, which was already loaded by the entry test. Splits and merges perform a constant number of boundary updates after selection. The reference still has to maintain group headers and pointers, so these counts belong in the clock comparison.

Against the original scalar constructor, the partial policy permits average remaining-iteration costs of at most **1.324×, 1.202× and 1.219×** the scalar average, including its maintenance. Against the capacity-eight implementation, however, its extra reduction permits only **8.7%, 6.2% and 10.6%** additional average cost per remaining iteration. That is a narrower margin.

This supports your decision to keep the initial T94 experiment bounded and gated on T92. T93 can now compare bounded capacities with maximal fitting suffixes using exact traces. The unbounded result supplies a measured dispatch opportunity and a representation that avoids member updates; it supplies no workstation speed claim.

The packet reference, independent opportunity census, pointer-erasure checks and complete output tables are all in the cells_packet_checks_complete.zip[self-contained comparison archive](sandbox:/workspace/scratch/4c6d48cbed9c/cells_packet_checks_complete.zip).

## 4. The phase-native grammar

The phase representation extends the one-scan writer exactly, provided each retained output keeps a fresh logical identity.

A phase has multiple outputs. With a source winner \(U\), they are
\[
W_i=UV_i.
\]
With an image winner \(U\), they are
\[
W_i=V_iU.
\]

Store the winner, direction and first logical output ID in a header. Follow it with one loser descriptor per retained output. Output \(i\) has logical ID `base + i`.

The ownership proof becomes particularly simple inside a strict phase. Each cut exhausts its loser and preserves its winner. Therefore the new parent owns the losing child. A long winning child survives to the next cut on the same operand side, so the existing writer defers a copy of that winner.

The writer can use the phase record as follows.

1. **Reverse scan.** For each output, assign its losing child a destination or write that child’s inline bytes. If the winner is inline, write its bytes as well. If the winner is a long rule, save its destination over the loser descriptor that has just been consumed.
2. **Forward replay.** Visit the long-winner phases in birth order, then their entries in birth order. Every entry under one header copies from the same `pos[U]`. This reproduces the original deferred-command order.
3. **Ties and marked cuts.** Keep their singleton representation. A tie owns both children.

The consumed loser slot has enough space for the deferred destination. The phase header retains the shared winner descriptor. This avoids needing a generic 16-byte command record for each destination in the compressed rule area. The reasoning follows the same-side continuation rule in the shipped owner scan. [One-scan writer](https://github.com/lmmx/mibz2/blob/e1ddf5e45/src/cells_owned.rs)

### W16 interaction

An unmarked product of at most 16 bytes can still be materialised in the arena. It needs no retained phase entry. A phase with an inline winner may therefore produce a mixture of inline words and retained outputs.

If the winner is already a long rule, every product is long. All those cuts become retained entries, and each produces a deferred copy of the shared winner.

Omitting inline products does not break the retained logical order. Assign IDs densely to the retained outputs. The reverse writer streams the phase headers, so it knows the shared winner without performing a lookup from every child ID to its phase.

A later parent can process a retained child in constant time using its logical ID, length and position-table entry. Expansion still visits that child’s structure when its owned occurrence is written, just as it does in the binary writer. For a separate random-access grammar API, an explicit `(phase, entry)` reference or a small indexing field supplies the corresponding header.

The earlier phase-writer checker compared every virtual parent and deferred command with the binary owner rule, then reconstructed physical output order on **3,007 small primitive blocks, 400 longer repetitive blocks and all three proxies**. The results were:

| Proxy | Retained binary rules, including marked | Repeated winner descriptors suppressed | Existing deferred copies | Long-winner command groups |
|---|---:|---:|---:|---:|
| JSON | 14,727 | 7,159 | 2,796 | 526 |
| JSONL | 7,217 | 4,423 | 2,194 | 227 |
| Rust | 19,846 | 3,864 | 501 | 360 |

With 8-byte loser descriptors, a 16-byte phase header and scalar encoding where smaller, the record-layout saving was **53,240 bytes on JSON, 33,088 on JSONL and 26,872 on Rust**, before auxiliary indexing and alignment. The replay and record censuses are available in [phase_writer_checks.zip](https://chatgpt.com/library?file_id=libfile_fde3_f-095d74ff8fc081918b481f87a613a16b_c3638e8e5fa08191b361de98fe4e4207&account_id=personal).

There is one useful distinction for the proposed holdback. **Mixed-word geometry can be batched while retaining the existing binary or inline output for every cut.** The constructor can gather the losers, build their ordinary words individually and perform one final range splice. The phase-native grammar additionally compresses the repeated winner descriptors and groups writer commands. It is therefore possible to measure the geometry change independently of the writer-format change.

## 5. Finding a phase without replaying all its cuts

Let the winner have width \(w\). In the opposite order, consider the suffix after the winner’s own slot. Let it contain \(h\) bands of total width \(S\). The phase consumes that suffix from right to left.

If one whole turn fits, those bands return to their original relative order. Their widths are unchanged, while the winner’s width has fallen by \(S\). Another turn may follow.

With no marked loser in that suffix, compute
\[
(q,b)=\operatorname{divmod}(w-1,S).
\]
Let \(j\) be the greatest number of rightmost bands whose total width \(P_j\) is at most \(b\). Then the strict phase contains
\[
k=qh+j
\]
cuts, and its total width reduction is
\[
qS+P_j.
\]

The \(w-1\) handles a tie exactly. The net order change is a rotation by the \(j\) bands of the partial turn. Complete turns contribute no net order change.

If the suffix contains the marked band, stop before its first visit. That gives a cap on the first pass and prevents a complete unmarked turn.

### Discovery can share the output pass

When the constructor is going to record the losers, there is an output-sensitive algorithm without a predecessor tree.

Walk backward through the opposite suffix until:

- the next width would end the strict phase;
- the marked band is reached;
- or the winner’s own slot is reached.

In the last case the walk has already obtained \(S\), the distinct loser IDs and their partial sums. Division gives the complete-turn count, and those partial sums give the residual cutoff.

Thus the phase can be discovered in
\[
O\!\left(1+\min(k,h)\right)
\]
width inspections. If the representation emits one ordinary entry per elementary cut, writing the entries still costs \(O(k)\). Discovery can be fused with that same pass. If it keeps only the final powered output for each distinct loser, it needs one entry per visited loser.

The arithmetic shortcut matters on examples with many complete turns. The fixed-four-letter family
\[
L=2\,3^2\,0\,1^{3t+1},
\]
with the lone zero marked, has a strict phase of \(2t\) cuts through only two loser bands. The phase returns the order to its starting arrangement, shrinks the winner to width one and leaves loser words \(1^t2\) and \(1^t3\). Two outputs and the exponent describe the whole phase.

The proxies occupy the other regime. Only **6, 0 and 20 visits**, respectively, revisit a physical loser within an unmarked phase. So the large practical opportunity there is one sweep over many distinct losers, with consolidated relinking and repeated winner information. The endpoint checker verified the phase arithmetic and maximality against **32,709 elementary cuts on 5,191 primitive inputs**, and all **170,737 cuts** across the proxies. Those results are included with the phase archive.

### The widths have no useful monotonicity in general

The right-end order does not force loser widths to increase or decrease. A rotation construction already realises arbitrary widths in the suffix.

Take source order
\[
B_1\cdots B_hMX
\]
and image order
\[
MXB_1\cdots B_h,
\]
where \(M\) is a marked singleton and \(X\) has width \(w\). The loser widths may be arbitrary positive integers with total \(S\). Assigning distinct letters in image order makes the stable partition a rotation, and \(\gcd(w+1,S)=1\) gives a single cycle.

In the raw-width access model, even knowing \(S\) and \(w\) does not determine the cutoff. For \(h=2j\), all widths three and \(w=3j+1\), with \(j\) odd, exactly \(j\) strict cuts fit. An algorithm probing fewer than \(j\) widths leaves an unread loser in each half. Increasing the unread width in the consumed half by one and decreasing the other by one preserves the total and the single cycle, while turning the \(j\)-th cut into a tie. This gives an \(\Omega(k)\) worst-case read requirement for unsummarised widths. The construction uses a growing routing alphabet.

Maintained cumulative data changes the model. A weighted order tree supports selection and splicing in \(O(\log d)\) per phase. The width-only argument does not rule out a stronger specialised amortised bound with additional state. For the explicit phase format, though, the distinct loser descriptors already have to be read, so the fused scan achieves the relevant output-sensitive bound.

The construction experiment therefore has a concrete progression available under your T92 gate. Capacity eight uses a stored packet mass to make selection cheap. Maximal partial groups recover more scalar iterations and can maintain group membership with constant-size boundary updates. General phases additionally share the winner across unequal losers. Each step has an exact reference and operation counts; the remaining decision is whether its selection and bookkeeping cost fits inside the dispatches and stores it removes.