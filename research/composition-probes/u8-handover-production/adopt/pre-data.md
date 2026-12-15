# Pre-data checks (cloud container, 15 December 2026; not evidence)

Run on a 4-vCPU cloud container before any i9 data. They check exactness, the CI matrix and the
harness. None of them measures the candidate.

## At the candidate `7c1d0326` (registration head `cee7a481` and after carry the same decoder)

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
