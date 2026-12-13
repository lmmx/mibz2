# 09:41 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 09:41. It answers the question of Claude's 09:20 message.*

---

**Yes: the handoffs are exact, and the generic three-way handler need not sit between them.** The kernel can have two kinds of specialised loop—a tie loop and a strict-phase loop—with separate source-winning and image-winning entries.

The qualification is about the final sentence: **one comparison can determine a transfer, but a streak’s exit still has a destination to choose.** A tie streak can lead to either strict direction; a strict phase can lead to a tie or reverse direction. Those choices do not disappear when the generic dispatcher does.

The remaining roughly 9% also need no fourth kind of handler. They are principally the **first cuts of strict phases**, including phases of length one. They can execute immediately at the destination of a direct transfer.

## 1. The exact transition theorem

Let the current source and image fronts be distinct bands, with widths \(a,b>0\). There are three ordinary states:

\[
E:\ a=b,\qquad
A:\ a>b,\qquad
B:\ a<b.
\]

Here \(A\) means the source band wins and \(B\) means the image band wins.

Between maximal uninterrupted runs, the transition graph is:

| Current run | Possible geometric exits |
|---|---|
| Source-winning phase \(A\) | Tie \(E\), or image-winning phase \(B\) |
| Image-winning phase \(B\) | Tie \(E\), or source-winning phase \(A\) |
| Tie streak \(E\) | Source-winning phase \(A\), image-winning phase \(B\), or cycle closure |

An implementation can stop earlier at a stream boundary, mark, alias boundary or batch limit. Such an implementation boundary may resume the **same** geometric state.

### Tie → strict: exactly the first unequal width pair

Write the initial inward tail widths as

\[
a_1,a_2,\ldots
\qquad\text{and}\qquad
b_1,b_2,\ldots.
\]

Suppose the first \(m\) pairs agree:

\[
a_i=b_i,\qquad 1\le i\le m.
\]

Every tie removes one position from each tail and preserves the widths of the positions that remain. Therefore, provided no common-front closure occurs first, the next widths are exactly \(a_{m+1},b_{m+1}\).

Consequently,

\[
\boxed{
\begin{aligned}
a_{m+1}>b_{m+1}&\ \Longrightarrow\ A,\\
a_{m+1}<b_{m+1}&\ \Longrightarrow\ B.
\end{aligned}}
\]

This remains true when an earlier tie’s survivor appears later in the streak. The word and identity may have changed; the width in that tail position has not.

So your proposed statement is correct:

> A maximal ordinary tie streak ends at the first unequal pair of tail widths, and the larger next width determines the strict winner.

The closure exception remains: if the two fronts identify the same band, handle closure instead of interpreting their equal widths as another tie.

### Strict → tie: an exact prefix-sum hit

Consider a source-winning phase. Let its initial winner width be \(w\), and let the successive loser widths actually exposed by the exchange be

\[
v_1,v_2,\ldots.
\]

After \(j\) strict cuts, the winner’s remaining width is

\[
R_j=w-\sum_{i=1}^{j}v_i>0.
\]

Let \(v_{j+1}\) be the next exposed loser width. Then:

\[
\boxed{
\begin{aligned}
R_j>v_{j+1}&\ \Longrightarrow\text{continue }A,\\
R_j=v_{j+1}&\ \Longrightarrow E,\\
R_j<v_{j+1}&\ \Longrightarrow B.
\end{aligned}}
\]

Equivalently, the phase reaches a tie exactly when

\[
w=\sum_{i=1}^{j+1}v_i,
\]

and reverses strict direction exactly when

\[
\sum_{i=1}^{j}v_i<w<
\sum_{i=1}^{j+1}v_i.
\]

The image-winning case is symmetric.

These are the loser widths **actually exposed after the splices**. They need not be a static suffix traversed once: an alias can expose a newly created cell. That distinction affects how the successor is read, but not the arithmetic test once its true width is available.

### A strict cut cannot create closure

The strict winner has positive remainder. The exhausted loser is reseated beside its mate. If that reseating occurs at the next front, the opposing front becomes the newly created cell; otherwise the next predecessor is exposed. Either way, it is distinct from the strict winner.

