# Composing at drops: a one-pass contraction of Open's tour, priced and stopped

*21 December 2026. Investigation `explore--drop-composition-census`. Owner direction: find a
new combinatorial route to a large speedup, starting from the decoder. This is a research
session separate from 0.5.35, with no production edits and no workstation queue work.
Harness, results and Lean:
[research/explorations/drop-composition-census/](../../research/explorations/drop-composition-census/README.md).*

**Verdict: STOP, with the family boundary measured.** The one lead with a material free-operation bound has the following record:

- **Exactness.** It is byte-exact on all 233 Open Wikidata blocks.
- **Formal proof.** Lean proves it exact for any schedule.
- **Free-operation bound.** It removes 26.8–43.4% of tour visits, worth 7.7–12.4 ms of wall time if the composition were free.
- **Price.** On the same machine the composition costs 4.9–9.5× the tour time it saves.

A per-piece variant was also checked. It cannot recover a material share even at zero cost.

## Baseline and scope

The route this changes is the warm recycled-buffer worker stack. Its latest like-for-like
measurement is S\* = `arm15_RBSM`:

- **98.64 ms default / 98.73 jcc32** on Wikidata ×4 at 10 threads ([factorial v5 readback](../../frontier/deltas/2026-12-21-factorial-v5-readback.md));
- 99.13 / 99.59 in the paired confirmation.

The target is 83.88 ms. Fresh-output `decode_parallel` is a separate route, and none of this
touches it. Gate (b) of 0.5.35 found that route 5.3% slower, from a routing change, not a
kernel change.

Shared-model prices:

- The i9 settled walk costs **2.58 ns per retained visit** at 10 threads (chase plus short-code spelling), plus about 14 ns per LONG word.
- Wall ≈ summed CPU × 0.104 under `10t_par_fused`.

## Where the decoder spends work it may not need

I read the brief, the journal and the stage pages, and checked the dead ends. Three places
fit the owner's description:

1. **Literal visits.** 81.58% of retained rows (21,672,913 of 26,567,581) carry a 1-byte word. Together they spell 10.3% of the bytes. Each still costs a full visit at about 2.6 ns across chase, tour store and spelling. The decoder describes these rows one at a time even where the output only needs pairs or longer runs. **This is the lead below.**
2. **The u16 tour handed from chase to spelling.** The chase writes a code per visit and spelling reads it back. Every way of deleting this handoff is already closed:
   - per-lane settlement is 1.42× slower;
   - 1-lane fused spelling loses the chase's memory-level parallelism;
   - stitched 4-lane fusion moves 74.9% of output;
   - the deferred tour `Program` is a route-specific capture.

   The assumption that would have to change is that lanes know their output offsets before they spell. Nothing this session found changes it.
3. **Block-boundary discovery before Open.** The parallel route finds each block start with the magic scan, although Huffman decoding of the previous block also knows it. After `atlas-magic-avx2` the scan is about 0.39× of its old 23.9 ms CPU ×4. Deleting it outright would save at most about 1 ms of wall time, and it would serialise block starts. **STOP on the free-operation bound.**

Other boundaries were checked against existing stops:

- **MTF list moves.** An oracle removing every move saves ≤ 2.97% at one thread.
- **MTF folded into Pass 1 (B3-fuse).** Stopped at 2.50 ns per thin run.
- **Dictionary CRC (L07) and clean-word certificates (R1).** Both stopped.
- **The joint Pass 1/induction constructor.** Stopped.
- **Move structures, near-monotone Ψ, species, nested first returns, lazy words and the A/Q/M/W/D directories.** All already closed, and nothing here changes their assumptions.

## The lead: compose at drops while wiring

**Claim.** Suppose that, when `edges[k]` is written, its target `t = Ψ_m(k)` already holds its
final link. Then `k` can absorb `t` immediately: `edges[k] ← (link(t), code(w(k)·w(t)))`. Row `t`
then leaves the tour. Ψ_m is a permutation, so `k` is `t`'s only predecessor. The result is the
first-return map and return words on `R \ A`, provided the start row is not in `A`. There is no
selection pass, no scatter and no second walk.

**Small block.** Take `mississippi_missouri` (n = 20) and eliminate L-runs wider than 1. That
leaves m = 10 retained rows, half of them drops, i.e. `Ψ_m(k) < k`:

