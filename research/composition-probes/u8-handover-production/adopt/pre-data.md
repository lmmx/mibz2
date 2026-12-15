# Pre-data checks (cloud container, 15 December 2026; not evidence)

Run on a 4-vCPU cloud container before any i9 data. They check exactness, the CI matrix and the
harness. None of them measures the candidate.

## At the rebased candidate `0bcf0b19` on master `89435dc2` (the registered pins)

- `cargo clippy -D warnings` with all features and with no default features: clean.
- `cargo test --release`: 335 passed, 0 failed. `--lib` with `mtf-fold` 253, `trace` 248,
  `forward-anchor-lanes` 248, `python` 252, `pooled-division` 255, `--no-default-features` 251:
  all pass. The new `sym_open_compact_is_sym_open` holds #3047's one-thread routing rule and its
  compact twin equal at #3047's own boundaries.
- `child.sh check` (cand built from `b944b13c`, base `89435dc2`): 8/8 PASS, the same four hashes.
- `adopt.py --carry`: holds at the registration head, fails at `89435dc2`.

## At the candidate `e1b46ab3` (re-pinned before any review or data)

`e1b46ab3` differs from `7c1d0326` in `src/` only by comments (`5a1636a1`), tests (`976d0850`),
both from B5 (`../B5.md`), and the `trace` feature's ledger (`e1b46ab3`). `bench/occupancy.sh
--threads 1,2,4` passes its ledger check (CI's `occupancy` job had failed it at `b2afb8fc`). The built decoder is the same code; the binary's hash
differs only through debug line information.
- `cargo clippy --all-targets --all-features -- -D warnings` clean; `cargo test --release` 328
  passed, 0 failed; `cargo test --features mtf-fold --lib` 246 passed.
- `child.sh check` (cand built from `976d0850`, the same default decoder source): 8/8 PASS, the
  same four hashes as below.
- `adopt.py --carry HEAD` holds at the registration head.

## At the first candidate `7c1d0326` (registration head `cee7a481`; kept for the record)

- **CI's rust matrix, run locally:** `cargo fmt --check`; `cargo clippy --all-targets
  --all-features -- -D warnings`; `cargo test --release` (326 passed, 0 failed);
  `--no-default-features` lib tests (242 passed) and clippy; `mtf-fold` lib (244 passed) and
  `--test mtf_fold`; `forward-anchor-lanes` lib (239 passed) and with `mtf-fold`;
  `ideal-parts scan-oracle --test ideal_oracles`; `pooled-division --lib pooled`;
  `a6b-endpoint-redesign --test service_default` and with `mtf-fold`; `trace` lib; `python` lib.
  All pass. The remaining CI steps (`phase-counters`, `induction-trace`, `dose`, `memory-lever`,
  `par_scan`, fuzz builds, moonshot) run on the PR's exact-head CI.
- **Exactness, `child.sh check`:** `cand` (built from `cee7a481`, which passes `adopt.py --carry`)
  and `base` (`9609e3ae`) give the same output hash at 1 and 10 threads on Wikidata
  (`a8830caee5c511a6`), text (`fc777964fd9417b8`), runs (`2327458fba6bc7db`) and pattern
  (`ef99ff17b498f7af`): 8/8 PASS.
- **Carry test:** holds at the registration head; fails at the baseline `9609e3ae` and at the
  pre-repair `789d06dc` (whose `src/runs/fold.rs` differs).
- **Harness rehearsal:** `ab run` with the registered arms on text and runs, 1 and 4 threads, 6
  rounds; raw records in [`rehearsal-vm.jsonl`](rehearsal-vm.jsonl). `adopt.py --samples` prints
  the table and reports INCONCLUSIVE, as it must with no Wikidata panel. The A/A intervals
  (runs 1.17–1.29, text 1.01–1.09) show this VM is noise-dominated for these small corpora; they say
  nothing about the i9.
