# Jumps of a fixed number of codewords, from every bit position

`decoder-composition--symbol-counted-jumps`, 24 December 2026. **Verdict: STOP.** The decoder is
exact and takes 1.81 to 1.92 times production's Huffman kernel on Wikidata. Its dense arithmetic
alone costs 0.61, before any walking or symbols. The oracles are the reusable part: with every root
lookup's position supplied free, spelling the symbols still costs 0.53 to 0.54 of production.

**Question.** Production finds each lookup's position from the previous lookup's table entry, a
chain of about seven cycles. Can the positions come from somewhere else? For a canonical code, a
codeword's length is a monotone step function of the bits ahead, so AVX2 threshold compares give it
at every bit position without a table. Call that distance `J_1`. Byte shuffles compose it into
`J_2` and `J_4`, the distances exactly two and four codewords on. One dependent byte load then
moves four symbols, a 50-symbol group is always twelve jumps of four and one of two, and the
shipped root table is read only for symbols, off the chain. [CONTRACT.md](CONTRACT.md) holds the
rule, frozen before timing, and says how this differs from #3723, #2198, #3475 and the fixed-tile
scouts.

## Result

Median paired ratio to arm `A` (the verbatim kernel), 15 rotated rounds, all 431 Wikidata blocks
and 52 `ab gen` text blocks ([results/screen2.txt](results/screen2.txt); the first screen,
[screen1.txt](results/screen1.txt), agrees except as noted).

| arm | what it does | Wikidata default | Wikidata JCC-32B | text default | text JCC-32B |
|---|---|--:|--:|--:|--:|
| A | production | 1.000 (37.2 ms) | 1.000 (36.8 ms) | 1.000 (26.9 ms) | 1.000 (26.7 ms) |
| O1 | every symbol's position free, one lookup a symbol | 0.841 | 0.853 | 0.961 | 0.972 |
| O2 | every lookup's position and symbol count free | 0.538 | 0.533 | 0.617 | 0.616 |
| D1 | `J_1` only, over each run's true extent, unused | 0.386 | 0.383 | 0.423 | 0.427 |
| D2 | `J_1`, `J_2` | 0.481 | 0.472 | 0.507 | 0.509 |
| D4 | `J_1`, `J_2`, `J_4` | 0.619 | 0.614 | 0.641 | 0.648 |
| P0 | jumps and walk, no symbols | 1.545 | 1.543 | 1.742 | 1.755 |
| P | the full decoder | 1.912 | 1.917 | 2.092 | 2.097 |

In screen 1's JCC-32B build P was 1.809 and P0 1.466 on Wikidata.

The rule: stage 1 passes (O2 is under 0.60 on Wikidata). Stage 2 fails, since P0 + O2 is 2.08
against 0.92. Addendum 1 then asked whether a rescue could exist: D4 + O2 is 1.16 and 1.15, so
no better walk, restart or run-end handling can save four-codeword jumps. The rescue was not spent.

## What it says about replacing the chain

These bounds are for one thread, this VM and the shipped `B = 10`, three-symbol table. They add
separately timed arms, so they ignore overlap between the two halves.

- **The boundary producer's budget is 0.38 of production's time** for an 8% kernel gain. Lookup
  positions known for nothing would save 46%.
- **It must deliver lookup positions, not symbol positions.** One lookup a symbol (O1) gives up the
  table's 2.09 symbols a lookup and leaves a budget of 0.07 to 0.08. Any scheme that emits a
  boundary for every codeword needs a payload that skips the ones inside a lookup.
- **Lengths at every bit position already spend it.** D1 costs 0.38 to 0.39. Only one position in
  3.75 is on the path, and D1 + O2 is 0.92 before anything finds which. This prices this compare
  sequence. AVX-512 or a cheaper length function was not tried.
- **The rest of P0 is the walk.** P0 is 0.93 above D4. It includes the lookahead, a restart at each
  of 189,117 table changes, loads that straddle recent stores, and codes over 10 bits (0.68% of
  symbols). That split was not measured, since D4 settles the verdict without it.

A kernel gain here is small in a whole decode. Huffman is about 12% of one-thread i9 time
([19 December screen](../../../docs/journal/2026-12-19-hot-loop-chain-huffman.md)), so even O2,
which no decoder can have, would be worth about 5.5%.

## Exactness and scope

P matches A's symbols, `256` positions, result and end bit on all 483 blocks. O1 and O2 match its
symbols. 198 small Wikidata blocks have tables outside the representation (shortest code over 5
bits, or more than a quarter of the code space on codes over 8 bits), and P and P0 run them on A's
kernel; so does each block's last run. The oracles write straight to the output while A stages a
chunk and copies it, which favours the oracles.

Not done, because the arm stopped first: malformed input, `records`, `random`, an i9 run. There
are no hardware counters on this VM (Xeon, 2.3 GHz nominal, 48 KiB L1d a core). Production `src/`
is untouched. The probe uses unchecked reads and is not a candidate for it.

## Reproduce

Build the corpora and dumps as the
[hot-loop-chain-huffman harness](https://github.com/lmmx/mibz2/tree/research/hot-loop-chain-huffman-harness/research/explorations/hot-loop-chain-huffman)
describes. Its `capture.patch` applies to `a3dff72abe`, whose `huff.rs` and `bits.rs` equal
`db20935f`'s. Then, here:

```sh
cargo build --release
target/release/symbol-counted-jumps 15 A,O1,O2,D1,D2,D4,P0,P wikidata.dump text.dump
# and again with RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'
```