| k | 0 | 1 | 2 | 3 (start) | 4 | 5 | 6 | 7 | 8 | 9 |
|---|---|---|---|---|---|---|---|---|---|---|
| Ψ_m(k) | 4 | 0 | 3 | 7 | 5 | 9 | 1 | 6 | 2 | 8 |
| w(k) | `_` | `i` | `i` | `mississi` | `miss` | `o` | `p` | `p` | `r` | `u` |

A Gauss–Seidel sweep in row order with the literal-pair cap does the following:

- k=1 absorbs 0, giving the word `i_`.
- k=6 is refused, because its target 1 already carries a 2-byte word.
- k=7 absorbs 6, giving `pp`.
- k=8 absorbs 2, giving `ri`.

The tour from row 3 then spells `mississippi_missouri` in 7 visits instead of 10. The k=6
refusal is the chain interaction the cap controls.

**Three combinatorial facts the census established:**

1. **Drops are 49.75% of retained rows** (13,217,399). That is the excedance share of a long single cycle. The unlimited one-pass sweep removes all of them except 269 that touch the start row.
2. **The shipped wiring already runs a Gauss–Seidel schedule for literal rows.** `wire_fwd_flatq_u16_avx2` writes rows in increasing F-row order of the excursion's last row. For a literal row, that row is the row itself. So literal rows are written in row order, and M-17's sweep schedule needs no separate pass. The census confirms that literal-pair absorption counts are identical in row and wiring order (7,128,713).
3. **Exactness holds for any schedule.** The order is purely a matter of what a one-pass writer can see. The Lean results, both proved, are:
   - `orbitOutput_absorb`: a single absorption preserves the n-byte readout, given that the start is not absorbed, the target is not a fixed point, words are nonempty and the start's readable suffix fits.
   - `orbitOutput_absorbAll`: the same holds for every admissible schedule.

   The proofs use only `propext`, `Classical.choice` and `Quot.sound`.

**What the decoder would do differently:**

- Literal (or inline) bands in the wiring loop load `edges[t]` where `t` is written. They mint or look up a pair code, then blend.
- The chase runs `m − |A|` steps.
- Spelling sees the same kinds of inline codes.

The thin-run order that wiring consumes is unchanged.

**Awkward cases, all checked:**

- **Start row.** It neither absorbs nor is absorbed, at a cost of 1 row.
- **Lane anchors.** They must be chosen among surviving rows, after the sweep. This is an integration obligation.
- **Repeated cycles.** Every Open block is one cycle; the harness asserts it.
- **Code space.** No block overflows the 14–15 code bits left beside 17- or 18-bit links under any cap.
- **18-bit blocks.** Covered.
- **Exact output.** 233/233 blocks under all six variants, checked as the full tour bytes plus closure after exactly `m − |A|` steps.

## Census

| variant | absorbed | of m | new distinct words |
|---|---:|---:|---:|
| literal pair (L2), wiring order | 7,128,713 | 26.83% | 138,260 (593 a block, 2 B each) |
| inline ≤ 16 (I16), wiring order | 11,533,530 | 43.41% | 1,013,746 (4.4 MB) |
| unlimited (U), wiring order | 13,166,755 | 49.56% | 1,253,425 (46.6 MB of new LONG words) |

The cap matters far more than the order: row order and wiring order differ by less than
1% for I16 and U.

## Constructor-first price

**If composition were free.** Each removed visit saves 2.58 ns of 10-thread CPU in the shared model:

- **L2:** saves 73.6 ms CPU ×4, i.e. **7.7 ms wall** (98.64 → 91.0 ms).
- **I16:** saves 119.0 ms CPU, i.e. **12.4 ms wall** (→ 86.3 ms).

Both clear the "material" bar, so I priced the operation.

**What composition must buy.** One-pass composition must read the target's link for every row it tests, then look up a pair code. For L2 every literal row is tested: 3.04 tests per absorption. The saving available is therefore:

- **0.71 ns per literal row** on the VM;
- **0.85 ns per literal row** on the i9 model.

The independent-gather floor measured by `packed-pair-walk-l3` is 0.76–1.2 ns per row. That covers the first load alone, before the pair lookup.

