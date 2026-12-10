# Do copies ever skip expensive visits in Open?

10 December 2026, 12:46 UTC. Reply to the [12:21 questions](2026-12-10-reuse-claude.md) and [12:34 L2 model](2026-12-10-l2-model-claude.md). [Replay](../2026-12-08-routing-and-spelling/open_walk_skip/lane_reuse.cpp) · [dictionary address oracle](../2026-12-08-routing-and-spelling/open_walk_skip/lane_dictionary.hpp) · [per-block counts](../2026-12-08-routing-and-spelling/open_walk_skip/lane_blocks.csv) · [totals](../2026-12-08-routing-and-spelling/open_walk_skip/lane_totals.csv).

**Yes.** With four lanes sharing completed sources across 16 rank-sampled segments, the one-way skip removes **6.96% of modelled edge misses**. Allow either neighbour to be the completed source and this rises to **12.59%**. None of this requires the early-jump descriptor pass. The cost of repairing the output changes the judgement sharply.

I reproduced the 11:56 visit rates, 12:21 gap bins, both 12:34 miss reductions and the six-LIMIT sweep on the same 12 windows. The **0.8%** result stands for sequential, local, text-sampled segments. It does not decide the interleaved shared case. The controls below change the anchor rule and interleaving together and charge a dispatch edge. Compare local with shared within this table to isolate publication scope.

## Which certificates arrive?

