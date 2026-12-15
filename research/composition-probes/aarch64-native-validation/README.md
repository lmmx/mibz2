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
