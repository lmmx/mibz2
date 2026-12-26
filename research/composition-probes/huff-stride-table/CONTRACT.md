# Frozen contract: a byte stride table on the chain, spelling off it

Written 24 December 2026 before any count or timing of this mechanism.

**Question.** The shipped batch is bound by a 7-cycle chain (shift, root load, shift) per lookup, and a
lookup consumes what its 10-bit window holds. Every wider root tried put the symbols in the wide
entry (4 bytes and up), so it left L1. Split the two jobs instead: a *stride table* of one byte an
entry (window of B = 11 or 12 bits; total bits and count of up to K whole codes) carries the chain,
and the symbols are read off the chain from the unchanged 4 KiB root, twice a step (at the step's
start, and after the first entry's bits). Does the shorter chain repay the table's construction,
its 2-4 KiB a book and the second root read?

Distinct from: wider roots (B=11 K=3 u32, B=10 K=4 u64, B=12), u16 roots with a side table,
fixed-window boundary recurrences (`huffman-boundary-quotient`, `combined-operand-direct-u8-decode`),
speculative offsets, two cursors or lanes, and run-end work (`huff-run-end-rewind`, peer 1).

**Inputs.** Every `decode_runs` call of `mibz2::decode` (capture.patch): Wikidata
(SHA-256 82f65ace..., 431 blocks; even blocks develop, odd blocks decide), `ab gen` text, records,
random, runs, pattern.

**Arms.** A: production `Huff::build_into` for the used books, then production `decode_runs`,
verbatim. S: the same build, the stride tables, then the stride kernel. Both start from code
lengths, so construction is in both times. `free` rows leave out the stride tables' construction and
are ceilings, never candidates.

**Predictions.**
1. Census: chain steps on Wikidata fall by 10-18% at B=12, 5-9% at B=11.
2. Chain cycles a symbol (7 a step, plus 1 a refill, 3 steps a refill at B=12) fall 8-14% at B=12.
3. Stride construction costs 2-5% of A's Huffman time.
4. Paid Huffman time 0.93-0.98 of A on Wikidata; text within 0.95-1.00; records and random
   unchanged (their single-symbol books take no stride table).
5. On a 32 KiB L1d (the i9) the added lines take back part of it; Callgrind D1mr rises.

**Rules.**
- Stop before a kernel if the census chain-cycle reduction on even Wikidata blocks is under 5% at every B.
- KEEP only if, in both the default and the 32-byte branch-aligned build, the median of 15 paired
  rounds of paid S/A is <= 0.970 on odd Wikidata blocks, <= 1.000 on text, and <= 1.010 on records,
  random, runs and pattern. The variant is chosen on even blocks only.
- Exactness first, else void: symbols, `256` positions, result and end bit position equal A's on
  every block, and on 4,000 malformed cases a corpus (truncation, flipped bits, swapped selectors, no
  end).
- A KEEP goes to a production port and an i9 recipe; nothing here is i9 evidence.
- Budget: this session, one VM, at most three kernel variants after the first.

## Addendum 1 (after S1's development timings, before S2's)

S1 is exact, takes 19-20% fewer chain cycles by the census and is slower: 1.028-1.048 on even
Wikidata blocks and 1.026-1.076 on text. Two diagnostics that keep positions and write wrong symbols price the
parts: D1 (the stride chain alone, no root read, no store) is 0.970 / 0.948 paid, D2 (the first
root read only) 0.979 / 0.966. So D1 is the ceiling of any spelling beside this chain, and S1's
second root read costs more than the chain saves.

S2, the second kernel: the same tables; the steps' bit counts leave the loop as one packed sum
where the refill allows it, and the gate admits every book with a first code of 2 to 5 bits (S1's
turned away 4- and 5-bit ones). D1 is widened with it. If the widened D1 is above 0.950 paid on even
Wikidata blocks, no spelling can reach 0.970 with margin and the investigation stops there without
reading the odd blocks for a KEEP (they are read once to record the size of the loss).
