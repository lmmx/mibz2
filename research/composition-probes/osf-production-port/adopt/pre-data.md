# Pre-data checks (cloud container, 13 December 2026; not evidence)

Run on a 4-vCPU cloud container before any i9 data. These check exactness, the CI matrix and the
harness. None of them is a measurement of the candidate.

## At the amended candidate `a3b9f3e2` (after review 6321854696)

- **CI's feature matrix:** every `cargo` command in `.github/workflows/test.yml`'s rust job (22,
  from both clippy passes to the full `cargo test`) was run on the candidate's tree. All 22
  pass. Among them, `--features a6b-endpoint-redesign --lib open::`, which failed at the first
  candidate (D1), passes 53/0 with 5 ignored.
- **The new stock-construction step:** `cargo test --release --no-default-features --lib` gives 227
  passed, 0 failed, 2 ignored, and `cargo clippy --no-default-features --all-targets -- -D
  warnings` is clean.
- **Exactness, `child.sh check`** (now building under `target/osf-adopt/`): `cand` (built from the
  registration head `3a5b419b`, which passes `adopt.py --carry`) and `base` (`b29a2686`) give the
  same output hash at 1 and 10 threads on text (`fc777964fd9417b8`), runs (`2327458fba6bc7db`) and
  pattern (`ef99ff17b498f7af`): 6/6 PASS.
- **Scorer (D2, D4):**
  - `adopt.py --carry` holds at the registration head and fails at `4400c379` and at `b29a2686`.
  - Four synthetic final bundles (the reviewer's generator) at the baseline pin are refused with
    "does not build candidate's decoder".
  - The same bundles at the registration head are scored.

## At the first candidate `4400c379` (kept for the record)

- `cargo test --release --lib` (default build): 224 passed, 0 failed, 6 ignored.
- `child.sh check`: 6/6 PASS.
- **Harness rehearsal:** `ab run` with the registered arms, text and runs, 1 and 4 threads, 6
  rounds. The raw records are in [`rehearsal-vm.jsonl`](rehearsal-vm.jsonl). `adopt.py --samples`
  prints the table and reports INCONCLUSIVE, as it should with no Wikidata panel. The VM ratios are
  noise-dominated (A/A 0.91–0.98 with wide intervals). They say nothing about the i9.
