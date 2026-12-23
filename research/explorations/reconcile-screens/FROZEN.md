# Frozen before measurement (reconcile-screens)

Committed before any measurement below ran. Claim `reconcile-screens` (owner direction, 18 December
2026, tier 3): settle three disagreements between Neon (rounds 1 and 2,
`docs/journal/2026-12-18-neon-projected-ideas*.md`) and #3661
(`docs/journal/2026-12-18-projected-ideas/`), rerunning both methods side by side at one pin on
the same blocks. No new mechanism is built; frozen verdicts in both journals are not edited.

**Pin.** Decoder at master `e1f06c29500b91aaffcb96991ea312517b7a12c8`. Walk recordings at
`9a5bb2f5` (the cache-distillate recorder's pin, used by both sessions). Corpus
`corpora/wikidata.bz2`, SHA-256 `82f65ace…` (431 blocks, 209,700,196 bytes), built by
`bench/wikidata.py` from `bench-data`. Research VM, 4 vCPUs, one thread pinned (`taskset -c 2`).

**Disclosure.** Before freezing, the committed #3661 tables were read and pooled
(`results/bwtsearch.tsv`, `results/settleprice.tsv`) and the projector source was read. Those
arithmetic facts are stated as such below and are not predictions; the predictions are about the
reruns at this pin and the reconstructed Neon arms.

## (1) Backward search on the BWT: 2.98x faster against 0.863 of decode

Already known from #3661's committed table: pooled over 431 blocks, scan 57.9 ms, `mtf` 115.5,
rank vectors 149.3 (one full-length bit vector per distinct byte of the four patterns: twelve
bytes), search 0.4, `decode_block` 307.3 (all minima of 5). 0.863 = (mtf + rank + search) /
decode_block, scan excluded from both sides. Neon's 185.6 ms is scan + `runs::front`; its
553.7 ms "full decode" is not defined in its journal and its probe is not on master.

Predictions at this pin, one thread:
- **P1a.** scan + `runs::front` and scan + `mtf` are within 10% of each other (both measure the
  same front end); both lie in 150–200 ms.
- **P1b.** Neon's 553.7 ms is not min-of-5 scan + `decode_block` (≈365 ms in #3661). The
  candidate it best matches is a whole-file single-thread public decode timed as a single run or
  median (`mibz2::decode` or `decode_parallel(_, 1)`), 1.3–1.7x the min-of-5 per-block sum.
  If no candidate lands within 10% of 553.7 ms, say so and report the spread.
- **P1c.** The rest of the gap is the numerator: #3661 charges rank vectors for twelve bytes and
  four patterns; Neon charges a query-alphabet checkpoint table for one query, reported apart
  (54–69 ms) and not inside its 2.98x. Reconstructed Neon arm (sampled checkpoints over the run
  records, one query's alphabet, rank by scanning records from the nearest checkpoint): per
  query, front + checkpoints + search over `decode_block`, scan excluded as in #3661's frozen
  contract, lands in **0.40–0.70**; with the scan included on both sides, 0.50–0.75. Either way
  neither "2.98x faster" nor 0.863 is the like-for-like single-query figure.
- **P1d.** Both backward-search counts equal each other on every block and pattern (same string
  L); against the decoded output they differ only by RLE1 count bytes and the rotation wrap, as
  #3661 found (newline +111). Neon's "exact" holds only for its query bytes' occurrences outside
  RLE1 runs.

## (2) Two walks interleaved on one core: +1.1% against −22.6%

Already known from the projector source: `projectors latency LOG_A LOG_B --cores 1 --interleave Q`
(Neon A9) interleaves the two logs only inside the **cache** simulation (`cache::run`); the
latency projector then replays **each log separately** (`for l in logs: latency::project(l)`),
so the two walks' dependence chains never share the replay window. #3661's `xform zip` writes one
merged log (one record of each in turn, dependences remapped), whose single replay sees sixteen
chains; its baseline `xform cat` is the two logs one after the other in one log.

Predictions on recorded blocks 85 and 87 (i9 model, warm `--passes 2`, stream prefetch):
- **P2a.** Neon's command reproduces about +1% (per-log estimates 0–4% above the same two logs
  projected without interleaving): cache interference only, no overlap by construction.
- **P2b.** #3661's zip/cat ratio on 85+87 lies in 0.73–0.86, as in its 116-pair table.
- **P2c.** In a merged log at Neon's quanta (records of each block in turns of Q), the gain
  shrinks as Q grows past the load window: Q = 64 retains less than half of the Q = 1 gain;
  Q = 512 gives 0.95–1.02. So the disagreement is the projector wiring first and the quantum
  second; neither baseline is wrong, Neon's arm cannot express the gain.
- **P2d.** Whichever ratio stands, as a share of a decode it is below the 8.5% floor (#3661's
  ~5–6% of a decode).

## (3) Settlement plus CRC: 0.075 ns/B against "36.5 µs a block, too small"

Already known from #3661's committed table: 36.5 µs is the mean over all 431 blocks; the 197
blocks of 13–1,000 bytes average 0.07 µs; the 234 larger blocks average 67.1 µs (median 62.3);
CRC alone 43.4 (42.4). 0.075 ns/B is total settle time over total bytes. Both figures describe
one dataset; 36.5 µs is not the per-Open-block figure.

Predictions for the rerun at this pin:
- **P3a.** Per full block (n = 900,000): settle 55–72 µs, CRC alone 38–48 µs; all-431 mean
  32–40 µs.
- **P3b.** #3661's per-8-KiB-piece timer (two `Instant::now` a piece, 110 pieces) inflates the
  block figure by at most 6 µs; timing the whole block's pieces in one interval moves it by less
  than 10%.
- **P3c.** Against the residual the latency projector misses (measured 2.49 ns a row + 71 µs
  against predicted + 6 µs: about 65 µs a full block), settlement's measured time is 85–110% of
  the residual, not "half". Because the frozen prediction was `max(t_mem, t_ins)`, settlement's
  instructions can be hidden under `t_mem`; the share is stated as time, with that caveat.

## Rules

R4 alignment build (`-C llvm-args=-x86-branches-within-32B-boundaries`) is run beside the
default for (1) and (3), the only measured arms. R5: Cachegrind Ir per output byte is reported
for the measured routes of (1) where Valgrind runs in budget; the VM has no hardware counters.
No reruns to change a verdict. Budget: under 60 minutes of VM time in all.