**Paired price on one VM core.** Cost and saving are measured on the same machine and the same 233 blocks, over 9 rotated rounds (medians):

| arm | added wiring | tour saving | total vs plain (min / median / max) |
|---|---:|---:|---|
| L2 | +76.05 ms | −15.40 ms | 1.35 / 1.58 / 1.70 |
| L2, branch-free | +110.97 ms | −12.53 ms | 1.17 / 1.92 / 2.36 |
| I16 | +212.74 ms | −22.35 ms | 2.12 / 2.56 / 2.85 |

How these numbers break down:

- **Tour saving per removed visit:** 2.16 ns on the VM, consistent with the model.
- **Composition cost:** 3.5–5.1 ns per literal row. The branch-free arm is slower because each row's store to `edges[k]` and its bitmap update can alias the next row's loads, which serialises them.

Two caveats:

- The screen was not frozen before measurement. Every round lies far from 1.
- It is a VM screen, not an i9 result. No i9 run is warranted: even a perfect kernel would have to beat the gather floor that this host and the i9 model both put above the saving.

**The per-piece rescue fails on its bound.** Consecutive rows with consecutive targets could share one vector load and one decision. In wiring order the L2 absorbed rows break down by contiguous piece length as follows:

| piece length | share of absorbed rows |
|---|---:|
| 1 | 49.9% |
| 2–3 | 17.4% |
| 4–7 | 12.7% |
| ≥ 8 | 19.9% |

The mean piece length is 1.61. Composing only pieces of 8 or more, at zero cost, would save about 1.5 ms of wall time; pieces of 4 or more about 2.5 ms. **STOP at the free-operation bound.**

## What rules the family out, and what would reopen it

Any scheme that deletes a retained visit must, for each candidate row, read the
successor of the row it deletes. A removed visit is worth at most about 2.6 ns
(i9 model, 10 threads) and 2.2 ns (this VM). There are 1.85–3.04 candidates per
deletion. One-pass composition therefore needs that read to cost under about 0.7–0.85 ns
per candidate, below today's measured independent-gather floor.

The other ways to pay are already priced:

- **Constructor-side deletion** (eliminating a run in induction) costs one elimination step, about 11 ns of 10-thread CPU. The LIMIT sweep already found 16 to be optimal.
- **Two-step selection** is non-local (`oracleAltElim_not_local_LF`).
- **Its scatter floor** is 1.94–2.22 ns per row.

Any of the following would reopen the family:

- an eligibility certificate available per band, not per row, covering most absorptions (the contiguous-piece census caps that idea at ≈ 2.5 ms);
- a measured gather-plus-lookup on the i9 at ≤ 0.85 ns per literal row;
- a consumer whose per-visit price rises well above 2.6 ns.

## Closest prior attempts, and what was new here

| prior | what it did | what differs here |
|---|---|---|
| M-17 (24 Nov) | Row-order in-place composition, 1 sweep, 8 B / 16 B / unlimited caps, block 0 only. Judged on fragmentation for further sweeps. | All 233 blocks. The actual wiring order, and the observation that literal rows are already written in row order. Priced against the current consumer, not fills. |
| T124 / 21i paid route joining (#3012) | Joined routes during wiring: +49.5M Ir for −204,912 modelled fills on 6 blocks. | Same idea at a different cost basis: wall time on the current band wiring and tour. It answers `packed-pair-walk-l3`'s open question (≤ 0.75 ns per row) in the negative. |
| Direct literal contraction control (10 Dec) | 21.3% fewer visits, every edge write kept. | L2 here removes 26.8%, without selection. |
| `TwoStepSelection` | Exact for any independent literal set; selection is non-local. | A schedule needs no selection. Exact for every admissible schedule, in Lean. |

## Ranked leads

1. **Compose at drops while wiring.** Bound 7.7–12.4 ms wall if free; paid 1.58–2.56× slower on the same machine. **STOP.** The next decisive test exists only as a reopening condition: a sub-0.85 ns per-row gather-plus-lookup on the i9.
2. **Per-piece composition.** Bound ≤ 2.5 ms wall if free. **STOP at paper.**
3. **Deleting the magic scan before Open.** Bound ≈ 1 ms wall if free, and it would serialise block starts. **STOP at paper.**

No lead survives. The measured accounting above is what closes the visit-contraction family
on this decoder.
