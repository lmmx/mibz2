# Pricing the cuts before timing the loan

One valid pinned Wikidata copy. This is a census of calls to the actual
[CRC code](../../../src/crc.rs) and an optimisation over their boundaries.
No machine timing. A table lookup counts one algorithmic byte lookup.
Neither the cycle count nor DRAM traffic follows from that count.

## Supply and reproduction

[III's N policy](https://github.com/lmmx/mibz2/tree/ef748afe115bd70fe87e23e260ae86cd69038ec6/research/inverse-floor)
chooses half the declared selector cells in each block. I reconstructed it
[in Rust](priority.rs) from the header of each actual block. Score each
cell by three times the sum of its two RUN dyadic weights plus that sum
for each neighbour, clamped at the ends. Use integer units of 2⁻²⁰.
Break ties in input order. A RUN digit at position j starting from zero
within a chain supplies (digit + 1) × 2ʲ links. An ordinary symbol supplies
one. Cut the link into primary. Read raw bytes around the marked lap.
This grants **all** navigation, missing links for the later order, names
and widths, including the positions of count edits.

[Computed counts](census.txt) match III on all 431 blocks in aggregate.
Of 501,448 selectors, 250,613 buy 185,062,748 internal links. The 2,162,434
components with at least 32 raw bytes contain 125,153,425 raw bytes.

For this renderer I trim each end inward if it cuts a four-equal-plus-count
instruction. Keep only pieces still at least 32 raw bytes. **244** pieces
needed trimming and **40** fall out. Loss including the dropped pieces is
**1,863 raw bytes**. Make every remaining maximal gap one late piece.
Knowing the early pieces alone would not give these gaps. The
[vertex correction](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1652-inverse-relocation.md)
offers a different way of preserving edits.

| One copy | Expanded output |
|---|---:|
| 2,162,394 retained early pieces | 125,151,265 B |
| 3,992,660 pieces including gaps | 209,700,196 B |
| 3,810,930 calls shorter than 128 | 176,028,951 B |
| Calls through tables, including lane reductions | 191,735,268 lookups |
| Same checksum once per block | 28,004 lookups |

3,493,641 internal cuts are off an eight-byte boundary relative to their
block. The sum of call lengths modulo eight is 13,933,764 vs 1,340 per
whole-block partition summed over the file. These count single-byte CRC
steps after slicing by 16 and 8. The [reader](fold.rs) has a different
carry across cuts. These counts do not measure its copy volume.

## How much can postponing pieces buy?

Allow hindsight to keep **any subset** of those early pieces. Each kept
piece gets its own ordered CRC update, even if two happen to be adjacent.
Intervening consecutive late ranges, including the pieces we defer,
coalesce for free. Charge only the lookups in those calls. Ignore start
costs, address order, location of the CRC state, and who did the work.

For a call of n bytes with the accelerated kernel available, the code uses

    T(n) = n − 64 max(0, floor(n/64) − 1).

Below 128 all n go to the tables. Otherwise each complete 64-byte group
after the first folds into the lanes by carry-less multiplication. The
resulting 64 bytes and the suffix still go to the tables. T is subadditive
since the subtracted term is superadditive. Thus a single call per gap is
optimal given these mandatory cuts.

Let E denote retained expanded early mass and T total lookups. For each
price pair p,q maximise qE − pT. A chosen interval [a,b) gets score

    V(b) = q(b−a) − pT(b−a) + max over earlier ends c of [V(c) − pT(a−c)].

Include V(0) = 0 and query a fictitious empty interval at block end to
price the last gap. Every possible last choice occurs in this recurrence.
For ends c at least 64 behind, T(a−c) = 64 + ((a−c) mod 64). Retain just
the largest score for each of the 64 end residues. Scan more recent ends
exactly. [Implementation and exhaustive small checks](price.rs).

For **p = 1, q = 2** the sum of block optima is **64,510,172**. Hence
retaining half the output early forces at least
2 × 104,850,098 − 64,510,172 = 145,190,024 lookups. All attainable T are
congruent to total output modulo 64, giving **145,190,052** after rounding.
Retaining 90% of the available early output forces at least **160,762,148**.
These are lower bounds at the specified coverage, without a claim of
attainment. The price is a supporting line, not an estimated exchange
rate between work and time.

It is possible to escape this bound. Change which links are bought, pack
different pieces into a shared verification call, combine polynomial
states, or defer choosing the cut sites themselves. New costs then enter.
The timing question is whether CRC fragmentation, reader fragmentation
or the storage order controls completion at the real loan boundary.

## Reproduce

Run from the root with the pinned toolchain and dependencies.

```sh
set -eo pipefail
p=research/composition-probes/deferred-placement
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c -
cargo build --release --locked --offline --lib
rustc --edition 2021 -O --test "$p/price.rs" -o target/price
target/price
rustc --edition 2021 -O --extern mibz2=target/release/libmibz2.rlib "$p/census.rs" -o target/census
target/census | cmp - "$p/census.txt"
```
