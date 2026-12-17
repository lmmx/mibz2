# x4-dig joint-reading: results (lens 5, run 20261217T204856Z-ac351a)

Branch `research/x4-dig-joint-reading`. Research only: nothing in src/, no i9 or queue spend.
Baseline v0.5.33 (3271d52f), staged by `stage.py` (git archive, then timers and a record/replay
oracle). Corpus corpora/wikidata.bz2 (SHA-256 82f65ace…29915) x4 = 838,800,784 B. The timed call
is the #3481 direct placement (`placed::contiguous::budget::attempt_budget`), which
`decode_parallel` runs on the i9 cell; its i9-only admission declines on this VM, so the driver
calls it directly (as the 17 Dec ledger did). Every timed round's output is compared byte for
byte with `mibz2::decode_parallel` (all rounds exact). In-API core-ms = process user+sys
(getrusage) around the call. VM: 4 vCPU Xeon @ 2.10GHz (48 KiB L1d, 2 MiB L2), W=4.
Builds: default `cargo build --release`, and JCC-32B (`-x86-align-branch-boundary=32
-x86-align-branch=fused+jcc+jmp`). Paired runs: 7 cycles, each (build, arm) a fresh process
of 3 rounds (round 0 discarded, median of rounds 1-2), arm order reversed on even cycles.

## Round 1: oracle ceilings (results/ceilings-w4.txt, score in ceilings-w4.score.txt)

Oracle arms replay each block's own recorded symbols (H: Huffman read skipped) and/or run
records (F: `runs::front_compact` skipped) by zero-copy swap; C also skips the candidate
search. Medians, paired ratios vs `none` [min, max] over 7 cycles:

| build | arm | in-API core-ms | core ratio | API ms | API ratio | core saved |
|---|---|---:|---|---:|---|---:|
| default | none | 1813.8 | 1 | 462.6 | 1 | -- |
| default | H | 1601.8 | 0.884 [0.875, 0.908] | 409.7 | 0.888 | **11.6%** |
| default | F | 1685.9 | 0.933 [0.895, 0.989] | 432.8 | 0.935 | **6.7%** |
| default | HF | 1440.7 | 0.796 [0.777, 0.828] | 368.0 | 0.801 | **20.4%** |
| default | HFC | 1416.7 | 0.795 [0.765, 0.803] | 360.0 | 0.796 | 20.5% |
| JCC-32B | none | 1823.2 | 1 | 467.0 | 1 | -- |
| JCC-32B | H | 1611.3 | 0.880 [0.859, 0.912] | 413.7 | 0.885 | **12.0%** |
| JCC-32B | F | 1649.2 | 0.919 [0.871, 0.930] | 423.7 | 0.924 | **8.1%** |
| JCC-32B | HF | 1441.7 | 0.791 [0.736, 0.846] | 367.2 | 0.786 | **20.9%** |
| JCC-32B | HFC | 1403.9 | 0.776 [0.732, 0.809] | 357.7 | 0.769 | 22.4% |

Stage timers in `none` (thread CPU): Huffman 218-220 ms (12.0%), front 166-169 ms (9.2%).

Readings:
- **Every MTF/RLE2-only mechanism is capped below 10%**: the front-free oracle saves 6.7% /
  8.1%. Even crediting the front's whole timer (9.2%, i.e. ignoring that the oracle's replayed
  records arrive cold), it stays under 10%. This kills SP's overlap (it can hide at most the
  shorter chain, the front), FF (fold), CF, DC and LB as standalone 10% levers.
- **Huffman-only mechanisms are capped at 11.6% / 12.0%**: reaching 10% would need ~85% of the
  Huffman read removed or hidden. Only NX (hiding Huffman under another stage) has headroom in
  principle.
- **Joint ceiling 20.4% / 20.9%** (super-additive by ~2 points: in H alone the front reads a
  cold replayed SymBuf, +10 ms front; in F alone construction reads cold records). A joint
  mechanism must remove about half of both stages' work to reach 10%.
- Candidate search: HFC - HF = 0.1% / 1.5%, within noise; no lever.

## Round 1: NX mechanism probe (can Huffman hide under the spelling stage?)

NX is the only listed mechanism whose stage ceiling clears 10% (Huffman-free 11.6/12.0%), but
only if nearly all of the Huffman read hides under another stage. `stage_nx.py` measures how
much *can* hide in the shipped spell loop (`Program::emit`/`spell`, ~21% of core-ms): a
synthetic chain with the shipped fast path's shape (10-bit peek into a 4 KiB u32 LUT, K<=3
packed 4-byte store, shift, an unconditional MSB-first refill every 4 lookups; 64 KiB private
stream and ring) is run for each program block's real lookup count (symbols / 2.08), either
after the block's spelling (S) or threaded through the spell loop's 16-code groups (I: a fixed
number of 4-step batches a group, remainder after). Output untouched and checked exact.

Run 2 (results/nx-overlap-w4-r2.txt, 9 paired cycles x 4 timed rounds; deltas vs none, median
[min, max]; `finish` = thread-CPU around the program finish, where S/I add their work):

| build | arm | finish delta ms | in-API core delta ms | hidden (S-I)/(S-none), finish timer |
|---|---|---:|---:|---|
| default | S (standalone) | +159.5 [154.0, 176.0] | +163.2 | |
| default | I (interleaved) | +123.1 [93.3, 135.9] | +133.0 | **0.24** (per-cycle median; S-I 37.7 ms [25.3, 66.1]) |
| JCC-32B | S | +162.0 [142.9, 191.2] | +169.4 | |
| JCC-32B | I | +118.9 [107.6, 143.3] | +112.9 | **0.27** (S-I 41.7 ms [14.7, 83.6]) |

Calibration: the synthetic chain costs ~160 ms where the real Huffman read costs ~225 ms
(0.7x), so the per-group load is below the real one; the hidden fraction is if anything an
upper bound. Run 1 (3-round processes, results/nx-overlap-w4.txt) agreed in sign but was too
noisy on whole-process core-ms to read (host contention; paired deltas -100..+650 ms).

**Verdict NX (spell-loop host): dead.** The spell loop hides only ~25% of a Huffman-shaped
chain: 0.25 x 12% = ~3% of in-API core-ms at best, before paying a resumable Huffman decoder
(state spilled across ticks), a next-block-before-finish schedule and a second live symbol
buffer. **Killing cost:** the host loop is itself issue- and branch-bound (the per-group
`while mask != 0` loop mispredicts and squashes younger interleaved work; stores compete), so
it has about a quarter of a Huffman chain's cycles free.
