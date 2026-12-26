# A1: structure first, labels late, ranks last (draft; attacked, priced at 497-571 k and superseded, see wave1-verdicts.md)

The shipped front does everything for one literal, then the next: find it, measure its run, move the list, append. All
of it is serial in shape though only two small parts are serial in fact: the list's state and the running rank. A1 splits
the block's literals into windows of 64 and does each part for a whole window, in the form that suits it.

**S, structure.** 32 symbols at a time: from each literal's next 5 symbols (unaligned loads, two 16-entry `vpshufb` tables of two
base-3 digits each) its width 1..16, or 0 with a strip mark if the run is longer. Compact (symbol, width) of the literals
with a 256-entry table of 8 x u16 shuffles. No branch on the data. About 3.2 slots a literal.

**L, labels in token space.** Neighbouring literals are different bytes, so after two moves the list's first two entries are
exactly the two labels. A table of 256 permutations (4 KiB) of a 16-entry list indexed by (min(r1,16), min(r2,16)) does two moves in one
`vpshufb`; class 16 (rank 16 and up, "deep") shifts the list and leaves a hole. The list does not hold bytes. At a window's
start it holds the tokens 0..15; a hole at literal j takes the token 16 + j, or-ed in. So labels come out as tokens, two a step,
without knowing any deep byte. For a pair: load offset 1, shuffle 2, token load and or 2, store labels 1, store list 1 = 7 slots, 3.5 a literal.
Then the deep literals of the window (15% of literals) alone, in order: the token that fell off the list's end just before (from the stored
list of the pair before; the second of a pair needs entry 14 or 15), its value, the byte `rest[r - 16]`, the move in `rest` (16 entries in a
register; rank 32 and up in a slow call), `value[16 + j] = byte`. About 15 slots each, 2.4 a literal. Then tokens to bytes, 32 at a time:
five or six `vpshufb`: 0.7 a literal. Window prologue 0.4, one mispredict a window for the deep loop's count 0.9, rank >= 32 mispredicts 1.1.

**Q, queues.** Each literal: label, cursor of its byte, one 32-byte store of ranks, cursor += width, rank vector += width.
A strip has width 0: it stores and moves nothing, and no branch asks. Queues are flat, one long lazily touched region for each byte (no chunk, no
link, no end test; the only check is on the window's total). Each cursor is logged; the window's strips are then read off
the log in a loop of their own. About 9.5 slots a literal, plus 1.5 for strips and 1 for the window.

| | shipped | A1 |
|---|---:|---:|
| slots a literal | 35 + mispredicts 6 | about 22.5 + mispredicts 3.5 |
| model cycles a block | 801 k | 420 k (380-500 k) |
| i9, x4, ten workers | | about -55 to -75 core-ms, -5 to -7 ms of 125.8 |

Failure and limits: more than 21 digits, too many rows, the primary row inside a strip, a 2^16 crossing: window-level tests,
slow path for that window. Symbol 256 present: declined as now.
