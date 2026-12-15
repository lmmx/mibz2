# aarch64 native validation of the NEON/PMULL kernels

Investigation `decoder-composition--aarch64-native-validation`, drawing on claim
`aarch64-neon-pmull-kernels` (admitted 15 December 2026, #3393) under the owner's overnight
delivery direction (#3389, preference 6). An append-only record.

## Question (frozen before data)

On native Arm hardware, is the preserved NEON/PMULL candidate (`build/aarch64-neon-pmull`
`ba4afe19`, cherry-picked onto master `9609e3ae` with no conflicts, plus two doc-comment
corrections) byte-exact against libbzip2 on all seven corpora, and does it meet the claim's
frozen `stop_test` clause 2?

## Contract

- **Candidate:** branch `frontier/aarch64-neon-pmull`, the commit each run names.
- **Machines:** GitHub `ubuntu-24.04-arm` (Linux, Arm Neoverse; tests, parity, timing) and
  `macos-15` (Apple Silicon; tests only, since `examples/ab.rs` pins threads with
  `sched_setaffinity`, Linux only). Never emulation: QEMU results from 28 November are
  history, not evidence for clause 2.
- **Workflow:** `.github/workflows/aarch64.yml` at the candidate commit.
  - `tests`: `cargo clippy --all-targets -- -D warnings`, then `cargo test --release --lib
    --test kernels --test mtf_kernels --test corpus --test decode`, natively on both machines.
  - `bench` parity: `AB_SHA256=1 ab run --arms libbzip2,mibz2,mibz2-scalar --threads 1,nproc
    --rounds 1` on `ab gen corpora 4` plus the Wikidata windows of `bench.yml`; every arm's
    SHA-256 must equal libbzip2's on all seven corpora.
  - `bench` timing: `ab run --arms mibz2,mibz2-scalar --threads 1,nproc --rounds 10`,
    `ab summary --ref mibz2-scalar` (paired by round; ratio and 95% CI as the harness
    computes them). Both arms are the same binary: `mibz2` takes `Kernels::detect()` (NEON
    and PMULL where present), `mibz2-scalar` takes `Kernels::scalar()`.
- **Decision rule:** the claim's frozen `stop_test` clause 2, verbatim:
  - wall 95% CI upper bound `<= 0.900` on at least 4 of 7 corpora, including `text` and
    `wikidata` at 1T;
  - no corpus/thread cell with wall 95% CI lower bound `> 1.015`;
  - peak RSS ratio `<= 1.020` on every 1T cell.
  Otherwise STOP, keeping only passing sub-kernels (a follow-up with per-kernel arms) or a
  scoped dead-ends row. Clause 1 (B5 review, native tests, x86_64 CI and Miri) is judged
  separately and is not decided here.
- **Budget:** at most three workflow runs of the timing job on this candidate (one run is
  the registered measurement; the others only to repair a harness failure, never to rerun a
  completed measurement for a better result).

## Runs

(appended below as they complete)

### Run 1: Actions run 49435472668 at `a0abef42` (harness failure, no evidence)

- `tests (ubuntu-24.04-arm)`: 234 passed, 2 failed, neither in a kernel's output.
  - `trace::tests::ledger_matches_a_workers_buffers` expected the +64 output reserve only from AVX2's RLE1; NEON's `unrle_neon` reserves the same `n + 64` (140,132 against 140,004 bytes).
  - `parallel::plan_tests::discovery_fails_closed_quota` expected an unread quota on any non-x86_64 target, but `cpu_quota` reads it on any Linux (`Unlimited` against `Unknown`).
  - Both tests were corrected at `a3771592`.
- `bench`: `examples/windows.rs` needs `lbzip2` to check the Wikidata blocks, and the runner lacked it. Installed at `a3771592`. Parity and timing never started, so this run counts as a repair under the budget, not a measurement.
- `tests (macos-15)`: still queued when the repair was pushed.

### Run 2: Actions run 49436019469 at `a3771592`

- `tests (macos-15)`: clippy failed on pre-existing non-Linux lints (`src/trace.rs:542`, `unused_mut` off Linux). Those are outside the stop test, which asks for x86_64 and aarch64 Linux clippy. The workflow now runs clippy on Linux only, so this needed no source change.
- `miri`: interpretation stopped at the aarch64 prefetch's inline asm (`src/bwt.rs`, reached through the runs tests' block check). The asm is now skipped under Miri, since a prefetch is only a hint. Locally, the CRC (PMULL) and RLE1 (NEON) Miri tests had already passed.
- Local Miri (aarch64 target, `+aes`) after the prefetch gate: `runs::tests::miri_runs_front_edges` and `miri_runs_front_word_boundaries_and_edges` pass (NEON `front_neon`), alongside the CRC and RLE1 Miri tests that passed earlier.
- `bench` (the registered measurement, ubuntu-24.04-arm, 4 CPUs, rustc 1.99.1 aarch64 host): raw records in `run-49436019469/`.
  - **Parity:** `mibz2` and `mibz2-scalar` at 1T and 4T give the same SHA-256 as libbzip2 on all seven corpora (5 records per corpus, one digest each).
  - **Timing:** `mibz2` (NEON + PMULL) against `mibz2-scalar`, 10 rounds paired by round. Wall ratio [95% CI]:

    | corpus | 1T | 4T |
    |---|---|---|
    | onebyte | 0.789 [0.779, 0.800] | 0.871 [0.858, 0.884] |
    | pattern | 0.473 [0.456, 0.490] | 0.853 [0.786, 0.926] |
    | random | 0.878 [0.871, 0.885] | 0.888 [0.866, 0.910] |
    | records | 0.851 [0.844, 0.857] | 0.912 [0.876, 0.949] |
    | runs | 0.830 [0.814, 0.845] | 0.890 [0.870, 0.911] |
    | text | 0.701 [0.699, 0.703] | 0.783 [0.752, 0.816] |
    | wikidata | 0.479 [0.477, 0.481] | 0.577 [0.564, 0.590] |

  - **Peak RSS** (median ratio): every 1T cell is 1.0000, except Wikidata at 1.0032. At 4T: text 1.1056, Wikidata 1.0889, pattern 1.0488, records 0.9523, and the rest within ±1.2%.

**Verdict (frozen clause 2): PASS.**
- The wall 95% CI upper bound is `<= 0.900` at 1T on all 7 of 7 corpora, text (0.703) and Wikidata (0.481) included.
- No cell's lower bound exceeds 1.015; the largest lower bound is 0.876.
- Every 1T peak-RSS ratio is `<= 1.020` (max 1.0032).

On these runners, Wikidata decodes 2.09x faster at one thread (0.468 s against 0.977 s for 210 MB, about 449 MB/s) and 1.73x faster at four.

**Reported, outside clause 2:** at 4T, peak RSS is higher for text (+10.6%, +5.3 MiB) and Wikidata (+8.9%, +6.5 MiB). These are consistent with a faster decoder holding more decoded blocks in flight before the consumer drains them, the same plan with less wait. They are reported here for PERFORMANCE-POLICY §2 rule 4's weighing beside the 4T wall gains, and decide nothing. Clause 1 (independent B5 review, native tests and Miri green at the head) is judged separately.

### x86_64 codegen identity (stop test clause 1, "zero x86_64 hot-path diff")

PR #3397's x86 bench at `015ae87e` found no change overall. It flagged a few secondary cells +2-3.5% slower. The only thing x86_64 saw of this candidate was `Kernels` growing from two flags to four. From `03c0ba77`, the NEON/PMULL fields exist on aarch64 only. Release `examples/ab` (fat LTO) built at master `bb6d710c` and at `03c0ba77`:
- identical `.text` size (1,895,702 bytes);
- identical sizes for all 454 `mibz2::` functions;
- an identical disassembly once address operands are normalised (0 differing lines out of the whole binary).

The raw `.text` bytes differ only in PC-relative offsets into read-only data, which moved because of panic-location line numbers. Any x86 bench movement from this head on is layout noise by construction, not a change in the code that runs.

### Compact symbols, pre-data checkpoint (15 December 2026)

The measurement above stands for the original decoder. Master `00b939010` now
uses #3399's compact scanner handover. The re-port at `5e35ea763` reads those
bytes directly, including the implicit end marker and sparse literal 256.
It replaces two hot paths in the candidate and changes the scalar baseline.
The earlier wall, memory and parity results cannot establish this version's
performance.

Use the third and last timing slot for this distinct implementation on the same
branch. The registered comparison, machine, seven corpora, ten rounds, thread
counts, reference arm, method, thresholds and STOP action above are unchanged.
Apply the wall upper bound to 1T, the lower bound to all cells and the RSS
bound to the 1T median ratios as before. One run only, including any harness
failure. Keep both implementations' results separate. The existing x86_64
policy checks, x86_64 codegen comparison and independent B5 review of the port
remain separate gates.

### Compact symbols, third run, 15 December 2026

[Native run 49515965814](https://github.com/lmmx/mibz2/actions/runs/49515965814)
used `15eba6fb0f63a789e8aa4dc2d5509713b4d21f25`, the compact decoder above.
The one-off push trigger is removed after measurement. This closes the timing
budget. The [six original files](run-49515965814/) are from artifact 16866842395,
ZIP SHA-256 `c3ef047a4d395a9d387c832b7d3c6cce5e8ae523382222b48a1f870a5a339ca4`,
verified before extraction. See the [harness summary](run-49515965814/summary.md).

All 35 parity records agree with libbzip2 on SHA-256. All 280 timed records
match the respective output size and hash. Each pair below has all ten rounds.
The intervals use paired log ratios of detected over scalar, with the Student
t critical value for nine degrees of freedom. RSS is the ratio of medians.

| corpus | threads | paired wall ratio [95% CI] | paired CPU ratio [95% CI] | peak RSS ratio | RSS difference (MiB) | median wall vs scalar (ms) |
|---|---:|---|---|---:|---:|---:|
| onebyte | 1 | 0.7952 [0.7876, 0.8029] | 0.8101 [0.8005, 0.8200] | 0.9999 | -0.00 | 15.65 vs 19.70 |
| onebyte | 4 | 0.8698 [0.8575, 0.8822] | 0.8838 [0.8710, 0.8969] | 1.0000 | +0.00 | 18.65 vs 21.65 |
| pattern | 1 | 0.4577 [0.4414, 0.4746] | 0.4691 [0.4527, 0.4862] | 1.0000 | +0.00 | 36.95 vs 82.85 |
| pattern | 4 | 0.8071 [0.7319, 0.8899] | 0.7872 [0.7580, 0.8174] | 1.0121 | +0.43 | 16.80 vs 20.50 |
| random | 1 | 0.8991 [0.8915, 0.9068] | 0.9002 [0.8925, 0.9079] | 0.9999 | -0.00 | 127.25 vs 142.30 |
| random | 4 | 0.9268 [0.8831, 0.9727] | 0.9176 [0.9075, 0.9277] | 0.9435 | -2.59 | 46.00 vs 50.00 |
| records | 1 | 0.8775 [0.8711, 0.8839] | 0.8789 [0.8725, 0.8853] | 1.0000 | +0.00 | 165.50 vs 188.85 |
| records | 4 | 0.9371 [0.8960, 0.9800] | 0.9039 [0.8962, 0.9117] | 0.8989 | -5.24 | 56.90 vs 60.50 |
| runs | 1 | 0.8311 [0.8234, 0.8388] | 0.8527 [0.8421, 0.8634] | 1.0000 | +0.00 | 10.15 vs 12.30 |
| runs | 4 | 0.8921 [0.8685, 0.9163] | 0.9081 [0.8852, 0.9316] | 1.0000 | +0.00 | 13.05 vs 14.65 |
| text | 1 | 0.6935 [0.6917, 0.6954] | 0.6973 [0.6954, 0.6993] | 1.0075 | +0.12 | 86.60 vs 124.75 |
| text | 4 | 0.7943 [0.7629, 0.8270] | 0.7729 [0.7663, 0.7795] | 1.0658 | +3.24 | 31.30 vs 39.60 |
| wikidata | 1 | 0.3841 [0.3819, 0.3863] | 0.3853 [0.3831, 0.3875] | 1.0003 | +0.00 | 326.10 vs 849.35 |
| wikidata | 4 | 0.5752 [0.5663, 0.5841] | 0.6393 [0.6366, 0.6421] | 1.0701 | +5.28 | 141.60 vs 245.50 |

**Clause 2 passes.** Six of seven single-thread upper bounds meet 0.900,
including text and Wikidata. Random reaches 0.9068. The largest lower
bound across all 14 cells is 0.8960. The largest single-thread median RSS
ratio is 1.0076 rounded upwards. At four threads Wikidata costs 5.28 MiB
more (+7.01%) for a wall ratio of 0.5752. Text costs 3.24 MiB more (+6.58%)
for 0.7943. These are bounded costs on the native runner. The Wikidata
single-thread median is 326.1 ms against 849.35 ms. This comparison covers
the native Arm runner and has no i9 or Apple Silicon timing interpretation.

### Compact code safety and x86 checks

The native Linux and macOS tests and the AArch64 Miri job passed in
[49515971036](https://github.com/lmmx/mibz2/actions/runs/49515971036).
[Independent review #3436](https://github.com/lmmx/mibz2/pull/3436) covers
the compact paths at this SHA. See also the earlier review of CRC and RLE1
[6348124162](https://github.com/lmmx/mibz2/pull/3397#pullrequestreview-6348124162).
The integration work preserved those reviews unchanged.

An initial mutation exercise that reused another checkout's target directory
did not establish that the mutants ran. A separate runner configuration then
tried to pass Miri input to QEMU and failed before execution. Neither attempt
is evidence of sensitivity. In an archive of the exact compact source, give
each edit its own empty target directory, unset the QEMU runner, and run
`RUSTFLAGS=-Ctarget-feature=+aes cargo +nightly miri test --locked --target aarch64-unknown-linux-gnu --lib -- --exact TEST`.
Miri `995a63205e` caught all six changes independently.

| Temporary change at the measured commit | Test suffix | Detection |
|---|---|---|
| MTF NEON short-run store guard 64 to 48 | miri_compact_mtf_fresh_run_store | out-of-bounds store |
| NEON public bitmap reservation from three extra words to one | miri_runs_front_fresh_bitmaps | out-of-bounds store |
| Compact NEON fourth 16-byte load at 49 instead of 48 | miri_compact_runs_front_parity | out-of-bounds load |
| Remove the compact MTF end marker | miri_compact_mtf_fresh_run_store | mismatch |
| Decode side-list 256 as 255 | miri_compact_mtf_pos256_edges | mismatch |
| Clear the final nonzero bitmap sentinel | miri_compact_runs_front_parity | panic |

The Linux x86_64 `ab` release builds of `00b939010` and `15eba6fb0` used
the same source path, forced recompilation of the crate, and the pinned
toolchain. Both have 1,945,062 bytes of .text. The sizes of all 480 symbols
matching `mibz2::` and the complete disassembly after normalising addresses,
comments and RIP-relative displacements match. The paired x86 CI run at
`15eba6fb0` flagged +0.2% wall on single-thread Wikidata. Retain that flag.
The final head with the timing trigger removed supplies the single primary
recheck allowed by PERFORMANCE-POLICY §2. Do not run another Arm timing job.
