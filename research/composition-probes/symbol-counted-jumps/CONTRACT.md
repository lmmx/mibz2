# Symbol-counted jumps: frozen question and rule

Frozen 24 December 2026, before any timing. Investigation
`decoder-composition--symbol-counted-jumps`, mechanism `huffman-symbol-counted-position-jumps`.
Base: master `db20935f`; `src/huff.rs` and `src/bits.rs` there are identical to the copies in
`src/a/` (taken from the hot-loop-chain-huffman harness, `2c2f5bb8`).

## Representation

For a table and every bit position `p`, `J_k(p)` is the distance from `p` to the position exactly
`k` codewords later. A canonical code's length is a monotone step function of the window, so `J_1`
is a sum of threshold compares at every position (AVX2, thresholds in registers, no table).
`J_2 = J_1 + J_1(p + J_1)` and `J_4` likewise are byte shuffles. The true path is walked four
codewords a link; the symbols come from the shipped root table, at positions no longer chained
through its loads.

What it does about each known obstruction:

- **#3723** (shift, table load, shift; about 7 cycles a lookup): one dependent byte load moves
  exactly four codewords, and symbol lookups leave the chain.
- **#2198** (compact entries lose capacity; two lanes spill): no second table, no compact entry,
  one path, and the chain's state is one position.
- **#3475** (overlapping lookups pay in table bytes and instructions): nothing is speculative and
  no table grows. The cost is dense work at positions off the path, which is what is priced here.
- **Fixed-tile scouts** (#3167, `combined-operand-direct-u8-decode`): those advance by bits, so
  the symbol index is recovered by counting and selector cuts are replayed. A jump here is a
  fixed number of symbols, and a 50-symbol group is always 12 links of four and one of two.

## Arms

`A`: verbatim production kernel. `O1`: true position of every symbol given free (one byte a
symbol), one root lookup a symbol. `O2`: true lookups given free (bits and symbol count), one root
lookup each. `P0`: the producer alone (`J_1`, `J_2`, `J_4` and the walk, no symbols). `P`: the full
decoder, including per-block preparation of the thresholds. Oracles are bounds, never candidates.

## Rule

Paired medians against `A`, 15 rotated rounds, default and JCC-32B builds, all 431 blocks of
canonical Wikidata and the `ab gen` text corpus.

0. Every arm that emits symbols matches `A` on symbols, `256` positions, result and end bit, on
   every block, before it is timed.
1. Ceiling. If the better oracle exceeds 0.60 on Wikidata in either build, stop: no same-thread
   boundary producer has room with this payload.
2. Producer. If `P0` plus the better oracle exceeds 0.92 on Wikidata in either build, stop without
   integrating.
3. Keep only if `P` is at most 0.92 on Wikidata and at most 1.00 on text in both builds. Then:
   malformed parity, `records` and `random` guards, an i9 screen, production port.

One rescue is allowed after a failure at 2 or 3, declared here before it is timed. VM timing only;
this is not i9 evidence and cannot qualify a production change.

## Addendum 1 (after screen 1, before the arms below were timed)

Screen 1 (`results/screen1.txt`) passes stage 1 through `O2` (0.54) and fails stage 2 by a wide
margin (`P0` 1.47 to 1.54). Before spending the one rescue, price the least any rescue of this
representation must pay. Diagnostic arms, all given each run's true start and bit length free, with
no walk, no lookahead and no restart:

- `D1`: `J_1` at every position of the run (rounded up to 128).
- `D2`: `J_1` and `J_2`. `D4`: all three, as `P0` needs.

If `D4` plus `O2` exceeds 0.92 on Wikidata in either build, no walk, restart or run-end repair can
rescue four-codeword jumps, and the rescue is not spent on one. `D1` plus `O2` prices every scheme
that computes a code length at every bit position with these compares.