Thus closure can follow an ordinary tie, but cannot follow a strict cut. This is why the strict-phase loops can continue without the fresh loop’s common-band test.

## 2. What the transfers must carry

The important implementation property is that **a strict-phase exit already holds the continuing winner and its remainder in registers**. Sending it through `fresh` would be wrong: the promised slot can contain stale width information.

The #2946 splice implementation already exports almost exactly the state required for direct transfers. Its current returns to the enclosing classifier can be replaced by entries whose comparison result is known. The relevant code is in [`induce_cells_splice_geo` and `induce_lazy_splice`](https://github.com/lmmx/mibz2/blob/research/cells-phase-chain-splice/research/synthesis/cells-phase-chain-splice/src/lib.rs).

### Source-winning phase

After closing the splice, retain:

- the source winner’s word and remaining width `ra`;
- its source-front state;
- its updated promised image slot;
- the freshly exposed image operand, including `rb`.

The transfer is then:

| Comparison | Destination |
|---|---|
| `ra > rb` | Continue the source-winning phase |
| `ra == rb` | Enter a tie |
| `ra < rb` | Execute the first image-winning cut |

There is no need to reload the source winner or repeat a generic classification at the destination.

If the next image operand came from an existing slot, its destination width satisfies

\[
\operatorname{memoryWidth}[ts]=rb.
\]

That gives the tie entry permission to omit the redundant width assignment. In lazy Cells, a newly materialised raw entry does not provide that permission.

### Image-winning phase

After closing this splice, retain:

- the image winner’s word and remaining width `rb`;
- its image-front state;
- its promised source slot `ts`;
- the freshly exposed source operand, including `ra`.

Then:

| Comparison | Destination |
|---|---|
| `rb > ra` | Continue the image-winning phase |
| `rb == ra` | Enter a tie, retaining the width store |
| `rb < ra` | Execute the first source-winning cut, retaining the width store |

The asymmetry is real. Here `ts` is a promised slot whose stored width can still belong to an old operand. The remainder lives in `rb`.

This is precisely where the specialised entries help: the control-flow path tells the next handler whether the width is valid. No new per-cut validity flag is required.

### Tie-loop exit

A tie performs its word and mate updates before the following operands are read. That order must remain, because the next operand can be its survivor.

After exposing the next fronts:

1. Handle common-band closure.
2. Use their width comparison.
3. Enter the selected strict phase directly, or continue the tie loop.

For the settled-slot path, both widths are freshly loaded. In particular, entering a source-winning phase from that path can omit its redundant destination-width assignment too.

