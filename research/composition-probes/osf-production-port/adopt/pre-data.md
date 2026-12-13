# Pre-data checks (cloud container, 13 December 2026; not evidence)

Run on a 4-vCPU cloud container before any i9 data. These check the harness and exactness only;
none of them is a measurement of the candidate.

- **Library suite, candidate `4400c379` (OSF in the default build):** `cargo test --release --lib`:
  224 passed, 0 failed, 6 ignored. The six are #3237's stock-internals tests (the three
  `spirals::` contraction tests and `mux::regions_live_before_their_last_read`), ignored under the
  feature with their reasons, plus the suite's two standing ignores. Their outputs are covered by
  `spirals::out_scratch_flat_exact_on_spiral_and_arbitrary_columns`.
- **Exactness, `child.sh check`:** `cand` (built from the registration head, whose `src/`,
  `Cargo.toml` and `Cargo.lock` equal `4400c379`'s) and `base` (`b29a2686`) give the same output
  hash at 1 and 10 threads on text (`fc777964fd9417b8`), runs (`2327458fba6bc7db`) and pattern
  (`ef99ff17b498f7af`): 6/6 PASS. Wikidata isn't in the repository; its hash is checked on the i9 by
  `verify_grid` and the scorer.
- **Harness rehearsal:** `ab run` with the registered arms
  (`mibz2,cand@…/adopt/child.sh,base@…/adopt/child.sh`), text and runs, 1 and 4 threads, 6 rounds,
  `--settle 0 --unpinned --prespin-ms 100`. The raw records are in
  [`rehearsal-vm.jsonl`](rehearsal-vm.jsonl). `adopt.py --samples` reads them and prints the table,
  and the verdict path runs. It reports INCONCLUSIVE because there is no Wikidata panel, as it
  should. The VM ratios are noise-dominated (A/A 0.91–0.98 with wide intervals) and say nothing about
  the i9.
- **Recipes:** `bench-osf-adopt-i9{,-text,-runs,-pattern}.json` differ from #2663's
  `bench-a6a-v2-adopt-i9*` only in `investigation`, `roles`, `note` and the `child.sh` path.
