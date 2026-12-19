# T4 cold reads: a lane schedule reads fewer cold letters than the sweep; its tests are the price

Swarm task T4 of [routing and spelling](../README.md#tasks-for-the-swarm-mined-from-this-entry-not-for-the-steering-chats)
(run 20261208T181813Z-ab99f2), 8 December 2026. The question: in a lane-parallel, free-first
schedule, how often does a lane's next step touch a letter it has not touched in its last k steps
(k = 1, 4, 16), and does that let the record's worklist price, about 150 instructions a run, come
down to the right-end sweep's 115 ([Rauzy–Veech entry, §8.2](../../monodromy/2026-11-10-rauzy-veech.md))?

**Answer, in short.** The step-level frequency is uninformative: under every schedule, the sweep
included, essentially every step touches a cold letter, because a merge step reads at least one new
letter. Per run, a free-first lane schedule touches *fewer* cold letters than the sweep, because it
takes fewer steps. On Wikidata at k = 16 it is 2.06 to 2.17 cold letters a run, against the sweep's 2.77.
It also changes segment a third as often as the record's worklist did: 0.28 to 0.35 r against 0.96 r. Under the
record's own pricing that takes the worklist from about 150 to about 120 to 137 instructions a run on
Wikidata. Corner tests, not cold reads, set where in that range it lands. It does not reach 115. On
prose it does not come down at all: 169 to 173 against 117. All figures are counts and priced
estimates, not clocks.

## Method

[`lane_cold_read_census.py`](../lane_cold_read_census.py) replays the exchange of each committed
induction record (`data/induction-records`, irec/1: every 24th of the 233 Wikidata blocks, 10
blocks, and the 6 prose blocks), as the fixed-coordinate band model of
[`rauzy_lane_packet_check.py`](../rauzy_lane_packet_check.py). Free means a tie, or a landing that is
already a top or bottom end. Policies:

- **sweep:** one lane, always the rightmost corner. Its step count equals the record's on all 16
  blocks: 1.790 r on these Wikidata blocks, the record's figure for them.
- **ff1:** one lane, free-first with a wake rule, then the largest ready paid cell at quiescence. On
  912 single-cycle columns (every binary column up to length 11 and ternary up to 7, and random
  four-letter columns of length 20 to 200) its count equals `wake_rule_check.py`'s free-first/largest count on every one.
- **G4, G8:** L lanes in lockstep ticks; the moves of one tick are chosen from the tick-start state
  and are pairwise letter-disjoint, so they commute. A lane first continues its own segment (the
  corner c − w its last move left), then takes corners its own moves woke, then steals from a
  shared pool. A paid move is taken only at global quiescence, one in a tick.
- **P4, P8:** as G, but a lane that finds nothing free pays itself: the largest ready paid cell that
  is disjoint from the tick's other moves.

Every block and every policy satisfies steps − paid = r₂ − 1 (Theorem 2 of the 17:01Z entry) and
ends on one band.

A step touches its two letters, A and B. A touch is **cold at depth k** when that lane did not
touch the letter in its own last k steps. A cold touch counts as **first** when no lane had
touched the letter before. Every schedule must pay these, and they number exactly r. The other
cold touches are **own** (this lane touched the letter, more than k steps ago) or **foreign**
(another lane touched it last). The **core-window** figure counts a touch as cold when no lane at all
touched the letter in the last k ticks, which suits lanes that share one core's L1.

Two more counters complete the record's pricing: a **segment change** is a step that is not at
the lane's continuation corner, and the **wake tests** are the corner re-tests that the wake rule
performs after each move. Those re-tests cover the ends of the surviving participants, the
continuation corner and corners parked on a changed landing. The census counts them as this
implementation makes them. They exceed Proposition 4's minimum of 2.44 re-tests per free move.

## Results (pooled; per run r unless marked)

[`summary.txt`](summary.txt) has every column; [`summary.py`](summary.py) remakes it from the
per-block rows beside it (`wikidata_*.jsonl`, `prose_*.jsonl`).

**Wikidata** (10 blocks, r = 690,484):

| policy | steps/r | lanes busy | segment changes/r | wake tests/r | priced instr/r | cold/step k=1 · 4 · 16 | non-first cold/r k=1 · 4 · 16 | foreign, k=16 | core-window, k=16 |
|---|---:|---:|---:|---:|---:|---|---|---:|---:|
| sweep | 1.790 | 1.000 | 0 | (none) | 115 | 1.56 · 1.55 · 1.55 | 1.79 · 1.78 · 1.77 | 0 | 1.77 |
| ff1 | 1.277 | 1.000 | 0.278 | 4.54 | 134 | 1.79 · 1.70 · 1.61 | 1.29 · 1.18 · 1.05 | 0 | 1.05 |
| G4 | 1.277 | 0.705 | 0.317 | 4.54 | 135 | 1.78 · 1.72 · 1.66 | 1.28 · 1.19 · 1.12 | 0.76 | 1.02 |
| P4 | 1.280 | 1.000 | 0.321 | 4.56 | 136 | 1.79 · 1.72 · 1.66 | 1.29 · 1.20 · 1.12 | 0.81 | 1.01 |
| G8 | 1.277 | 0.478 | 0.327 | 4.54 | 135 | 1.78 · 1.72 · 1.67 | 1.27 · 1.20 · 1.13 | 0.87 | 1.01 |
| P8 | 1.290 | 0.990 | 0.345 | 4.61 | 137 | 1.79 · 1.73 · 1.68 | 1.31 · 1.23 · 1.17 | 0.97 | 1.00 |

**Prose** (6 blocks, r = 1,840,004): sweep 1.831 steps/r, priced 117. The lane policies take 1.515
to 1.522 steps/r, with 0.53 to 0.65 segment changes/r and 5.9 wake tests/r, priced 169 to 173.
Their non-first cold touches at k = 16 are 0.97 to 1.17 a run, against the sweep's 1.82.

*Pricing:* the record's estimate, 64 instructions a step, 10 a corner test and 25 a segment change.
The sweep pays no tests and no changes. The record's worklist (right end as the paid step, free told
from links) was 1.458 r steps, 3.28 r tests and 0.96 r changes: 150.