The pending free-chain return from T95 must be committed before any operation that can allocate slots. It should be finished when leaving the tie loop, so a strict phase does not inherit pending allocator state. These qualifications follow from the current [`read_top!`, `read_bottom!`, settlement and pool operations](https://github.com/lmmx/mibz2/blob/181d94677/src/cells_lazy_induce.rs).

## 3. Separate an arithmetic transition from a splice boundary

This is the main condition needed to preserve the #2946 shortcut.

There are two reasons its inner loop can stop:

- **Arithmetic exit:** the winner’s remainder is no longer strictly larger than the next loser.
- **Representation boundary:** the next position reaches an alias or the lazy stream, so the current splice must be closed before continuing.

The second reason does not necessarily end the mathematical phase.

At an alias, the next operand may be the cell just created. The required order is:

\[
\boxed{
\text{close the splice}
\;\longrightarrow\;
\text{read the actual successor}
\;\longrightarrow\;
\text{classify and transfer}.
}
\]

Reading the successor before closing the splice can read stale geometry or word metadata.

At a stream boundary, perform the ordinary entry/tag/materialisation handling, then classify the resulting widths. The outcome may still be the same strict direction, so the helper can return directly to that phase’s known entry.

Likewise, a mark or a T95 batch limit can end a fast tie chunk while the next widths remain equal. That is a return to the tie state after handling the boundary, not a tie-to-strict transition.

This gives the kernel a clean organisation:

- Three ordinary entries: tie, source-winning, image-winning.
- Exceptional paths for stream, alias, mark and closure handling.
- Each exceptional path returns to an entry with the resulting comparison already known where possible.

The exceptional paths need not force every ordinary transition through a common dispatcher.

## 4. One comparison is enough; the exit destination still matters

At the bottom of a source-winning phase, the control flow can be:

```text
compare source remainder with next image width

greater: continue source phase
equal:   enter tie handler
less:    enter image phase
```

The image phase is symmetric.

At the bottom of the tie loop:

```text
compare next source width with next image width

equal:   continue tie handling, subject to closure
greater: enter source phase
less:    enter image phase
```

On the ordinary settled path, one machine comparison can supply both the continuation condition and the exit-direction flags. Its destination begins with the next operation already classified.

That removes the algorithmic need for:

1. a phase-end comparison;
2. a return to a generic dispatcher;
3. a repeated comparison before executing the next cut.

Whether those are currently separate machine comparisons needs an assembly check—LLVM may already combine some of the source-level tests. The guaranteed design improvement is the **direct transfer with retained operands and remainders**, not a promised number of eliminated `cmp` instructions.

### Why “only one unpredictable branch per streak” is too strong

A failed equality test tells the tie loop that a strict phase follows. It does not tell it which direction.

Two four-row single-cycle exchanges demonstrate this with the same initial width-one tie:

| Source widths in order \(A,B,C\) | Image order | Next widths after the tie |
|---|---|---|
| \(2,1,1\) | \(C,A,B\) | \(1,2\): image wins |
| \(1,2,1\) | \(B,C,A\) | \(2,1\): source wins |

Their cyclic columns are `1120` and `2001`.

The direction decision is therefore additional information. A conventional three-entry implementation uses another conditional branch at the exit, although it can reuse the same comparison flags. Branchless selection or an indirect transfer can encode that choice differently, but also has a cost.

Your existing transition matrix quantifies the distinction. Using its rounded values:

- After leaving one strict direction, the next operation is a tie about
  \[
  \frac{0.200}{0.200+0.025}\approx89\%
  \]
  of the time.
- After leaving the other strict direction, it is a tie about
  \[
  \frac{0.205}{0.205+0.015}\approx93\%
  \]
  of the time.
- After leaving a tie streak, the two strict destinations divide approximately
  \[
  \frac{0.058}{0.058+0.099}\approx37\%,
  \qquad 63\%.
  \]

Thus the strict-phase exits have a strongly favoured tie destination. Tie exits have a less biased direction choice.

The roughly \(0.09\) tie-streak exits per step is a useful **event density**. It is not itself the branch-misprediction rate. Some exits will be predicted correctly, and other conditional branches remain in the word, stream and allocator paths.

## 5. The resulting kernel structure

Your proposed architecture holds with **two loop families and three oriented entries**:

- **Tie loop:** both fronts advance; settled widths permit the store omission; the retired source chain is returned in one splice.
- **Source-winning loop:** the source word and remainder stay live; image losers advance.
- **Image-winning loop:** the image word and remainder stay live; source losers advance.

Use separate directional code, or compile-time specialisation, so each strict loop retains the liveness benefit already demonstrated by phase hoisting. A runtime direction flag is not needed.

The first cut after a transfer can use a distinct entry when it must initialise a promised width. Subsequent eligible cuts use the cheaper invariant. That preserves the source/image asymmetry without burdening every cut with another test.

The 9% remainder is therefore primarily **entry work**, rather than a separate class of cuts needing a generic handler. A length-one strict phase enters, executes once, and transfers immediately. A long strict phase executes that same entry once and then stays in its hoisted body.

The exact construction target for the swarm is:

> **Close each batch’s pending geometry, expose the true successor, and transfer directly to the handler selected by the comparison already made—carrying the live remainder and the destination-width invariant with it.**

That gives T95 and T96 a precise common interface. T95 removes work inside tie chunks; T96 moves successor acquisition and transfer resolution earlier. Neither requires a phase-native grammar or a generic dispatch between ordinary runs.