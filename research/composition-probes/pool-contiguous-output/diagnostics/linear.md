# Contiguous finish for a known destination

Both local vector variants lost three of the four text API comparisons.
A separate hypothesis from startup costs is the ring expander's
continuation state. It must track the next run and incomplete fill
across arbitrary page boundaries. The writer of a complete disjoint
slice already knows the end of the block. Walk the same validated run
list once, write each intervening literal and full run directly, and
feed the CRC each newly complete 64 KiB prefix. Keep the allocation,
worker policy, prefix scheduler, input scanner and plan unchanged from
the bounded growth reference. No additional buffer, dependency or
unsafe code.

Before timing require differential checks of literal bytes, long fills,
run counts 0 through 255, tile boundaries, guard bytes, output sizes,
CRC and the earlier fallback cases. Use the same release build of
`ab` with `pooled-division` for the public control and the linear
variant, then run the existing `pilot.py` four paired rounds on Wikidata
and text at 4T. Require every hash and length. Report return, wall,
process CPU and RSS separately. Keep a positive CPU lead as a reason
for further study only if text uses less CPU in at least three pairs
and Wikidata does too. Otherwise keep both as engineering references.
The noisy VM cannot isolate one mechanism between different builds or
qualify production. No new physical attempt.

## Local readback, 15 December

At `0b946c0cfcf5e5f7db68b121c073868e48a46535`, all twelve Rust
release tests passed, including the ring comparison at all 256 count
values. Seven corpora matched exactly. All three pressure inputs passed
directly and by forced recovery. The overlong-item test again returned
`BlockTooLarge` at block 0, bit 32. Clippy passed with warnings denied.
See the [parity](parity-linear.txt) and [pressure](pressure-linear.txt)
records and [reproduction commands](epochs.md#verification).

The release binary from
`cargo build --release --locked --features pooled-division --example ab`
had SHA-256
`4c153e8303d8995304c53d53794521829bb31fb992e9a02f08d524112509f689`.
All sixteen samples from `diagnostics/pilot.py` passed the length and
digest checks. See the [raw rows](vm-linear.jsonl).

| Input | Arm | Median API ms | Median wall ms | Median CPU ms | Median peak KiB |
|---|---|---:|---:|---:|---:|
| Wikidata | Public control | 682.06 | 793.30 | 1623.20 | 290896 |
| Wikidata | Linear epochs | 605.91 | 690.45 | 1066.30 | 267196 |
| Text | Public control | 115.12 | 122.85 | 164.35 | 38270 |
| Text | Linear epochs | 70.25 | 74.25 | 113.80 | 47418 |

Wikidata used less process CPU in four pairs and text in three. This
meets the criterion for further study only. Wikidata returned earlier
in two pairs, text in four. Text RSS was higher in all four pairs.
Maximum summed run-queue time was 2.18 seconds, compared with 10.86
seconds in the first bounded-growth pilot. The differing load and
builds preclude attribution to the altered loop. No i9 conclusion or
adoption follows. Keep the reviewed development screen unchanged.