## Reading

1. **The literal question has a trivial answer at the step level.** The fraction of steps with at
   least one cold letter is 1.000 at k = 1 and at least 0.983 at k = 16 for every policy, the sweep
   included. A merge step always reads the next letter, and an equal step (55% of the sweep's)
   reads two. So T4's number, read as "how often", cannot separate schedules. What separates
   them is cold letters per run and where those letters come from.
2. **Per run, lanes read fewer cold letters than the sweep.** At k = 16 the counts are 2.06 to 2.17
   a run, against the sweep's 2.77, of which r is compulsory in both. Of the non-first cold
   touches, the free-first policies have 1.05 to 1.17 a run against the sweep's 1.77. The sweep re-reads every
   letter it re-seated when its front reaches the letter again; free-first takes 29% fewer steps.
   The record's sweep pays these reads cheaply only because Cells lays its slots out in read order
   and fetches 12 ahead. A lane's continuation reads one new letter, which is adjacent in that
   order. At a segment change it reads two letters that are not. At k = 16, 0.47 to 0.53 r of
   the Wikidata cold touches fall at segment changes. Those are the reads a fetch-ahead queue of
   ready corners would have to cover. That queue is untried (the record's own **Conj**).
3. **Segment changes fall to a third.** The record's worklist changed segment at two steps in
   three, 0.96 r. Free-first with the largest cell does so at 0.22 to 0.27 of steps, 0.28 r (one
   lane) to 0.35 r (eight lanes paying locally). The lane's own continuation is almost always the
   next free move: confluence lets it be taken there.
4. **So 150 comes down, but not to 115, and the remainder is tests.** Steps give 1.28 × 64 = 82 and
   changes about 8 to 9. Tests then decide where the total lands:
   - at the record's 3.28 tests a run, about 123;
   - at Proposition 4's minimum of 2.44 re-tests per free move, about 3.0 a run, about 120;
   - at this implementation's 4.5 a run, 134 to 137.

   Break-even with the sweep needs about 2.5 tests a run or fewer, together with the step count.
   On prose the step count is 1.52 r against 1.83 and the changes double, so the lanes lose: 169
   to 173 against 117.
5. **Foreign reads dominate inside lanes, but not at core level.** With four or eight lanes, 0.76
   to 0.97 r of the cold touches are of letters that another lane touched last. Lanes do not keep
   their own letters, because stealing mixes them. The core-window count stays at about 1.0 r at
   k = 16, the same as one lane's 1.05. Lanes in one core therefore cost no locality, but a letter's
   state cannot stay in one lane's registers.
6. **T3 by-product (lane occupancy).** Paying only at global quiescence leaves lanes idle: 0.705
   busy at four lanes and 0.478 at eight. After a paid move the free cascade is a narrow chain.
   That is lower than ChatGPT's bound for issuing paid moves alone (0.879 and 0.757 at 17:01Z),
   which counted the paid ticks but not the narrow cascades after them. Letting a stalled lane pay
   for itself fills the lanes (1.000 and 0.990) for +0.2% and +1.0% steps (1.280 r and 1.290 r
   against 1.277 r). By ChatGPT's lane accounting (LT = (r₂ − 1) + U + I) that is the better
   trade at both widths. This simulator's policy is not T3's; T3's own census should be preferred
   where they differ.

**What this does not settle.** These are counts on 16 blocks with the record's instruction
estimates, not a kernel or a clock. Whether a cold letter misses depends on the slot layout. That
is the T5 counter question on the workstation. The ready-corner fetch-ahead queue and a cheaper
corner test than this census's wake set are the two levers left. On these counts, the test count
is the next thing to price.

## Reproduce

```sh
git fetch origin data/induction-records
mkdir -p /tmp/irec && git archive origin/data/induction-records wikidata prose | tar x -C /tmp/irec
cd docs/journal/2026-12-08-routing-and-spelling
for f in /tmp/irec/*/*.irec.xz; do
  python3 lane_cold_read_census.py "$f" --lanes 4,8 > "lane_cold_reads/$(basename $(dirname $f))_$(basename $f .irec.xz).jsonl"
done   # about 2.5 min on four cores in parallel
python3 lane_cold_reads/summary.py
python3 lane_cold_reads/small_check.py   # 912 small columns, about 1 min
```
