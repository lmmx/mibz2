# Frozen contract: bitmaps built as Huffman flushes

Written before any timing. Research only: no edit to `src/`, no queue row.
Code pin: `c92ce3b1` (#3940's head: 0.5.35, #3628 and `front-ranks`), so both fronts are in one tree.

## Question

Pass 1 of the MTF front rereads every symbol from `SymBuf` to build two bitmaps. Every staged chunk
(about 1,000 symbols, in L1) is already copied into `SymBuf` when it fills. Can the bitmaps be built
there, so that the front has no Pass 1? And how much could any handoff save on `front-ranks`, whose
front writes neither run records nor Open's first pass?

This differs from the closed attempts in where the work goes. `rle2-bitmap-huff-scanner` built the
bitmaps inside each lookup. `F1` (`fused-huff-rle2-mtf-acquisition`) ran the front a chunk at a time.
Here the lookup loop is unchanged, the front's walk is unchanged, and no table entry is wider.

## Arms

Each arm is a block from its header to a finished front. `R` arms use `front-ranks` (blocks it
accepts), `S` arms the shipped record front.

| arm | Huffman | front |
|---|---|---|
| `S`, `R` | production | production |
| `SF`, `RF` | production loop; the flush also writes the bitmaps | production without Pass 1 |
| `RC` (ceiling) | production loop, chunks discarded | `R` without Pass 1; symbols and bitmaps supplied |
| `RP` (ceiling) | as `RC` | `R` with one supplied `(rank, width)` pair a literal, no bitmaps, no walk |
| `W` | | the whole one-thread block worker |

`RF` pays for everything it does, bitmaps on blocks that end up declining included (`fallback` rows).
The ceilings are not charged for what they are given.

## Rule

1. **Exact first:** both bitmaps word for word, every front output, symbols, side list, block-end bit
   and error, on every corpus block and on damaged input. Any mismatch voids the timing.
2. **Mechanism:** `RF/R` paired median at most 0.970 on Wikidata's accepted blocks, `SF/S` at most
   1.000 on text and at most 1.005 on the Huffman stage of `random` and `records` (which never read
   the bitmaps), in both builds (default and JCC-32B).
3. **Ceiling:** if `RP` saves under 1% of `W` in both builds, or `RC` under 1%, that class of handoff
   stops on this route whatever the kernel does.
4. PASS needs 2, and `RF` saving at least 1% of `W`. Then it goes to a production change after #3940.
   Otherwise STOP. One justified repair of the flush kernel is allowed, with its reason recorded
   first.

15 rotated rounds after one discarded, one pinned core, on a VM. Prediction: `RC` 0.3-0.7% of `W`,
`RF` at or under half of that, so STOP; the reason to build it is that the earlier estimate charged
bitmaps from Huffman 18-19 ms, which does not apply to a flush.
