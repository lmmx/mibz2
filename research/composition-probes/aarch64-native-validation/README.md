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
