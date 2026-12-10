# Independent integration review, 10 December 2026

Reviewed PR #3002 at `5a7c20e08291c841c4d0517cf387470d652d804c`.
The checker reproduced `results.json` byte for byte with Rust 1.99.1:
128 source/interpreter matches, 126 differing uniform emission orders,
64,544 emissions, 79,868 traversal reads and 4,096 tag mutations. The source
SHA-256 is `c535e28192bc48777616670cef81d91d150c3f0186b576998b069dc84ef3ac1e`.
`frontier.py check` reported zero errors and warnings; `git diff --check`
passed. The exact-head CI gate passed before this prose-only review was added.

Source inspection confirms that `run<K>` acquires the whole edge batch before
any word emission, abandons that batch on a tag, and short-circuits the final
budget probes after an aborted batch. Startup and refill emit eagerly. Each
outer boundary pass retires at least one of the 16 segments on a valid single
cycle, supporting the conservative `16 * (1 + 4 + 4) = 144` excess-read bound.
Tag setup/cleanup is separate. These events are instrumented source operations,
not optimized machine loads. The one-byte fixtures establish neither general
slab/long-word storage correctness nor malformed-input behavior.

The current journal was read at master
`f5a6a26855acb0006303d4200a27974bb1fdd95b`, through the 13:55 entry in
`docs/journal/2026-12-08-routing-and-spelling/README.md`. It already records
T115's source-control replay and supersedes the earlier cheap-visit rationale:
shared publication can remove modeled refills, but priced walk-time observation
fails the later instruction screen. T113 is STOP for that mechanism, not an i9
loss. This audit neither revives it nor turns cache-model fills into physical
measurements. Storage adapter/folded-assembly correctness remains a separate
result with its own coordinates and lifetime assumptions.

Verdict: retain and integrate this reproducible source-event contract. The
next edge-read dependency is the existing T116 plain-M2/no-copy lane-count
comparison, separating compulsory fills, refills and dependent chains with all
competing traffic charged. Any static-offer rescue needs a catalogue acquired
without walking. No production change, dense directory, compact-tag work or
workstation queue entry is introduced by this review.