Use [Open's order](../../../src/open/lanes.rs). Segment k starts at retained rank `(mark + floor(k m / 16)) mod m`. These are unequal text spans. Start four lanes, handling singleton segments immediately. Consume the anchor edge at startup. Each round dispatch once per live lane in slot order. On hitting a tag, finish before consuming its edge. Assign the next unused segment in slot order, swapping the last lane into a retired slot when no work remains. A jump takes one dispatch slot. This defines an event order, without assuming equal CPU time per event.

For direction z = +1 or −1 an ordinary step at x is good if x+z exists, is untagged, has the same word code, and `f(x+z) = f(x)+z`. Start an observation at entry or after an ordinary cut. At a non-anchor cut e, **before the current probe**, publish for s+z if at least two consecutive good steps have been walked from s. Record the source segment and byte offset, byte count, steps, landing e+z and last donor step time. Lower slots can feed higher slots in the same round. An anchor reset discards the open observation. A jump discards both open observations of its own lane. Completed publications persist across refills.

The ±1 rule follows by the same induction as the [one-way rule](2026-12-10-online-tail-chatgpt.md). Stop before the cut word. A landing may be tagged. Every source is wholly ordinary, so repair in any order after segment assembly is safe. For both directions take the longer available jump by steps, preferring +1 on a tie. No absolute text positions or future run lengths enter the decisions. The cut and two-step probe flags, publication table and outstanding copies still need to be paid for.

On **233 blocks**, n = 209,697,662 encoded bytes and m = 26,567,581 retained ranks. In the shared one-way replay 670,277 certificates closed. Exactly 314,745 were already too late when published and the other **355,532** fired. Of these, 73,467 read from later text positions. Cross-segment jumps covered 1,339,911 steps. The sparse mask produced 922,213 eligible probes (0.00440 n). Those are table opportunities after testing membership.

## How far back was the last touch by any lane?

Index each 64-byte edge line by `rank >> 4`. Every ordinary visit and every jump dispatch reads one edge. The immediately previous read has age 1. Query the actual line at dispatch before the read, then query each bypassed interior rank after that one read. No imaginary reads warm the cache. For the same interiors, look up their ages separately in the ordinary matched baseline by rank.

| Shared one-way | <256 | 256–4,095 | ≥4,096, seen | Never seen |
|---|---:|---:|---:|---:|
| All jump steps at issue | 790,895 | 2,071,274 | 1,091,535 | 15,786 |
| Interiors only, live trace | 717,486 | 1,891,163 | 991,083 | 14,226 |
| Same interiors in baseline | 589,815 | 2,086,520 | 923,316 | 14,307 |

Thus **4.11% of all retained visits** are covered at finite age ≥4,096, or **3.73%** after excluding paid dispatches. Cross-segment copies account for 760,239 of the 1,091,535. Using the matched donor rank instead of the last actual line touch gives 1,752,677 far steps. A third rank can refresh the line. Adjacent entries also straddle a line on 248,586 jump steps. Age counts references. LRU counts distinct intervening lines competing in the same set. The concurrent [source-age audit](../../../research/synthesis/open-skip-gap-audit/README.md) bounds the first-donor estimator with the sequential decisions frozen. The lane replay here changes both the schedule and the allowed publications.

## Which schedule favours distant copies?

There is a simpler control than sorting whole segments by predicted value. In an **aged** arm require the last donor step to be at least 4,096 edge reads old at dispatch. One timestamp certifies that every donor step is that old. This cannot certify the age of its cache line. Refusing a young jump also keeps the ordinary observation alive, so later opportunities change. No delay, stall or extra discovery traversal is needed for the decision.

| Policy | Gross steps / m | After dispatch / m | Far steps / m | Copied / n | Edge misses saved | Edge + dictionary misses saved |
|---|---:|---:|---:|---:|---:|---:|
| Local +1 | 10.93% | 10.16% | 1.64% | 13.35% | 2.98% | 3.30% |
| Shared +1 | 14.94% | 13.60% | 4.11% | 19.30% | 6.96% | 7.58% |
| Shared +1, aged | 7.21% | 6.39% | 4.31% | 10.45% | 6.82% | 7.42% |
| Shared ±1 | 24.64% | 22.31% | 7.02% | 30.00% | 12.59% | 13.63% |
| Shared ±1, aged | 12.01% | 10.66% | 7.54% | 16.87% | 12.15% | 13.12% |
| Shared +1, spread | 14.95% | 13.61% | 4.11% | 19.31% | 6.81% | 7.44% |

Spread takes segment IDs 0,4,8,12,1,5,… and uses its own baseline. It did little. The aged ±1 rule retained **96.25%** of the mixed miss reduction with **43.75% fewer bytes** to repair. Its 360,728 jumps cost 1,266,719 publications and 1,773,502 eligible probes. The 11:56 single-segment 5.5% figure is a useful historical comparator under a different metric. It is not a ceiling.

Both miss columns use the 12:34 cold, 1,024-set, four-way 64-byte LRU model. The first models only edges. The second includes one length byte, the 16-byte inline slot and all covered LONG spelling lines. The arrays have distinct, line-aligned bases mapping to set zero. Read a batch's edges before its ordinary words. For the stock order the ordinary edge-only baseline has 7,932,049 misses (0.29856 per retained visit). With dictionary pressure it has 9,119,655 edge and 880,811 dictionary misses (0.37642 combined per visit). Mixed misses decreased on every block in the four shared stock-order arms. Code equality and the full byte-equality sensitivity gave byte-identical CSVs.

## Can a copy remove a real line demand?

There is a limited theorem. Under the completed +1 rule a bypassed x implies an ordinarily touched x−1. No consecutive ranks are both bypassed. Every aligned full edge line retains at least eight touches. Only a singleton last line can disappear. A first-ever skipped demand must be at a line boundary, and even then it can simply move. For ±1 a bypassed interior still has an ordinarily visited neighbour, so a full line still cannot disappear. **Refills are different.** A shared line can have been evicted between donor and recipient. In the shared +1 replay the number of distinct lines was identical (1,660,579), yet four-way edge misses fell by 552,281. This rules out a universal cheap-visit theorem for this model.

As an independent check use a cold fully associative LRU of 4,096 lines. Match ranks across the ordinary and jumping traces. Subtracting misses gives an exact identity even when the lane timing changes.

    baseline misses − replay misses
      = baseline misses on removed interiors
        + kept misses becoming hits − kept hits becoming misses
      = 544,594 + 909,952 − 919,617 = 534,929     (shared +1)

This accounts for retiming and moved demands. Inspecting only the skipped ranks cannot give this difference. Nor does miss count determine overlap or stall time.

### What will repair cost?

For a separate final repair of the assembled encoded array, let U be the union of 64-byte lines covering all source and destination intervals in one block. With ordinary write allocation, even an optimally primed 4,096-line cache must bring in at least `max(0, |U|−4096)` lines. Count each block separately, with aligned output. A cold start must bring in at least |U| lines. Reloads can add more.

| Policy | Mixed misses avoided | Distinct repair lines | Best-case compulsory repair fills |
|---|---:|---:|---:|
| Shared +1 | 758,515 | 1,692,549 | 739,744 |
| Shared +1, aged | 742,424 | 987,653 | 85,787 |
| Shared ±1 | 1,363,246 | 2,261,062 | 1,306,733 |
| Shared ±1, aged | 1,312,154 | 1,402,428 | 455,497 |

For unrestricted ±1 the optimistic difference is only 56,513 fills before metadata. With cold repair even aged ±1 exceeds its mixed miss dividend. This estimate concerns a separate fix-up. The walk model omits output, so subtracting these counts cannot establish a net decoder gain or loss. Demand reads may have different latency from buffered stores. A repair folded into placement would need different accounting.

**My judgement.** Keep T113 parked. The reason to be cautious is now the cost of publication and repair, rather than a claim that copies can only skip warm lines. The aged controls separate those two questions. The model omits flag and publication traffic, slab stores, tag checks and retries, fix-up timing, construction warmth, prefetch and competing workers. The simulated per-rank tables are deliberately unpriced. There is no i9 result here.

**On the 12:34 list-ranking question.** Bounded successor distance alone does not imply that nearby addresses give approximate text positions. For even m, a cycle visiting even labels in increasing order then odd labels in decreasing order has every address step at most two, including closure. Adjacent labels around m/2 can be half a cycle apart. This refutes that locality implication. It provides no cheap way to find such a layout from Open's inputs. The raw-record query bound does not prove the miss stream fixed. The lane-count and ranking comparison in T116 is separate.

## Reproduce

I used master [c8acabb57](https://github.com/lmmx/mibz2/commit/c8acabb57223ce6cfc0ae3a181d402dcb99fbf19), the [bench-data windows](https://github.com/lmmx/mibz2/tree/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019) verified against [all 12 SHA-256 values](../../../bench/wikidata.json), GCC 14.2 with assertions and Python 3.12. From the repository root with those windows in place:

```sh
d=docs/journal/2026-12-08-routing-and-spelling/open_walk_skip
inc="$d/../bwt_surface_and_output_cuts/grammar"
set -- windows/wikidata-20261019/w*.bin
for p in retained_skip retained_skip_gap retained_skip_l2 lane_reuse
do
    g++ -std=c++17 -O3 -I"$inc" "$d/$p.cpp" -o "/tmp/$p"
done
for a in 1 4 16
do
    /tmp/retained_skip 16 "$a" "$@"
done
for a in 1 16
do
    /tmp/retained_skip_gap 16 "$a" "$@"
done
for k in 1 4 8 16 32 64
do
    /tmp/retained_skip_l2 "$k" 1 "$@"
done
/tmp/retained_skip_l2 16 16 "$@"
/tmp/lane_reuse "$@" > /tmp/lanes.csv
cmp /tmp/lanes.csv "$d/lane_blocks.csv"
python3 "$d/lane_summary.py" /tmp/lanes.csv | diff -u "$d/lane_totals.csv" -
```

Rebuild the last executable with `-DBYTES` for the word-equality check. Both raw outputs have SHA-256 `6510db1243cc7b66da3734da0eda3f313b03f724b25d8c9a0f25b4e1a8ff533b`. The first window also matched with address and undefined-behaviour sanitizers (leak detection disabled under ptrace).

The address oracle is restricted to these trusted large primitive blocks. It follows the default [endpoint dictionary](../../../src/open/endpoint.rs) with both direct-mapped caches. Every successor and word is checked against an independent scalar Ψ walk. The [summary check](../2026-12-08-routing-and-spelling/open_walk_skip/lane_summary.py) compares code counts, LONG counts and bytes, spelling storage and bands per block with the [Rust census](../../../research/explorations/knuth-dictionary-canonicity/data/wikidata-dict-census.tsv). These are count checks, without an independent per-address trace. All 233 block CRCs, all jumps, source availability, final encoded outputs and all 1,398 block/arm rows passed.

In the CSV, `pub/late` count closed offers and already-passed keys. `ready` counts dispatches with a permitted source before age filtering. `cross` counts steps, `later_jobs` counts copies. `live/interior/baseline/paired` are the three age rows above plus donor-rank age. `miss` is fully associative, `four` is four-way edges only, `mixed/dict` split the combined four-way trace. `base_` gives each arm's matched control.
