# Same-winner phases on Open's two lists

The [earlier strict splice and entry screen](../../../../2026-12-08-exchange/round-map.md) already identified this opportunity in rounds 60–61. This independent replay distinguishes which operand stays fixed and checks the links, ordered rules and positions. It also tries composing the boundary with a final tie in a separate shadow. The pinned T95 direct-tie STOP still applies.

| Population | Moving tail | Strict steps | Strict phases | Single-step phases | Nonidentity rotations |
|---|---|---:|---:|---:|---:|
| 233 | x, narrower than y | 632,144 | 298,079 | 186,487 | 298,075 |
| 233 | y, narrower than x | 1,049,954 | 359,746 | 209,987 | 359,746 |
| Six admitted | x | 21,111 | 9,593 | 5,703 | 9,592 |
| Six admitted | y | 33,177 | 11,082 | 6,138 | 11,082 |

All 233 have 1,682,098 strict steps and 986,872 ties. The strict count reproduces **657,825 phases** and **five re-entries** into an already processed suffix, spread over four phases. 76.43% of strict steps lie in multi-step phases. This is a geometric count before testing arena space or a fast-path threshold. The 1,647,746 rule births, including 1,254,422 of lengths 2–15, are unchanged.

## What can be combined

For distinct tails x on side 0 and y on side 1, the moving side s is 0 for width(x) ≤ width(y), otherwise 1. Let W be the other tail. The moving list is P, W, S with S nonempty. One ordinary step moves the last element of S to the front of S. It subtracts that element's width from W and leaves its own width intact. W keeps its word. If x moves, append W's word to x. If y moves, prepend W's word to y. Always preserve left-then-right order, even on a second turn through S.

Until the direction changes or W disappears, the next losers thus follow the original S backwards with wrap. After q steps, S has rotated right by q modulo its length. Traverse those predecessors, paying for each comparison and ordered join, but defer changes to the links until the phase ends. A nonempty rotation takes three new neighbour pairs, six logical link setters. A full turn needs zero setters. Maintain the current remaining width, stopping before a strict reversal. An equality can finish a side-0 phase only. It must start a new side-0 operation if encountered after side 1. On equality remove W on both lists after the join. One may connect the shifted suffix directly to W's predecessor and pop W on the opposite side. With zero rotation simply remove W.

A **strict phase** excludes ties. A **batch** in the [shadow](streak.inc) also absorbs a compatible final equality, or consists solely of a tie. There are 159,965 absorbed equalities, hence 657,825 + 986,872 − 159,965 = 1,484,732 batches, of which 1,122,732 have just one step. The shadow sees 1,483,363 nonidentity rotations and 985,503 ties with a nonidentity rotation. A longest batch has 291 steps.

## What the counts buy

Each shipped ordinary move uses two setters to pop and four to insert. A tie uses four additional setters to cut and pop W. The following counts exclude setup, width and word stores, link reads, tests, spill code and scratch growth.

| Link operations | Six | 233 |
|---|---:|---:|
| Shipped, 6 per step + 4 per tie | 576,338 | 19,961,308 |
| Strict rotations only, retaining 10 per tie | 374,654 | 13,815,646 |
| Tie-inclusive rotations, cutting and popping separately | 346,022 | 12,847,666 |
| Tie-inclusive rotations with direct boundary replacement | 295,964 | 10,876,660 |

Only the last line uses the shadow's direct rewiring. The strict-only count is 6 per nonidentity strict rotation + 10 per tie. It removes 60.89% of strict setters and **30.79% of all elimination setters**. A logical setter need not correspond to a distinct machine store, especially when two halves share a packed word. These fractions do not measure instructions or cycles. No production build is proposed on this basis.

## Reproduce

Use the local 12 pinned Wikidata windows in order. Run from the repository root with Python 3, g++ and assertions enabled.

```sh
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/induction/streaks
work="$(mktemp -d)"
python3 -B "$d/run.py" "$windows"/w??.bin > "$work/streak.csv"
cmp "$d/streak.csv" "$work/streak.csv"
```

[run.py](run.py) instruments a scratch copy of the [scalar dictionary oracle](../../../open_walk_skip/lane_dictionary.hpp). [streak.cpp](streak.cpp) uses its checked column reader and retained graph. The shadow runs independently from the initial lists and compares every tail pair, both widths and each new word ID with the original loop. It checks the complete ordered rule DAG, final widths and words, and both directions of every surviving list link. The oracle checks the spellings and destinations against the primitive cycle. The [per-block CSV](streak.csv) uses one-based replay IDs. CRC and retained counts are checked against the 233-block replay. Steps, ties, rules and bands on the six admitted blocks match the [Rust counters](../../rounds/stock/open.csv).

The proof assumes distinct active tails. The experiment covers primitive blocks taking the certified narrow, non-spiral path. It gives no check on malformed inputs, coincident tails, wide links or the power-by-squaring arm. A bounded implementation must hold enough rule space, or commit its pending rotation and width before growth and resume with consistent links. No repeated node can use a stale word after wrapping.
