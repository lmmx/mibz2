# Free-closure carry depth (T12)

Investigation `grothendieckian-synthesis--free-closure-carry-depth`. Swarm task **T12** of
[the 8 December routing-and-spelling entry](../../../docs/journal/2026-12-08-routing-and-spelling/README.md#tasks-for-the-swarm-mined-from-this-entry-not-for-the-steering-chats-1)
(17:01Z):

> Under Proposition 4, run the free closure in synchronous rounds (all ready corners with
> disjoint participants per round). Report rounds per block and the longest carry (consecutive
> free moves sliding one corner). *Question:* do the rounds scale as log n, as ρ, or as n/r?

A descriptive census: counts only, no timing, no decision rule and no production claim.

## Answer

**None of the three, as stated.** The synchronous closure has a wide, shallow bulk and a thin
serial tail, and the tail sets the round count.

- **The bulk is constant depth.** Pooled over the 233 Wikidata blocks, 39.7% of the
  13,584,524 free moves happen in round 1, 79.7% by round 3, 93.9% by round 5 and 99.1% by
  round 8. Every block reaches 50% in round 2 and 90% by round 5; 99% takes 7 to 32 rounds
  (median 8). In the block-size sweep below, these figures do not grow with n.
- **The tail is one band at a time.** Rounds per block range from 20 to 230 (median 42).
  In 232 of 233 blocks the longest carry slides a single wide band, which is eaten by a
  different narrow band each round: in block 210 a band of width 237 meets 221 distinct
  partners of width 1 to 3, one per round, from round 9 to round 229. The longest carry runs
  from 8 to 221 (median 22) and is the largest single factor (correlation with rounds 0.77).
  Where rounds exceed the carry by a lot (block 143: 146 rounds, carry 16), the critical path
  is the same pattern with the wide band eaten alternately at its top and bottom ends, which
  this carry definition counts as separate carries.
- **ρ does not drive it.** ρ = 1 + des(β) sits between 78 and 96 on every block and its
  per-level median sits between 76 and 85 across the sweep (54 to 94 per block), so it cannot explain a 20 to 230 spread. Its correlation with
  rounds (0.45) runs through r (ρ against log r: 0.65).
- **n/r points the wrong way.** Rounds correlate negatively with n/r (−0.58) and positively
  with log r (0.58): blocks with more, shorter runs have more narrow bands to feed a long
  carry.
- **log n is too slow.** At fixed text, from 100k-row to 900k-row blocks the median rounds go
  from 23 to 42: an exponent of about 0.31 in n, or 7.1 rounds per doubling of n. The median
  longest carry grows as about n^0.22.
- **With one band's consecutive wins grouped, the depth is about log n.** If each run of
  consecutive wins by one band, at either end, counts as one step (as a Zorich step groups one
  winner's Rauzy steps), the critical path (`wdepth`) is 11 to 35 on Wikidata (median 16,
  against log₂ n ≈ 19.8). Across the sweep its median goes from 14 to 16 (0.56 per doubling of
  n, exponent 0.05). This is an accounting of the measured dependency chains, not an
  implemented batch step: batching a carry needs every partner's landing to be in the footprint
  up front, which nothing here establishes.

The parallel finding in [T2](../free-closure-sweeps/README.md) explains why sweeps beat rounds:
each move's slid corner lies at c − w_min, left of c, so one right-to-left sweep follows a whole
carry in a single pass (94.9% of the closure in one sweep, median 5 sweeps to closure), where
synchronous rounds pay one round per link.

## Method

**Move system.** Exactly the 17:01Z reference
([`rauzy_lane_packet_check.py`](../../../docs/journal/2026-12-08-routing-and-spelling/rauzy_lane_packet_check.py),
[`wake_rule_check.py`](../../../docs/journal/2026-12-08-routing-and-spelling/wake_rule_check.py)):
the bands are the runs of the block's BWT column, in fixed row coordinates; a corner is a row
that is the top end of one band and the bottom end of another; a move is free when it is a tie
or its landing is already in the footprint.

**A round** ([`carry_depth.rs`](carry_depth.rs)) tests every queued corner, keeps the free
ones and takes them greedily in ascending corner order, skipping any whose band was already
taken that round. The next round's queue is the free corners that lost the disjointness draw,
plus the current top and bottom ends of both surviving participants of each move
(Proposition 4's wake rule; there are no paid moves in this closure). The closure ends at the
first round with no free corner, and a full scan then asserts that none is left.

**A carry** is a chain of moves in which each move is at the corner its predecessor slid: a
strict move at c with narrower width w leaves the wider band's end at c − w, and the next move
there continues the carry if that band is still a participant. A tie ends a carry. The
longest carry is at most the rounds.

**Other measures.** `zdepth` and `wdepth` follow the band-touch dependency chain (a move's level
is one more than the latest level to touch either of its bands, since a corner's existence and
freeness depend only on its two bands and the footprint, which free moves only shrink).
`zdepth` gives carry continuations weight 0; `wdepth` gives weight 0 to every move whose wider
band also won its previous move. `deferred` counts draw losses.

**Draw order.** The ascending draw is arbitrary, so the whole census was repeated with
descending order (`CARRY_ORDER=desc`). The free steps are equal on every block (confluence).
The rounds differ by at most 3 (equal on 132 of 233; median 42 against 43). The longest carry
and both grouped depths depend on the draw: maximum carry 221 against 125, maximum `wdepth`
35 against 46, median `wdepth` 16 in both.

## Checks

- **Small columns** ([`check_small.py`](check_small.py), output in
  [`data/check_small.txt`](data/check_small.txt)): on all 5,350 single-cycle columns (binary
  ≤ 12, ternary ≤ 8, quaternary ≤ 7), the probe's free steps and collapsed final geometry equal
  `wake_rule_check.closure_global`, and its rounds equal
  `rotation_family_check.free_rounds`, which rescans every corner each round. So the wake-rule
  queue never misses a free corner. The debug build's assertions (each move's corner and
  freeness revalidated when applied, landings unoccupied) held on these columns and on all 233
  Wikidata blocks, where the debug run's output equals the release run's line for line.
- **The 18:01Z split rotation family**: S = 2k free steps in k + 1 rounds for every
  k ∈ {7, 9, 11, 15, 21, 31, 41, 61}, as reported there. The longest carry is ⌊k/2⌋ + 2.
- **Wikidata**: the corpus rebuilt by `bench/wikidata.py build` matches its pinned SHA-256
  (`82f65ace…`). The free steps total 13,584,524, equal to the 17:01Z figure from MONODROMY's
  records, and every block ends quiescent.

## Data

| file | what |
|---|---|
| [`data/wikidata.jsonl`](data/wikidata.jsonl) | one line per block (the 233 blocks of at least 65,536 rows): n, r, q, ρ, free steps (strict, ties), rounds, moves per round, longest carry and its moves, `zdepth` and its critical path (`zpath`), `wdepth`, re-tests, deferrals |
| [`data/wikidata_desc.jsonl`](data/wikidata_desc.jsonl) | the same census with the descending draw |
| `data/sweep_level{1,2,3,5,7,9}.jsonl` | the first 36,000,000 decoded bytes of the corpus, recompressed with `bzip2 -1` to `-9` (blocks of 100k to 900k rows from the same text), every block |
| [`data/summary.txt`](data/summary.txt) | the output of [`summary.py`](summary.py), from which every figure above is taken |

## Reproduce

```sh
python3 bench/wikidata.py fetch bench/wikidata.json W   # or: git archive origin/bench-data windows/
cargo build --release --example windows                   # needs lbzip2 on PATH
python3 bench/wikidata.py build bench/wikidata.json W target/release/examples/windows wikidata.bz2
cp research/synthesis/free-closure-carry-depth/carry_depth.rs examples/
cargo build --release --example carry_depth
target/release/examples/carry_depth wikidata.bz2 > wikidata.jsonl          # about 3 s
CARRY_ORDER=desc target/release/examples/carry_depth wikidata.bz2 > wikidata_desc.jsonl
bzip2 -dc wikidata.bz2 | head -c 36000000 > text36
for L in 1 2 3 5 7 9; do bzip2 -$L -c text36 > lv$L.bz2
  target/release/examples/carry_depth lv$L.bz2 0 > sweep_level$L.jsonl; done
cargo build --example carry_depth
python3 research/synthesis/free-closure-carry-depth/check_small.py target/debug/examples/carry_depth
python3 research/synthesis/free-closure-carry-depth/summary.py
```

## Next

- **Batch a carry.** A carry is one wide band meeting consecutive narrow bands. Whether its
  partners' landings are all in the footprint can be read before any of the moves; if so, the
  whole carry is one prefix-sum step and the synchronous depth drops towards `wdepth`. That is
  the question the measurement leaves.
- With T1 (rounds against the routing alphabet, a different schedule including paid steps),
  compare the closure's depth here with the paid phase's.
- T19 asks for this census again on the reduced exchange.
