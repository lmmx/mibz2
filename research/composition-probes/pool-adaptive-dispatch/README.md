# The whole-block pool, size-gated and first-touch: §2c screen (successor to #3317)

Investigation `decoder-composition--pool-adaptive-dispatch`. Owner decision of 14 December 2026
(#3336): "Recover the whole-block pool where justified through proportionate adaptive dispatch.
Its text regression is materially larger relative to its production Wikidata gain, so do not
treat it as equivalent to the other two cases. Preserve every historical benchmark verdict. …
Reuse applicable physical evidence and independent reviews. Avoid repeating measurements merely
to obtain a different verdict." Target: 0.5.27 at the earliest. Not on 0.5.26's path.

**Status:** registration frozen before data (14 December 2026). No data of this screen exists.
#3317's BLOCK (`bench-pool-dispatch-i9`, readback #3330) stands. This is a distinct candidate and
a distinct registration, not a rerun.

## What changed from #3317, and why (from evidence already on record)

1. **The pool's output is assembled first-touch.**
   - *Evidence:* under the whole-`Vec` contract, #3317's pool kept only −7 ms of the −24 ms it
     had shown with lent blocks (#3296). The serial copy into one fresh `Vec` took the rest.
     First-touch (#3294) moves exactly that copy's page faults off the reader, and is now the
     shipped path.
   - *Change:* the pool's chain is now a pull cursor (`pooled::Chain`) feeding `whole::assemble`
     (`pooled::decode_pooled_whole`). Each block's buffer goes back to the pool once copied.
   - *Why it is required:* the release review (`docs/journal/2026-12-14-release-0526-review.md`)
     puts first-touch at about 1.275 of 0.5.25's Wikidata throughput and #3317's pool at 1.062.
     An uncomposed pool would lose to the shipped path wherever it ran.
2. **The pool runs only from 8 MiB of input** (`parallel::POOL_MIN_INPUT`), still only at the
   i9's unpinned cell from ten threads (`pool_workers`, unchanged).
   - *Evidence:* the pool was slower on #3317's 1.19 MB text input at 10 and 20 threads, and
     faster on the 11.9 MB Wikidata ×1 (#3317, #3296) and the 47 MB ×4 (#3296).
   - *Choice:* the line lies between the largest input measured slower and the smallest primary
     input measured faster.
   - *What is left out:* the 1.77 MB i9 random guard (a small secondary gain, 0.96, in #3317),
     which falls below the gate, rather than claiming it.
   - *Not inferred:* why the pool lost on text (about 1.4× CPU) is not known, so the gate does not
     assume the loss is only about size.
3. **Fallback is unchanged in substance.** Anything the chain does not accept drops the
   assembled part, and the input is decoded by `decode_parallel_stream`, the shipped first-touch
   path, so the output and every error are its own. `pooled::tests::the_dispatch_stays_exact`
   checks this:
   - the first-touch pool directly, at 1, 2, 4 and 9 workers, with and without false
     candidates every 97 bits, on 12 inputs: whole, two streams, trailing garbage, trailing
     header, truncated, cut mid-block, empty, header-only, and 4 bit flips;
   - the dispatch at the gate, just below it, flipped and truncated at the gate, at 10 and 20
     threads;
   - every machine refusal of `pool_workers`.
4. **Safety and memory.** `src/pooled.rs` is `#![forbid(unsafe_code)]`, and no `unsafe` is added,
   so B5 does not apply. Memory: the pool's window (4 blocks a worker, 9 workers) plus
   first-touch's bounds, `max(4 × input, 1 MiB)` reserved and at most 4 MiB touched ahead. Both
   are already reviewed (#3317, #3294).

## §2c screen (frozen before data)

**Question.** On the i9, does `decode_parallel` with the size-gated first-touch pool beat the
shipped `decode_parallel` (first-touch) on large primary inputs without a primary loss, including
on text above the gate?

**Recipe** `bench/cooperative/bench-pool-adaptive-dispatch-i9.json` (schema 2,
`transfer-confirmation`). One `ab` is built at the pin, so both arms share the decoder.
- `mibz2-dp-stream` is `decode_parallel_stream`, the shipped first-touch path.
- `mibz2-dp-gated-10-8388608` is the candidate's public `decode_parallel`. It refuses any run
  whose dispatch is not "pool at ≥10 threads on ≥8 MiB inputs, stream decoder otherwise". The
  check reads only the thread's build record after the decode, never the machine. #3317's arm
  read sysfs and cost about 1 ms of A/A drift.

**Files:**

| file | size | relation to the gate |
|---|---|---|
| `corpora/wikidata.bz2` (×1, primary) | 11.9 MB | above |
| `pool-adaptive-dispatch/corpora/text-x8.bz2` (primary) | 9.5 MB | above |
| `a6b-aos6fp-ship-i9/corpora/text.bz2` (primary) | 1.19 MB | below: A/A guard |
| `pooled-division/corpora/random.bz2` (secondary) | 1.77 MB | below: A/A guard |

`text-x8.bz2` is #3317's losing 1.19 MB text stream concatenated eight times, a valid
multi-stream file (SHA-256 `7525a065…942de5`, output hash `826eacf18008d332`), so the text
regression is tested where the gate lets the pool run.

**Protocol:**
- threads 4 (dispatch off everywhere), 10 and 20 (Python's default on the i9);
- `--unpinned --settle 2 --prespin-ms 100 --sysfs-state`, with #3317's settle and regime keys;
- 2 batches × 8 rounds, 384 runs, about 16 minutes; `batch_seconds` 900, `budget_seconds` 1800.

**Scorer** [`score.py`](score.py) is #3317's frozen scorer (itself #3294's), with the arms and
`EXPECT` changed and `text-x8` added to the primary corpora. No new threshold.

**Validity.**
- `verify_grid` passes;
- every run carries its file's hash, so a refusal fails validity;
- the plan equals the recipe;
- the carry test holds;
- both batches complete.

Otherwise the screen is INVALID: no conclusion, and no unchanged rerun.

**Verdict, in order (frozen):**
1. **BLOCK:** a primary cell is slower beyond noise.
2. **NOT-ESTABLISHED:** no primary cell is faster beyond noise.
3. **OWNER:** random is above 1.10.
4. **DEFER:** random is in (1.05, 1.10] without its exceptions.
5. **WEIGH-MEMORY:** VmHWM is above 1.10, weighed under amended rule 4.
6. §2d's CPU weighing is reported.
7. Otherwise **SCREEN-PASS**.

Below-gate and 4-thread cells are A/A controls. A "loss" there is instrument drift, and BLOCK
treats it conservatively.

**After the verdict:**
- **SCREEN-PASS or WEIGH-MEMORY (weighed):** the candidate proceeds to CI's paired bench at the
  exact integration head, an independent C6 review, and a release in 0.5.27 through the ordinary
  gates. That paired bench checks the Wikidata 1T cell flagged on #3317 (+3.9% on `BzReader`).
- **BLOCK on text-x8:** the pool does not take large text either. The gate is not raised to
  chase a pass. The next step is a distinct mechanism: the cause of the pool's text CPU cost.
- **BLOCK or NOT-ESTABLISHED on Wikidata:** the first-touch pool does not beat first-touch, and
  the dispatch is dropped.

## Review correction before data (review 6332498551)

The corpus sizes above are the i9 files' own: text 1,191,795 bytes and random 1,774,781 bytes.
The 2.4 MB and 7.1 MB figures belong to CI's corpora. The `POOL_MIN_INPUT` doc comment in
`src/parallel.rs` at the candidate still says "2.4 MB text" and "7.1 MB random guard". It is
corrected at the integration head, not here, so that the candidate's pinned `src` (and the
carry test) are unchanged. The gate's value and logic are unaffected.

## Before data (cloud container, 14 December 2026; not evidence)

- `cargo test --release` (full suite) passes. That includes `pooled::` with the new direct
  first-touch-pool and size-gate checks, the updated `parallel::plan_tests` and
  `tests/service_default.rs`, where inputs below the gate keep the stream decoder.
- `cargo clippy --all-targets --all-features -D warnings` is clean, and `cargo fmt --check` passes.
- An `ab` smoke on a 4-vCPU VM (not the i9, so the pool never runs): `text-x8` gives
  `826eacf18008d332` on both arms, and `mibz2-dp-gated-2-8388608` is refused on it as
  registered.
- `cooperative.validate` and `coop_measure.validate_measure` accept the recipe.

## Results

None yet.
