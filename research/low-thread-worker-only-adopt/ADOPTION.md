# low-thread-open-unification, worker-only rescue: frozen C6 i9 adoption registration

**Frozen 15 December 2026, before any physical data of this recipe.** This is a C6 adoption
registration (`purpose = "transfer-confirmation"`) for claim
[`low-thread-open-unification`](../../frontier/claims/low-thread-open-unification.toml),
under the owner's overnight direction (#3389, preference 3: "Recover the preserved worker-only
implementation on build/low-thread-open-two-three. Complete its physical transfer and production
adoption. Preserve the earlier scoped STOP verdict; this is the distinct worker-only rescue.").
It requires one independent review by a different agent before queueing.

## What is preserved

- The 2 December i9 STOP of the **full** low-thread route (`d7335292`; `text/1` 1.0240,
  `frontier/dead-ends.tsv`, delta `2026-12-02-low-thread-open-i9-stop.md`) stands. This
  registration does not test or reopen it: one-worker plans and the one-thread `Seq` path are
  not changed here (the one-thread path is #3047's routed reader, shipped in 0.5.28's pin).
- The worker-only diagnostic and its CI re-score
  (`2026-12-08-low-thread-open-unification-cold-review.md`: Wikidata/2 wall 0.894 [0.877,
  0.911], CPU 0.891, median peak RSS 0.561 on CI's 2-core runner) are evidence for the
  mechanism, not for adoption.

## Scope of the candidate

Candidate commit `5bdfd87babae00d7a905b447e19fa95be3b11848` on base `origin/master`
`6a1a0d5aa50781617a9dba3992d77cbec695f595` (includes #3047). The `src/` diff is the preserved
branch's (`build/low-thread-open-two-three` at `1e23cf87`), applied without change:

- `StreamDecoder::new`: when no plan is forced, the request is exactly 2 or 3 threads, no trimmed
  cell applies and the plan is that many workers, build `workers(threads, window, k, true)`
  (the lazy `OpenCells` kernel) instead of `defaulted(plan, ..)` (`Cells`).
- `StreamDecoder::new_lazy_as` (the hidden bench-arm mirror of `new` that swaps the lazy
  kernel) gets the matching arm, so its arms keep differing from production in the kernel alone.
- Unchanged: one-worker plans, explicit `planned(..)` and forced (`with_plan`) plans, `Seq`,
  `decode`, `decode_blocks`, `decode_parallel`'s whole-output assembly, the service core and
  every trimmed cell at 4 and more threads. Zero new `unsafe`; B5 not required.
- Tests: `two_three_worker_default_preserves_bytes_and_malformed_errors` (truncated, cut and
  bit-flipped streams on scalar and detected kernels: identical bytes and errors to the eager
  decoder) and `default_two_three_workers_keep_explicit_and_one_worker_routes` (the i9 and every
  near-miss machine). `cargo test --release --lib` 241 passed on the candidate.

## Recipe (`bench/cooperative/bench-low-thread-worker-only-i9.json`)

| corpus | class | path | input sha256 | expected `ab` hash |
|---|---|---|---|---|
| `wikidata` | primary | `corpora/wikidata.bz2` | `82f65ace…` | `a8830caee5c511a6` |
| `text` | primary (§2 rule 2) | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` | `ef63d469…` | `fc777964fd9417b8` |
| `runs` | guard | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2` | `24141e11…` | `2327458fba6bc7db` |
| `records` | guard | `research/pooled-division/corpora/records.bz2` | `616e54bd…` | `077c6c54f38afda7` |
| `random` | guard | `research/pooled-division/corpora/random.bz2` | `69a37c69…` | `bb2c86aa2b3fdab2` |

The files, hashes and harness are those of the reviewed and executed u10 registration
(`research/u10-one-thread-port-production/`), whose bundle verified all five hashes on the i9.

- **Arms (registered order):**
  - `mibz2`: the dispatched `target/release/examples/ab` built at `HEAD` by `measure.prepare`;
    runs `BzReader::parallel` at `threads` (A/A twin of `cand`).
  - `cand@research/low-thread-worker-only-adopt/child.sh`: `git archive HEAD` built with
    `cargo build --release --locked --example ab`, execs `ab child mibz2 THREADS FILE ...`.
  - `base@research/low-thread-worker-only-adopt/child.sh`: `git archive 6a1a0d5a…` built
    identically with the same toolchain.
- **Grid & budget:** `threads = [2, 3]`; 4 batches × 6 paired global rounds (`n = 24`), 1
  discarded warmup per batch; `--settle 0 --unpinned --prespin-ms 100 --sysfs-state`; 60 s
  pre-batch settle; `batch_seconds = 600`, `budget_seconds = 1200`,
  `investigation_budget_seconds = 3600`.
- **Pin invariant:** dispatch only where
  `git diff --quiet 5bdfd87babae00d7a905b447e19fa95be3b11848 <pin> -- src Cargo.toml Cargo.lock`
  holds.
- **Coverage limits (stated before data):** 4 or more threads are unchanged by construction and
  not measured here; `onebyte` and `pattern` are covered by CI's paired bench at 2 threads only.
  CI's runner has 2 physical cores, so `onebyte` and `pattern` at 3 threads are measured nowhere
  physical before adoption.

## Frozen decision rule (`score.py`)

Cells are (corpus, threads) for the five corpora at 2 and 3 threads (10 cells).

1. **Validity (otherwise `INVALID`, nothing concluded):** `verify_bundle` and `verify_grid`
   pass; the bundled plan's `registration_digest` and `roles` equal the committed recipe's; zero
   run errors; `n = 24` paired rounds in every cell; every output hash matches the table; and in
   every cell the base wall `IQR / median <= 0.20`.
2. **Readability (per cell; not a validity gate).** #2663's rule
   (`research/composition-probes/a6a-v2-transfer/adopt.py`), as the OSF and u8-handover
   registrations use it: a cell is *readable* unless its A/A `mibz2 / cand` wall 95% interval
   lies wholly outside `[0.98, 1.02]` (`[0.97, 1.03]` for `runs`). An unreadable cell never
   supplies a gain, and a loss in it never passes.
3. **Decision on a valid bundle** (`cand / base`, paired by global round, `geo_ci` 95% intervals;
   peak RSS ratio = median cand / median base), in this order:
   - **`STOP`** if `bench/primary_tradeoff.assess` over the *readable* Wikidata and text cells
     is neither `none` nor `delegated` (PERFORMANCE-POLICY §2 rule 2: any Wikidata loss beyond
     noise, or a text loss outside the delegated envelope, is `owner`), or a *readable* guard
     cell (`runs`, `records`, `random`) has a wall lower bound `> 1.02`, or any cell's median
     peak RSS ratio is `> 1.10` (§2 rule 4's reporting line);
   - else **`INCONCLUSIVE`** if an unreadable cell shows such a loss (a Wikidata or text wall
     lower bound `> 1.00`, or a guard wall lower bound `> 1.02`), or either primary corpus has
     no readable cell. Never a pass; the next step is the smallest justified redesign, never an
     unchanged rerun;
   - else **`PASS`** iff some *readable* Wikidata cell's wall upper bound is `< 0.98`;
   - **`STOP`** otherwise. Every failing clause is named; CPU ratios and paired RSS intervals are
     reported as diagnostics.

These bars replace the claim's draft `stop_test` and the 30 November proposal for this distinct
rescue: they keep its structure (primary gain, no primary loss beyond noise except as §2 now
delegates, bounded secondary and memory costs, exact bytes and errors) under the current
PERFORMANCE-POLICY §2 rules 2–4, and drop the 1-thread cells the rescue does not change.

### Amendment before data (15 December 2026)

Amended under the owner's direction (#3420: "Repair #3402's statistical validity rule
prospectively before collecting data") and the independent C6 review on #3402 (review of 02:57Z,
instance `50727b0b61082b0c`), which named this as one of its two acceptable fixes. No physical
data of this recipe existed when it was made. Replaced wording of clause 1, kept here: "in every
cell the A/A `mibz2 / cand` wall geometric mean is in `[0.98, 1.02]` (`[0.97, 1.03]` for `runs`)
with its 95% interval containing 1". Each 95% interval misses a true A/A ratio about 5% of the
time, so over 10 partly correlated cells a perfectly null A/A made the bundle INVALID with
probability up to 1 − 0.95¹⁰ ≈ 40%, before any build-path layout offset (synthesis 43: about 2%
per cell, not transferring between builds). The candidate, recipe, arms, grid, budget, hashes and
every PASS bar are unchanged; `score.py` and `test_score.py` implement the amended rule
(`test_score.py` covers an A/A interval that excludes 1 inside the band, unreadable primary and
guard losses, a primary corpus with no readable cell, and the order of STOP before INCONCLUSIVE).

## Integration and release-gate conditions

- On `STOP`: a scoped `frontier/dead-ends.tsv` row and a delta; the `src/` diff is not merged.
- On `PASS`, the bundle qualifies the branch for integration only with: exact-head CI green
  (`rust`, `miri`, `fuzz-smoke`, and the paired CI `bench` under §2 rules 2–4 on all seven
  corpora); default-build decoder inputs unchanged between the measured candidate and the merge
  head, checked as: `git diff <candidate> <merge-head> -- src Cargo.toml Cargo.lock` touches only
  `src/python.rs`, `src/handover.rs` and their `#[cfg(feature = "python")]` /
  `#[cfg(any(test, feature = "python"))]` module lines in `src/lib.rs` (true of master
  `7786b08d` against the base `6a1a0d5a`: #3394's Python handover). Any other change there,
  for example #3399's `src/parallel.rs` if it merges first, breaks the carry: the result is
  then re-measured at a fresh pin under this same rule (C6 review on #3402, notes 1 and 2);
  RELEASING §2a (no default-path `src/` merge while a release candidate is in preflight or
  publication); a `Changelog-Performance` trailer, delta and exact-head merge checks. §3.5 then
  gates its release.

Score: `python3 research/low-thread-worker-only-adopt/score.py BUNDLE.tar.gz`

## Transfer to 0.5.35 before data, 23 December

The December 15 pins and named tests above are historical. The new baseline is
`0164e72d0a7fc7e0924d649e4dd2917b80239f30`, the candidate
`305a453956e7640fa56d8209350fabaadcd1ac19`. The earlier carry test fails because
master changed worker dispatch and decoder features. No bundle from the old
pair can qualify this pair. The candidate extends the existing
`Plan::open_at_full_count` range from 4–7 to 2–7 for both constructors. This
leaves the trim decision ahead of the range check and explicit plans outside
it. The expanded tests are `full_count_defaults_preserve_bytes_and_first_error`,
`open_full_count_workers_keep_explicit_plans_and_windows`,
`masters_plan_everywhere_else` and `lazy_letters_from_their_thread_count`.

The recipe roles and the archived baseline in `child.sh` follow the new pair.
Keep the 15 December amended scoring rule, controls, grid, hashes, run budget
and release gates. Before queueing, require independent C6 review at the new
PR head and check the candidate against the dispatch pin with

```sh
git diff --exit-code 305a453956e7640fa56d8209350fabaadcd1ac19 HEAD -- src Cargo.toml Cargo.lock rust-toolchain.toml examples/ab.rs
```

Both arms use the identical release harness and flags. This is a change in
which kernel a worker calls. The kernel implementations are unchanged.
Structural checks in this directory are outside the transfer measurement and
cannot affect or replace its score.

## Transfer to 0.5.36 and two more inputs before data, 24 December

The independent review of 395fb191 ([#3402](https://github.com/lmmx/mibz2/pull/3402#pullrequestreview-6496408710))
found the code sound and this registration not fit to queue. No physical data of this recipe
exists. The current registration is the text above as this section changes it.

**Pins.** #3910 and #3628 changed decoder sources, so no result against the 0.5.35 pair could be
merged under the rule above. The baseline is now master
`371555799c7d587f57388020af37941104d6e313` (the 0.5.36 decoder) and the candidate
`1cbaeb3867bad7ee9fe40c18d03429d5beb7a5f0`, that baseline plus this change. The `src/` change is
the reviewed one, unaltered: `Plan::open_at_full_count` from 4–7 to 2–7. Before queueing,

```sh
git diff --exit-code 1cbaeb3867bad7ee9fe40c18d03429d5beb7a5f0 HEAD -- src Cargo.toml Cargo.lock rust-toolchain.toml examples/ab.rs
```

must hold at the dispatch pin.

**Inputs.** On Wikidata x1 the change mostly replaces the eager `Cells`; on distinct blocks it
replaces `Segmented` ([ROUTES.md](ROUTES.md)). Two inputs are added at 2 and 3 threads, which
makes 14 cells:

| corpus | class | path | sha256 | expected `ab` hash |
|---|---|---|---|---|
| `wikidata-x4` | no loss | `wikidata-x4.concat`, four times `corpora/wikidata.bz2` | descriptor `c98e9a39…` | `0bb184f44d120804` |
| `wikidata-distinct-1200` | no loss | `wikidata-distinct-1200.concat`, one file made by `child.sh validate` | descriptor `212e5a2a…`, file `7a5e6d1c…` | `4a44f05c9ad89fd6` |

`ab`'s streaming arms read a `.concat` as the members' bytes in order, the same way in every arm.
The distinct file is the first 1,200 blocks of the dump prefix on the `bench-data` branch, the
corpus `research/whole-output-provisioning/r2` uses. It is made once, before the first warmup, and
checked by its SHA-256.

**Rule for the two inputs.** These clauses add to the decision above and loosen nothing:

- **`STOP`** if a readable cell of either input has a wall lower bound `> 1.00`. `score.py`
  passes the loss to `primary_tradeoff.assess` as a Wikidata loss, because that function knows
  Wikidata by one name only.
- **`INCONCLUSIVE`** if an unreadable cell of either shows such a loss, or either input has no
  readable cell.
- A gain on either is reported but counts for nothing: it cannot supply the `PASS` and it cannot
  buy a text loss under §2 rule 2. Both still need `wikidata` (x1).
- Validity, readability and the `1.10` peak RSS line apply to these cells as to the others.

**Launcher.** `ab run` asks each `ARM@child.sh` to accept its arm (`child.sh validate --arms ARM`)
before the first run. The earlier `child.sh` refused that call, so the recipe would have ended
before measuring anything. It now answers it, and builds both trees and the distinct file there.
The recipe also had no `validate-bench-low-thread-worker-only-i9`, which admission to the
workstation requires; `validate.py` is that dry run.

**Time.** `budget_seconds` rises from 1200 to 1800; `batch_seconds` (600) and
`investigation_budget_seconds` (3600) stay. On a 4-CPU VM a round of all 14 cells takes about
20 s, so a batch (60 s settle, 1 warmup and 6 rounds) takes about 200 s and four take about
800 s, before building two source trees at about 100 s each in the first batch. That is too
close to 1200 s, and an attempt that exceeds its budget is lost.

**Unchanged:** arms, threads, 4 batches of 6 paired rounds, warmups and every earlier bar.

**What this run cannot show.** #3994 and #3923 are measured under their own registrations, and no
gain of theirs is counted here. Release scaling's 1-thread cell runs `BzReader::new`, which this
change does not reach.
