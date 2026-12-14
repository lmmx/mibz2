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

## Composed screen: withdrawn before data, the release screen decides

After #3294 merged, the dispatch would replace first-touch from 10 unpinned threads, and nobody
had measured whether the pool still wins there. A composed screen (`bench-pool-dispatch-composed-i9`,
the plan above re-pinned to the merged candidate `14e62716`) was registered for this at
`41173cb9`, then withdrawn before any review, queue row or data. The release's combined
`decode_parallel` screen (#3324, `research/composition-probes/release-0526-decode-parallel/`)
already answers the same question at the final pin. Its DISPATCH line compares the production
`decode_parallel` with `mibz2-dp-stream`, the stream path with first-touch, from 10 threads, and
a primary loss sends the dispatch back through this C6 route, to be narrowed or dropped before
publication. The owner asked to avoid redundant measurements, so that reading decides the
composed dispatch. This PR's own screen (pool against the append path) still reads back as
registered.

## Results (read back 14 December 2026; frozen rule applied unchanged)

**Run:** `bench-pool-dispatch-i9` at `e7810b5b35c2a9ebe5188250405b1816613fb11c` (candidate
`63fb7905`), attempt `20261214T110835Z-e7810b5b35c2`, 11:08–11:22Z, exit 0, i9-10900K. Bundles
`origin/evidence:bench-pool-dispatch-i9/20261214T110835Z-e7810b5b35c2-batch-000{0,1}.tar.gz`, SHA-256
`c0bb4ffd…099d7` and `65774b52…129f3` (final), each verified against its `.sha256`; evidence commit
`470e4e98`. The frozen `score.py`, run from a clean worktree at the pin: `verify_grid` ok, 288 runs,
714 s of effort, every hash as registered, so the self-checking arm refused no run.

**VERDICT: BLOCK** (rule 1: a primary cell's wall interval lies wholly above 1).

| file | threads | candidate / shipped wall [95%] | wins | ms (shipped, candidate) | CPU | VmHWM; delta MiB |
|---|---|---|---|---|---|---|
| wikidata | 4 | 1.0107 [0.9869, 1.0351] | 7/16 | 95.8, 97.9 | 1.006 | 1.000; +0.0 |
| wikidata | 10 | 0.9416 [0.9201, 0.9637] | 14/16 | 108.2, 100.9 | 0.952 | 1.024; +5.8 |
| wikidata | 20 | 0.9414 [0.9181, 0.9652] | 14/16 | 109.4, 102.0 | 0.964 | 1.024; +5.9 |
| **text** | 4 | 1.0532 [1.0374, 1.0691] | 1/16 | 17.2, 18.3 | 1.032 | 0.999; −0.0 |
| **text** | **10** | **1.1583 [1.1383, 1.1788]** | 0/16 | 17.8, 20.8 | 1.397 | 1.185; +9.9 |
| **text** | **20** | **1.1384 [1.1149, 1.1625]** | 0/16 | 17.8, 20.3 | 1.376 | 1.196; +10.4 |
| random | 4 | 1.0510 [1.0389, 1.0632] | 0/16 | 19.0, 19.9 | 1.022 | 0.997; −0.1 |
| random | 10 | 0.9592 [0.9457, 0.9729] | 14/16 | 19.3, 18.5 | 1.121 | 1.105; +2.4 |
| random | 20 | 0.9725 [0.9578, 0.9874] | 14/16 | 19.1, 18.5 | 1.139 | 1.110; +2.5 |

**Reading.**
- **The 4-thread A/A cells are not at parity.** Both arms run the same decode code there, yet
  text is 1.053, random 1.051 and Wikidata 1.011 [0.987, 1.035], about +1 ms. That is the
  candidate arm's own self-check after the decode: `pool_workers` on `Machine::here()`, which
  reads sysfs, about 0.5–1 ms (the `FACTS` cache comment in `parallel.rs`). It is instrument
  cost, and it also inflates the 10 and 20 thread candidate cells by about 1 ms.
- **Text is a real loss even after that.** At 10 threads it is +3.0 ms, about +2 ms (+11%)
  after the self-check, at about 1.4× CPU and +10–13 MiB peak memory. The text corpus is
  2.4 MB in and 15.9 MB out, a few blocks, so nine workers plus a parallel finder cost more than
  they return. This is the size effect #3296's PORT-WITH-DISPATCH(threads,size) named, which
  its own ×1 Wikidata cell did not show (11.9 MB in).
- **Wikidata gains, but much less than measured lent.** Under the whole-`Vec` contract the gain
  is −7 ms (0.94), against the −24 ms (0.845) #3296 measured with lent blocks. The one serial
  copy into the output `Vec` on the delivering thread takes most of the margin.

**Disposition (frozen):** BLOCK keeps the candidate at its pin with this recorded scope. #3317
does not merge, and 0.5.26 ships without the pool dispatch, so first-touch stays the
`decode_parallel` path. The next step is a distinct mechanism under its own registration, never
a rerun of this grid. The leads:
- a size or block-count threshold for the dispatch, with a self-check outside the timed region;
- the pool's sink feeding `whole::assemble`, so the serial copy is first-touched or placed;
- the owner's post-0.5.26 pool + OSF + first-touch composition (journal 59e0233c).
