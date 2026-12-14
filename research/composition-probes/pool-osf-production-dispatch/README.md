# The whole-block pool in `decode_parallel`: §2c transfer screen and admission record

Investigation `decoder-composition--pool-osf-production-dispatch`. Owner direction of
14 December 2026 (#3311, item 1): take the whole-block pool with OSF (#3296, VALID
PORT-WITH-DISPATCH) by the shortest legitimate production path, with adaptive dispatch
where the evidence requires it.

**Status:** registration frozen before data (14 December 2026). No data of this screen exists.

## What ships (candidate `63fb7905`)

`decode_parallel`, and through it Python's `mibz2.decompress` at more than one thread, runs
the whole-block pool (`src/pooled.rs`, with nine workers beside the delivering caller)
wherever `StreamDecoder::new` would build the measured i9's unpinned cell from ten threads
(`UNPINNED_FROM_TEN`, eight lazy workers and a scanner thread). Everywhere else nothing
changes. That covers below ten threads, any pinned affinity, any CPU quota, other machines,
missing AVX2/CLMUL kernels and a forced plan (`parallel::pool_workers`, `POOL_WORKERS_FROM_TEN`).

- **Why this line.** In #3296 the pool beat the stream decoder only where the two had the same
  compute budget: at 10 threads asked, the stream ran 8 workers and a scanner, and the pool ran
  9 workers. There it took 0.8445 [0.8316, 0.8577] of the stream decoder's time on Wikidata ×4
  and 0.8051 on ×1, at 1.01–1.04 peak RSS. It lost at 4 threads (3 pool workers against 4
  stream workers and a scanner) and at 20 (19 pool workers against the stream decoder's 8).
  The dispatched pool is the measured 10-thread configuration whatever the thread count asked
  from ten up, so at 20 threads it is that decoder, not the 19-worker pool that lost.
- **Exactness.** The pool's chain hands anything it does not accept to
  `decode_parallel_stream`. That function is master's `decode_parallel` body, unchanged, and it
  never re-enters the dispatch. The output and every error are therefore the stream decoder's.
  `pooled::tests::the_dispatch_stays_exact` checks this on a simulated unpinned i9 at 10 and 20
  threads. Its inputs are whole, two-stream, trailing-garbage, trailing-header, truncated,
  cut-mid-block, empty, header-only and four bit-flipped. The test also checks every refusal of
  the predicate (1–64 threads, pinned 1–10, a quota, each missing kernel, a forced plan).
  `false_candidates_stay_exact` and `finder_matches_bitscan` now run in the default build.
- **Safety.** `src/pooled.rs` is `#![forbid(unsafe_code)]`, and no `unsafe` is added anywhere,
  so B5 does not apply. Its probes stay under `pooled-division`.
- **Allocation bound (§2 rule 4).** The output `Vec` reserves `4 × input`, as the shipped
  path does. At most `4 × 9` decoded blocks are in flight, the same per-worker window as the
  stream decoder's `SLOTS_PER_THREAD`, and the reuse list is capped at that window. The
  candidate list and per-candidate result slots are `O(blocks + false magics)`, a few words
  each. Nothing grows with time or without bound in the thread count, because the worker count
  is fixed at nine.
- **`BzReader`** reads a stream, not a whole input, and keeps the shipped decoder. CI's paired
  bench (the `mibz2` arm, `BzReader`, off the i9) is therefore expected neutral. The release
  §3.5 preflight measures `BzReader` too, so this screen is the only physical evidence for this
  path.

## §2c transfer screen (frozen before data)

**Question.** At the production head, does `decode_parallel` with the pool dispatch keep a
primary wall-time gain on the i9 against the shipped `decode_parallel` under the whole-`Vec`
contract that #3296 did not measure? Does it avoid a primary loss, and what CPU, memory and
secondary costs come with it?

**Recipe** `bench/cooperative/bench-pool-dispatch-i9.json` (schema 2, `transfer-confirmation`).

- **Matched by construction.** Both arms run in one `ab` built at the pin:
  - `mibz2-dp-stream` is `decode_parallel_stream`, master's `decode_parallel`.
  - `mibz2-dp-pool-from-10` is the candidate's public `decode_parallel`. It refuses a run whose
    dispatch is not pool-from-10, or where the pool fell back, so the screen cannot silently be
    A/A.

  Both arms read the file whole, decode it into one owned `Vec`, hash every byte, run in a fresh
  process each time and record their builds in the same thread-local way.
- **Affinity: `--unpinned`.** The dispatch is the unpinned cell. `--spread` would pin 10 threads
  to one CPU a core, which is the pinned 7-worker cell, so it would never dispatch.
- **Threads:** 4 is the A/A control, where the dispatch is off and both arms run identical code.
  10 is #3296's cell. 20 is `available_parallelism()` on the i9, the default for Python
  `decompress`.
- **Files and hashes:** #3294's: Wikidata `a8830caee5c511a6` (primary), text
  `fc777964fd9417b8` (primary; the pool on text has never been measured), random
  `bb2c86aa2b3fdab2` (secondary guard).
- **Protocol:** 2 batches × 8 paired rounds, 1 warmup, `--settle 2 --unpinned --prespin-ms 100
  --sysfs-state`, a 60 s settle and #3294's regime keys. That is 288 measured runs, expected
  near 13 minutes. The batch cap is 900 s, the total budget 1800 s and the investigation budget
  3000 s.
- **Dispatch** only at a pin where `git diff --quiet 63fb7905… <pin> -- src Cargo.toml Cargo.lock
  build.rs rust-toolchain.toml examples/ab.rs` holds.

**Scorer:** [`score.py`](score.py) is #3294's frozen scorer with the arms renamed, with no new
threshold.

**Validity.** `verify_grid` must pass. Every run carries its file's hash, so a refusal fails the
run. The plan must equal the recipe, the carry test must hold and both batches must complete.
Otherwise the screen is INVALID: no conclusion, and no unchanged rerun.

**Verdict, in order** (primary = Wikidata and text):

1. **BLOCK:** any primary cell's wall interval lies wholly above 1.
2. **NOT-ESTABLISHED:** no primary cell's interval lies wholly below 1.
3. **OWNER:** random's point estimate is above 1.10 at some thread count.
4. **DEFER:** random's point estimate is in (1.05, 1.10] without twice the primary gain at that
   thread count and without the random exception.
5. **WEIGH-MEMORY:** a VmHWM median ratio is above 1.10. It is weighed under amended rule 4
   against the bound above.
6. §2d's CPU weighing is reported at every primary gain.
7. Otherwise **SCREEN-PASS**.

A 4-thread cell outside parity is reported as A/A drift. Where it is not, it is scored like any
other cell.

**SCREEN-PASS never merges by itself.** Merging also needs green CI at the exact head, including
the full suite and fuzz-smoke, and CI's paired bench passing §2 rules 2–4. It needs an
independent C6 review of the change against #3296 and this screen, a ledger row and the
recorded §2d weighing.

**If BLOCK or NOT-ESTABLISHED:** the dispatch stays unmerged, the scope is recorded, and the next
step is a distinct mechanism, never a rerun. One such mechanism is the pool's sink feeding
#3294's first-touch assembly.

**Composition with #3294.** If whole-output first-touch merges first, `decode_parallel_stream`
becomes its assembly, and the pool's sink stays the plain append. Whichever lands second is
re-checked composed: by this screen re-pinned, or by the release's composed measurement
(owner direction: measure the combination, never assume it).

## Before data (cloud container, 14 December 2026; not evidence)

- `cargo clippy --all-targets [--all-features] -D warnings` is clean, and `cargo fmt` has been run.
- The full local `cargo test --release` passes. That includes `pooled::` (3/3),
  `parallel::plan_tests` with its two updated i9-simulation tests, and
  `tests/service_default.rs`. That file's `on` helper now accepts the pool at the unpinned
  cell from ten threads: there it builds no stream decoder, or exactly one when it falls back
  on bad input. The helper checks the pool's bytes and result against `decode_parallel_stream`
  on the same simulated machine, and that fallback decoder is the one the existing plan
  assertions check. This was a test-only commit after `63fb7905`, so the carry test still
  holds.
- An `ab` smoke on text at 2 and 4 threads, `--unpinned`, on a 4-vCPU VM (not the i9, so the
  dispatch is off): every arm gives `fc777964fd9417b8`, `mibz2-dp-pool-from-99` passes, and
  `-pool-from-2` is refused as registered.
- `cooperative.validate` and `coop_measure.validate_measure` accept the recipe.

## Composed screen (registered before data, 14 December 2026, after #3294 merged)

**Why.** #3294 (whole-output first-touch) merged as `87364978`. It changes `decode_parallel`'s
non-pool path, and with it the pool's fallback: `decode_parallel_stream` is now its first-touch
assembly. Its own §2c screen read Wikidata wall at 0.884, 0.795, 0.765 and 0.785 of the shipped
append path at 8, 10, 12 and 20 threads, but `--spread`, so at 10 threads pinned. #3296 measured
the pool at 0.8445 of the stream decoder at 10 threads, lent. Chaining those ratios cannot say
whether, from ten unpinned threads on the i9, the pool still beats first-touch, which is what the
dispatch would now replace. The first screen (`bench-pool-dispatch-i9` at `e7810b5b`, running
when this was registered) compares the pool with the old append path, so it does not answer this
either.

**Recipe** `bench/cooperative/bench-pool-dispatch-composed-i9.json`. It is
`bench-pool-dispatch-i9`'s plan byte for byte (arms, threads, files, protocol, budgets) except
`roles.candidate`, which is the merged candidate `14e62716` with both changes, and the note. At
that pin, `mibz2-dp-stream` is first-touch and `mibz2-dp-pool-from-10` is the dispatching
`decode_parallel`, in one `ab` build. The arm still refuses any run where the pool did not run
from 10 threads or fell back.

**Scorer** `score_composed.py` is the frozen `score.py`, rule unchanged, with `RECIPE` pointed
at this recipe.

**Decision for 0.5.26.**
- **SCREEN-PASS or WEIGH-MEMORY (weighed under rule 4):** the dispatch stays.
- **BLOCK, or NOT-ESTABLISHED at 10 and 20 threads:** the pool does not beat first-touch where
  it would run, so the dispatch is removed from 0.5.26. Either `pool_workers` returns `None`, or
  #3317 is not merged. The release ships first-touch alone on `decode_parallel`. Any later
  composition (for example, the pool's sink feeding `whole::assemble`) is a distinct registration,
  never a rerun.

**Cost:** about 15 minutes on the i9, the same as the first screen.

## Results

None yet.
