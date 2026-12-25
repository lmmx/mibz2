# literal-gap-packets: registration (frozen before any timing)

Investigation `decoder-composition--literal-gap-packets`, pin `89bf5174`. Local, research only. No `src/` change.

## Question

81.6% of tour codes are one-byte words (about 10% of the bytes). The shipped kernel (PB6) spends one
11-instruction dispatch on each. Can the chase emit, in the same 32-code flush that already writes the
tape, a stream that lets the spell dispatch once per *non-literal* word, and is chase + spell cheaper
when that stream is paid for?

## Representation

- The tape is unchanged: 256 `u16` codes a page.
- Beside each page, `pos`: the page positions (`u8`) of its **stops**. A stop is a code >= 256, or the
  last code of a 32-code flush (so also the last code of a page and of a segment).
- One packet = spell the stop's word, then copy the literals up to the next stop. A gap is at most 31,
  so one unconditional 32-byte store covers it. There is no gap branch and no mask loop.
- The serial chain is `dst += width[code] + (pos[i+1] - pos[i] - 1)`: loads that do not depend on `dst`.
- LONG keeps the shipped test and copy. RLE1 edits are already in the dictionary (`edited_length`), whose
  codes are >= 256; the 256 literals stay unedited. A byte-exact check over every block covers this.

## Closest prior attempts, and what differs

- `spell-literal-prefix` LLP16 and `spell-xmm8`: find each literal prefix at spell time. The cursor
  depends on compare, movemask and tzcnt (about 15 cycles in series). Here the cursor is `i += 1`.
- SWAR4: a near 50/50 all-literal branch. Here no branch separates literals from short words.
- P0/P3-P5: per-16-code mask and `tzcnt` loop with an unpredictable trip count. No mask is consumed here.
- PB2-PB4: a second pass over all codes to compute destinations. No destination is computed here.

## Arms

- `S`: shipped chase and shipped spell, as they are.
- `O` (oracle): the packet spell with `pos` supplied free.
- `C` (paid): the packet spell, with `pos` written inside the chase's flush.
- `L` (paid, only if `C` misses its gate for reasons of the per-packet pack): literals packed once at
  flush into a byte lane, with compressed stop codes replacing the `u16` tape.

## Rules

Real links and dictionaries of all 233 Open Wikidata blocks; one pinned core; interleaved arms in rotated
order; 15 rounds; default and JCC-32B builds; ratio of paired rounds, median. Exact bytes on every block
is a precondition for any time.

1. **Oracle:** go on only if `O / S` for the spell is at most 0.90 in both builds.
2. **Paid:** go on only if (chase + spell) `C / S` is at most 0.97 in both builds, each with at least
   12 of 15 rounds below 1. The flush, `pos` memory and page ends are inside the timed region.
3. **Whole decoder:** only after 2, in a scratch worktree: `decode_parallel` at 1 and 4 threads, at most
   0.99 with a paired interval that excludes 1.

A miss at any gate stops that arm. Budget: at most four paid variants and two hours of machine time.
AVX2 only: the workstation (Comet Lake) has no AVX-512, so no arm may use it even though this VM can.

## Predictions

- Stops are 21% of codes (18.4% words + forced ends).
- `O / S` = 0.75. `C / S` on the sum = 0.95.
- Ceiling: 21.7 M one-byte codes at the i9's 0.52 ns are 11.3 ms of 267 ms CPU, 4.2% of a decode if they
  were free. I expect at most 1-2% to survive, so gate 3 is the likeliest place to stop.

## Amendment 1 (before any whole-decoder timing of the packet arm)

`decode_parallel` reached `Program` on 0 of 233 blocks here: the direct route needs more physical cores than
this VM has. Those two runs compared the shipped path with itself (4 threads 0.9988 [0.984, 1.008]; 1 thread
1.037 [0.956, 1.091]). Gate 3 therefore calls the route's own entry, `placed::contiguous::budget::
attempt_budget`, at 1 and 4 workers and requires 233 packet blocks. Thresholds are unchanged. Units are
S C C S in one binary; the interval is the order-statistic 95% interval of the median unit.

## Amendment 2 (after arm C's whole-decoder result, before building arm E)

Arm `C` misses gate 3 and stops: 4 workers 1.029 [1.003, 1.045] default, 1.021 [1.006, 1.041] JCC-32B; 1 worker
null. It spends about 8 ms more *user* CPU a decode at 4 workers with only ~600 more page faults, although the
isolated chase + spell saves 4%. Hypothesis: the direct route spells a block after others have been decoded, so
its tape is cold, and a separate `pos` array adds lines at an unrelated address for every 512-byte page. The
isolated probe spells straight after the chase and cannot see that.

- **Diagnostic (no gate):** the probe's `defer` mode chases 8 blocks, then spells them.
- **Arm `E`, in-band packets (paid variant 3 of 4):** when a block has at most 4,096 codes, a stop's own `u16`
  carries the gap to the next stop in its top four bits. Stops are the codes >= 256 and code 0 of every 16, so
  each gap is at most 15 and is known inside one flush. No added stream, line or allocation; the tape keeps its
  size. The cost: the cursor now depends on the loaded code (load, shift, add).
- Gates 2 (now in both immediate and `defer` modes) and 3 apply unchanged. Prediction: isolated 0.97, `defer`
  0.96, whole decode 0.99-1.00, so it more likely than not misses gate 3.
