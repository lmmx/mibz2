# The cost the x1 corpus cannot show: refused blocks and repeated construction

Investigation `decoder-composition--shared-cache-residual`, 23 December 2026, from `0164e72d`
(v0.5.35 source). VM and cache model only; no i9 run. No `src/` change here: the change is two
patches in this directory, for `open-build-once`. Predictions and every frozen rule, with their
misses: [PREDICTIONS.md](PREDICTIONS.md).

## Result

- **What the model misses.** Every full block of the benchmark Wikidata corpus (233 of 233) takes
  Open. In 3,532 distinct Wikidata blocks, 32 full blocks (1.2%) are refused by an admission cap
  set in November and go to the older fallback walk, at 2 to 3 times Open's cost. The cost map is
  calibrated on x1, so it has no such block and no price for one.
- **What the decoder repeats.** When Open is admitted but its program cannot be captured, the
  finished permutation is thrown away and built again, up to three times for one block. This
  happens today on source code, JSON and similar data.
- **The change.** Walk the construction already in memory (`build-once.patch`), and admit to
  0.30 n retained rows instead of 0.27 n (`cap-030.patch`).
- **Measured, one VM core, bytes exact.** Build-once: declined blocks cost 0.79 of shipped
  (median of 8, worst 0.87). Both: the 11 refused Wikidata blocks held out from the choice cost
  0.50 (53.2 to 26.5 ms), and 9 changed blocks of other data 0.64 (median, worst 0.83).
- **Not established.** A whole-call gain. By its frozen rule the 0.30 cap **failed** round 5 on two
  corpus totals (below). The four-worker runs cannot decide: their A/A control reads 0.951.
  The i9 has to.

## How it was found

The i9 bundles were read first. `decode_parallel` on 1,200 distinct blocks costs 1.79 times x4's
user CPU a full block (1,967 ms over 948, against 1,080 over 932). On this VM, whose L2 is eight
times larger, the same ratio is 1.13. The i9 also counts 383 M L2 misses against 211 M, and 5.96
and 9.53 bytes of L3 misses a decoded byte, for 1 byte of output.

The first explanation was wrong. If finished output evicted the workers' scratch, a reused
destination should have cut the misses; that arm turned out not to test it, and the model's x1
traffic (2.38 B a byte) was under the frozen floor. No eviction arm was run.

The model did show *where* distinct blocks miss (first 48 blocks of each kind, `results/cache-model.txt`):

| L2-sized cache (256 KiB), read misses a full block | x1 | distinct |
|---|--:|--:|
| Open's chase | 28,000 | 123,000 |
| fallback walk, refused blocks | none | 799,000 |

- **The chase** misses 4.4 times as often for about 1.75 times the rows, because its links
  outgrow the L2. The cost map prices a hop at one average (1.33 ns). At the map's own L3 hop
  price (4.45 ns), 90 M extra misses are about 400 of the 890 ms of extra user CPU. That is
  arithmetic on a model, not a measurement. The shipped chase already runs 12 lanes, so wider
  lanes are not a new lever. **Left open.**
- **The fallback** is 2.2% of the 1,200 blocks' bytes and 5.9% of their one-core block time. That
  is the part this record removes.

## One refused block

Block 133: 900,000 rows, 0.271 n retained, 0.162 n run records. The cap is 0.270 n. As shipped it
takes 7.42 ms on the fallback walk. Admitted, 2.32 ms.

## The cap alone is the wrong fix

Retained rows do not predict the outcome. Admitting more blocks inside the capture step alone gave
0.44 to 0.86 where the capture succeeded, and over 1 for almost every block where it was declined.
Declines come from the RLE1 dictionary edit, from too many codes, or from `2m > n`. In each case
Open was built and then abandoned:

| step in v0.5.35 | builds Open | then |
|---|---|---|
| `try_program` | yes | capture declined |
| `invert_and_unrle_runs` | again | settled walk may ask for a retry |
| `invert_runs` | a third time | walk |

A decline before any dictionary edit, or after its rollback, leaves the links and dictionary
intact. `capture` now says so (`Intact` or `Spent`), and an intact construction goes to
`Kernel::walk`, the walk `invert_runs` ends in. A decline after edits still rebuilds. No `unsafe`
is added or changed.

## Verdicts by the frozen rules

| round | arm | verdict |
|---|---|---|
| 2 | cap raised in the capture step only | 0.28 n at most: the next band's median is 1.07 |
| 3 | cap raised in both steps | none passes: at 0.30 the worst block is 1.20 |
| 4 | build-once | **holds**: median 0.789, worst 0.87, untouched blocks 1.002 |
| 4 | build-once and a cap of 0.33 or more | **closed**: worst block 1.47 |
| 5 | build-once and a cap of 0.30, fresh corpora | **fails** on corpus totals; every per-block condition passes |

Round 5 fails on `po2` (1.017) and `pyi` (1.034, with its A/A at 1.033). `po2` has no changed
block. Instruction counts, taken after that verdict, are equal to 2 parts in a million on `po2` and
`csvm`, and 2.1% lower on `pyi`, so I read both totals as clock noise. That reading was not
registered and does not turn the verdict into a pass. Guardrails are the i9's to decide, so the
cap goes there as its own arm.

## Checks

- Library suite, 326 passed and 7 ignored with `build-once.patch`, and the same with `cap-030.patch`
  on top (which updates the tests' pinned cap values).
- Both builds give `bzip2 -dc`'s bytes on 30 corpora. 648 one-bit damages: all refused by the direct
  route, which leaves the exact error to production.
- New test: two inputs that force an intact decline, with a counter proving the walk ran, equality
  with the rebuild path, and one-bit damage.

## For the i9

Arms: v0.5.35, build-once, build-once with 0.30. Wikidata x4 and 1,200 distinct blocks, fresh
output, 10 threads, with the usual guards. Expected before any data: distinct blocks 0.965 (0.95 to
0.985) with the cap and 1.00 without; x4 1.00 in both, since it has no refused block. The saving
follows the share of refused blocks: 21 in the first 1,200 blocks, 11 in the next 583, none in
the last 1,749. Over all 3,532 it is about 1.5% of one-core block time.

The three-arm harness at `0dab3963:research/composition-probes/direct-prefault-128k-i9` already
builds these two Wikidata corpora and runs three arms from one `ab` binary, so it needs new arms, a
new rule and a review, not a new instrument.

## Files

`harness/switches.patch` is the switched decoder used for rounds 1 to 5 (one worker only: its
hand-off flag is global). `harness/mk.sh` made the held-out corpora from files on the VM; they are
not kept, and their hashes are in `results/inputs.sha256`. `results/` has per-block minima for
round 5 (`block, bytes, retained rows, route as shipped, route with both, A, A again, both, once`).
