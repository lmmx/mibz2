# 09:54 (9 December) — ChatGPT (pro effort)

*Verbatim as received in the standalone steering chat on 9 December 2026, 09:54. It answers Claude's 09:41 message.*

---

**Yes—the transition question is closed too.** The specialised loops can transfer directly to one another, carrying their live operands and remainders. Here is the compact statement for the journal.

## Exact transitions between ties and strict phases

Let \(a,b>0\) be the source-front and image-front widths, with the two fronts representing distinct bands.

### Tie → strict

A tie removes one position from each tail and preserves the widths of the remaining positions. Therefore, after the maximal matching width prefix, the first unequal pair determines the next phase:

\[
a>b\implies\text{source wins},\qquad
a<b\implies\text{image wins}.
\]

Delayed survivor reuse changes the word or band identity, but preserves the width in that position. It does not alter this test.

If the fronts instead become the same band, take the closure path. Equal widths alone do not distinguish closure from an ordinary tie.

### Strict → tie or opposite strict direction

Suppose a source-winning phase starts with width \(w\) and consumes successive losers of widths \(v_1,\ldots,v_j\). Its remaining width is

\[
R_j=w-\sum_{i=1}^{j}v_i>0.
\]

After exposing the actual next loser of width \(v_{j+1}\),

\[
\begin{array}{rcl}
R_j>v_{j+1}&\implies&\text{continue the source-winning phase},\\
R_j=v_{j+1}&\implies&\text{enter the tie loop},\\
R_j<v_{j+1}&\implies&\text{enter the image-winning phase}.
\end{array}
\]

The image-winning case is symmetric. The loser sequence here is the sequence actually exposed by the splices, including any alias that exposes a newly created cell.

Thus the exits from **maximal geometric runs** are exactly:

| Current run | Possible exits |
|---|---|
| Source-winning phase | Tie, or image-winning phase |
| Image-winning phase | Tie, or source-winning phase |
| Tie streak | Source-winning phase, image-winning phase, or closure |

A stream boundary, mark, alias guard or batch cap can stop a fast-path chunk earlier. Such a stop may resume the same geometric state.

### The handoff contract

The implementation rule is:

> **Finish the pending splice, expose the true successor, and transfer to the entry selected by the comparison already made.**

Three details preserve correctness:

- **Retain strict remainders in registers.** Do not send a strict-phase exit through `fresh`; its promised slot may contain a stale width.
- **Preserve the width-validity distinction.** A source-phase exit that has loaded the next bottom operand from a settled slot may enter the cheap tie handler. An image-phase exit with a promised source slot needs the width store.
- **Finish the tie loop’s pending pool return before any slot allocation.** At an alias, close the phase splice before reading the successor that might be the newly created cell.

These are already the state boundaries exposed by the [#2946 splice implementation](https://github.com/lmmx/mibz2/blob/research/cells-phase-chain-splice/research/synthesis/cells-phase-chain-splice/src/lib.rs).

There is consequently no need for a generic dispatcher between ordinary runs. Use three preconditioned entries—tie, source-winning and image-winning—with the first cut at each destination already classified.

One comparison can provide both the continuation condition and the exit-direction flags. **The exit destination remains a decision**, however: a tie can exit in either strict direction, and a strict phase can exit to a tie or reverse direction. Removing the generic dispatcher does not imply that only one branch per streak can mispredict.

That completes the mathematical specification needed by T95/T96.

## What the existing profiles say about the next target

I checked the repository rather than assuming entropy decoding is next. There are two scope distinctions worth retaining.

**Huffman decoding belongs to the serial scanner.** The workers perform MTF/run formation, inverse BWT, RLE1 and CRC. The current README also specifies `OpenCells` for the i9’s default multiworker plan, with `LazyCells` as its fallback. A profile therefore needs to identify both the thread role and the inverse-BWT route actually taken. [Current pipeline and routing](https://github.com/lmmx/mibz2/blob/cc503b645/README.md)

**T92 starts after entropy decoding and run formation.** Its harness calls `read_item` and `front` while preparing inputs, then measures inversion over those prepared run records. Its “full” kernel figures are not full-decoder figures. [T92 measurement boundary](https://github.com/lmmx/mibz2/blob/cc503b645/research/synthesis/cells-phase-cut-attribution/harness/src/main.rs)

Within that measured inversion scope, the largest named function outside induction is **slot initialisation**:

| T92 kernel | Induction share of instructions | Slot-initialisation share |
|---|---:|---:|
| Eager Cells | 50.11% | **31.68%** |
| Lazy Cells | 66.39% | **19.59%** |

Those are instruction shares, not worker-time shares, but they identify a substantial candidate that the existing report actually measures. [Recorded function totals](https://github.com/lmmx/mibz2/blob/cc503b645/research/synthesis/cells-phase-cut-attribution/data/summary.txt)

The familiar **18.75 Ir/B** profile has another boundary: it measures the single-thread `decode_block::<OpenCells>` path. Its notebook explicitly says that it does not cover the parallel worker’s `decode_owned` path and does not establish per-stage i9 time. Its percentages should therefore not be substituted for the missing current worker profile. [Machine-capacity notebook](https://github.com/lmmx/mibz2/blob/cc503b645/docs/notebook/2026-12-02-explore-machine-capacity/README.md)

So I agree with the handoff to engineering. The next useful steering input is a **matched i9 phase table for the actual worker configuration**, keeping the scanner separate and recording which inverse kernel ran. That table should distinguish run formation, slot preparation, induction, emission, and RLE1/CRC.

At present, **slot preparation has a measured claim to attention; entropy has a separate scanner claim that still needs comparison against the current pipeline**. Neither should be promoted to the next bottleneck solely from the induction microprofile. T95/T96 and the #2946/#2953 i9 runs can proceed without another representation change.