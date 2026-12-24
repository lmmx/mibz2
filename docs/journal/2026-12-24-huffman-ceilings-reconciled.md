# What is left in the Huffman stage: one round's ceilings, reconciled

24 December 2026. Investigation `explore--huffman-round-ceilings`. No new timing: this reads eleven
results of the same day at their exact heads, checks where their ceilings overlap or disagree, and
says which figures a successor may budget against. All timings are from cloud VMs, not the i9.

**Result.**

- **Nothing in the round makes a Wikidata decode measurably faster.** Nine mechanisms stopped and one
  result was a measurement. The last, [#3988](https://github.com/lmmx/mibz2/pull/3988), helps
  executables, leaves Wikidata level and is not adopted. The nearest miss, a selector reader
  ([#3984](https://github.com/lmmx/mibz2/pull/3984)), takes 1.2–1.7% off the scan against a 2% bar.
- **The price of a selector-run boundary is about 30 ns on these VMs, 14–19% of Wikidata Huffman
  time.** It replaces the fitted 43–59 ns (22–30%) of
  [19 December](2026-12-19-hot-loop-chain-huffman.md) and the fitted 12–24 ns (5–11%) of
  [#3983](https://github.com/lmmx/mibz2/pull/3983). Neither fit should be used as a budget.
- **Most of that price is out of reach.** Recovering it needs each run's lookup count before the run
  is decoded, and that count comes out of the chain being decoded.
- **The ceilings overlap, so they must not be added.**

## The ceilings

Share of Wikidata Huffman time saved when something is supplied free. No row is a decoder.

| supplied free | saved | source |
|---|--:|---|
| every lookup's position and symbol count | 46–47% | [#3974](https://github.com/lmmx/mibz2/pull/3974), O2 |
| every symbol's position, one lookup a symbol | 15–16% | #3974, O1 |
| every run boundary (groups sorted by table) | 14–19% | [#3976](https://github.com/lmmx/mibz2/pull/3976), A:S |
| each run's batch count and its end state | 11–15% | #3976, OC |
| each run's end state, exit tested a batch early | 4–8% | #3976, OL |
| each run's end state | 1–6% | #3976, OR and OD |
| spelling beside a chain 19% shorter, table construction paid | 4–6% | [#3977](https://github.com/lmmx/mibz2/pull/3977), D1 |
| each run's batch count, rewind paid | 2.6–2.7% | [#3971](https://github.com/lmmx/mibz2/pull/3971), W4o |
| all selector parsing | at most 3% of the scan | [#3984](https://github.com/lmmx/mibz2/pull/3984) |

**What overlaps.** The rows of #3976 are nested: the first contains the others. #3974's O2 also reads
each lookup's symbol count from a recorded list, so its loop exits do not wait for the chain. It
therefore already contains most of the boundary saving. #3977's row is a smaller part of the same chain.

**The chain and the run ends also interact.** [#3986](https://github.com/lmmx/mibz2/pull/3986) broke the
chain with an automaton. On one endless run with no failures it took 0.75–0.87 of production's time. With
the blocks' real run lengths, still with no failures, it took 0.94–1.09. Breaking the chain pays
only where runs are long, and Wikidata's average 132 symbols.

## Where the results disagreed

**#3976 against #3983: 1.5–2.6% of a decode against 0.7–1.3%.** The gap is in the price, not in the
Huffman share each multiplies by (11.2–13.9% and 12.7%). #3976 re-encodes each block with the same
symbols, codes and tables, but with groups sorted by table, and times the shipped kernel on both. #3983
regresses block time on symbols and runs. The regressions do not identify a price:

| fit of production's kernel, Wikidata | ns a run |
|---|--:|
| 19 December, 431 blocks | 59 (43 in a second fit) |
| #3983, 431 blocks, plain least squares | 43 |
| #3983, the same blocks and model, weighted by relative error | −102 |
| #3983, 233 larger blocks, symbols and runs | 20–24 |
| #3983, the same blocks, lookups in the model | 12–21 |
| #3986, 233 full blocks, no intercept reported | 97 |

The 20–24 ns fits also need an intercept of −17 to −22 µs a block, about 10% of a block's time, which
no real cost can be. On text the two sources give +38 and −31 ns; #3976 measures 27–29 by block minima.
Runs track symbols too closely for a regression to separate them. #3976's control changes only the
order of the groups, so its figure stands. #3983's own verdict does not depend on this price.

**#3971 against #3976: 2.6–2.7% against 11–15%, both given each run's batch count.** #3971's oracle
still computes its rewind, on the chain; #3976's is handed the end state as well. So the rewind appears
to cost most of what a known count would save. The two were not run side by side, and #3971 used the
215 held-out blocks where #3976 used all 431, so the difference is not a measured price.

**#3971's reading of the old price.** It concluded that most of 43–59 ns is not a removable run-end
cost. That holds in part: about 30 ns is real, and 22–28 ns of it goes when both facts are supplied.

## In whole-decode terms

The pull requests multiplied by Huffman's share of cycles. That is right at one thread. It is wrong for
the streaming reader's wall time, where one scanner thread is its own station. The
[cost map](2026-12-23-cost-map-reconciliation.md) prices routes separately (`0.5.35` profile, default
build, Wikidata x4):

| saved in Huffman | one thread | `decode_parallel`, 10T | in-memory reader, 10T | streaming reader, 10T |
|---|--:|--:|--:|--:|
| 46% (every position) | 5.4% | 4.6% | 6.0% | 4.2% |
| 14–19% (every boundary) | 1.7–2.2% | 1.4–1.9% | 1.8–2.5% | 4.2% |
| 11–15% (count and end state) | 1.3–1.8% | 1.1–1.5% | 1.4–2.0% | 4.2% |
| 1–6% (end state) | 0.1–0.7% | 0.1–0.6% | 0.1–0.8% | 1.0–4.2% |
| 2.7% (count, rewind paid) | 0.3% | 0.3% | 0.4% | 2.6% |

- **These are model outputs from VM ratios, not i9 measurements.** The planner prices the whole scan,
  so ratios taken on the symbol loop alone are slightly flattered.
- **The streaming column stops at 4.2%.** Once Huffman is about 4.4% cheaper, the model's six workers bind
  instead. The planner marks that crossover provisional: with cheaper workers the scanner matters for longer.
- **So a real 3% Huffman saving is worth little on `decode_parallel` and perhaps 3% on the streaming
  reader.** No arm in the round reached 3%.

## What each result closes

| result | verdict | Wikidata, default / JCC-32B, 1 = production |
|---|---|---|
| [#3971](https://github.com/lmmx/mibz2/pull/3971) overrun a run's end, then rewind | STOP | 0.996 / 1.006 |
| [#3974](https://github.com/lmmx/mibz2/pull/3974) jumps of four codewords | STOP | 1.91 / 1.92 |
| [#3976](https://github.com/lmmx/mibz2/pull/3976) boundary price; branch-free bridge | measured; KILL | bridge 1.055 / 1.053 |
| [#3977](https://github.com/lmmx/mibz2/pull/3977) byte stride table | STOP | 1.064 / 1.040 |
| [#3978](https://github.com/lmmx/mibz2/pull/3978) MTF bitmaps built at the Huffman flush | STOP | 0.992 / 1.007, Huffman plus MTF front |
| [#3983](https://github.com/lmmx/mibz2/pull/3983) exactly two symbols a lookup | STOP | 1.033 / 1.037 |
| [#3984](https://github.com/lmmx/mibz2/pull/3984) selectors by byte shuffle | STOP | 0.988 / 0.983, whole scan; decode level |
| [#3986](https://github.com/lmmx/mibz2/pull/3986) boundary automaton | STOP | 1.110 / not timed |
| [#3988](https://github.com/lmmx/mibz2/pull/3988) 11-bit root for tables with many long codes | open, not adopted | 1.000 / 0.997, whole scan; executables and libraries 0.89–0.98 |
| [#3990](https://github.com/lmmx/mibz2/pull/3990) rank packet carried between runs | STOP | 0.926 / 0.917, MTF front only; whole call unresolved |
| [#3991](https://github.com/lmmx/mibz2/pull/3991) code length by comparison | STOP | no Wikidata or text symbol uses it |

- **#3978 also bounds the handoff to MTF.** Free symbols and bitmaps save 0.8–1.0% of a one-thread block
  worker on the `front-ranks` front. That is a share of the worker, so it does not add to the tables above.
- **#3988 waits for two things:** an independent safety review and its registered i9 run. The i9's 32 KiB
  L1d is the open risk. There is no production merge before those results, and a PASS is still Louis's
  decision, because the change is level on Wikidata and text by design.
- **#3991 gains on random bytes and packed resources** (0.78–0.94 of scan time). Reopening it needs a
  decision to count such files as a target.

## What a successor should assume

1. Budget a boundary at about 30 ns on a VM of this class. On the i9 the price is unmeasured.
2. A scheme for run ends must say where the batch count comes from before the chain delivers it.
   Overrunning and rewinding, a branch-free tail and a fixed schedule have each been built and lost.
3. A scheme for the chain must deliver lookup positions, not symbol positions, for about 0.38 of
   production's time or less to gain 8% (#3974). It must also survive runs of 132 symbols (#3986).
4. Testing a run's exit one batch early (#3976, OL) is the one unresolved effect. It missed its frozen
   rule on one noisy cell and beat the plain overrun by block minima in all three tables. It
   still needs a rewind, and the only one built gave no gain.

**Not settled.** No i9 timing or hardware counters exist for any of this. Sorting groups by table may also
change how predictable codes past the 10-bit root are; #3976 did not separate that from the boundary.

## Reproduce

Heads read: #3971 `bc989e75`, #3974 `b6f52ec1`, #3976 `f3237c27`, #3977 `655fc57c`, #3978 `b5629de3`,
#3983 `a4b23844`, #3984 `eac2d829`, #3986 `8eb06bf1`, #3988 `4015cc52`, #3990 `03678efc`, #3991 `61eaaede`.
Each keeps its raw tables beside its README. The route table is, for each ratio and mode:

```sh
python3 research/cost-map/plan.py predict --release 0.5.35 --mode 10t_direct --price-delta huffman_scan=0.81x
```
