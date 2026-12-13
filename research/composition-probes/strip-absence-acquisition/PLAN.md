# Does the strip-absence saving survive a paid decoder?

*Frozen 13 December 2026, before any timing in this directory. Investigation `decoder-composition--strip-absence-acquisition`, mechanism `strip-absence-paid-serial-bound`. Draws on [#3149](../strip-absence/README.md) at e6e8552c.*

## Question

#3149 measured Ever, one persistent bit per F strip, against Plain in Open's serial J replay: median paired wall .80500, 12/12. Its clock covers construction from prepared run columns, raw inversion, raw byte placement and destruction. It excludes acquisition of the runs (Huffman, MTF, RLE2), RLE1, CRC and delivery. Does any of that ~19.5% survive when acquisition is charged, and can an Ever-equipped Open replay be a faster serial decoder than the stock one at all?

## Arms, one CPU, one VM, the same 431 CRC-checked Wikidata blocks

- **P, E**: #3149's own `charge.cpp`, unchanged, built by its `reproduce.sh` (median over its 12 scored triplets).
- **S**: stock `mibz2::decode` at this checkout, one call per single-block `.coded` stream produced by the same fixture script, every byte compared with the `.block` reference outside the clock, every CRC checked by the decoder. This is a whole paid serial decode: header, Huffman, MTF/RLE2, inverse BWT, RLE1, CRC, output.
- **A**: stock acquisition of the run records the stock decoder itself uses: `block::read_item` (Huffman to symbols) plus `runs::front` (MTF/RLE2 into the column's run records and byte counts), detected kernels. Open's `Column` is a different representation, so converting these records into it can only add cost: A is a **lower bound** on acquiring Open's input.

The harness runs 13 rounds; round 0 is warm and excluded; each round times S then A over all 431 blocks (and alternate rounds A then S). Pinned with `taskset` to the same CPU as P/E.

## Decision rules (frozen)

1. **Stock bound.** Let E be #3149 Ever's median wall over its scored triplets, measured fresh here, and S the median over 12 scored rounds. If E > S, then for any acquisition cost A ≥ 0 the Ever replay plus acquisition is slower than the whole stock serial decode: verdict **no paid serial benefit against stock**, independent of how acquisition is implemented. If E ≤ S, the verdict is **open**, and (A + E) / S is reported as the bound to test next.
2. **Surviving relative gain.** Report g = (P − E) / (A + P) with medians, an upper bound on the fraction of an acquisition-charged Plain path that Ever removes (RLE1, CRC and delivery would only enlarge the denominator). Material if g ≥ 0.05, #3149's own local criterion.
3. Any byte or CRC mismatch in S, any failure of #3149's reproduction, or a reproduction whose P/E medians differ from the recorded ones by more than 25% (a different machine) is recorded, and the rules are applied only to medians from this same host and CPU.

## Budget

Local VM only. One fresh `reproduce.sh ... time` run (13 triplets) and one 13-round S/A run, plus at most one repeat of the whole pair if the host is disturbed (load average > 1.5 at start). No workstation queue, no production change, no adoption authority.
