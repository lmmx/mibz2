# Independent C6 pre-data review

Reviewed PR #2592 at `1c630ba2939faf6df3d3780f3a4a529c785c04b1` on 6 December 2026, independently
of its producer (a different session; the producer's hold was released). **PROCEED** with the
registered i9 adoption run after the one targeted correction below, which this review applies in
the same commit. This review approves running the registration, not the merge: the frozen verdict
decides that. No rule was relaxed, and no data on this candidate has been seen. The only data is
the CI open-route diagnostic, which the registration already discloses and which decides nothing.

## What was checked

- **The rules match the claim's stop test.** Rule 1 (speed) and rule 2 (calibrated RSS) match
  #1795's constants (`bench/a6b_aos6_perch_i9.py` lines 97-111). Rule 3 replaces #1795's flat
  guard bar with the route-scoped rule from the claim question, as the claim's `stop_test`
  requires.
- **Source identity and base.** Master has not changed `src/`, `examples/`, `benches/`, `Cargo.*`
  or `build.rs` since `BASE` `12177e9b`, so no re-pin is needed. `git merge-tree` against current
  master is clean. Between `BASE` and the head, the decoder diff is exactly `src/open.rs` (doc
  lines only) and `src/open/endpoint.rs`, which `check_source` enforces.
- **The census at `BASE` describes the candidate's routes.** Open admission (`OpenCellsOf::cap`,
  `within_cap`, `try_run`'s first pass) is in `src/open.rs` and is unchanged. The candidate's
  `Kernel::induced` returns its end table and has no failure or fallback path, so the endpoint
  cannot move a block between Open and `Segmented`. The arena-size change (six-word nodes) can
  change `edges`' allocation off Wikidata, and rule 2 prices that.
- **The k = 1 route is zero-Open.** `ab` sends `mibz2` at one thread to `BzReader::new`
  (`examples/ab.rs:1308`), and its `Seq` holds `Scratch<Cells>` (`src/read.rs:49`). Neither file
  is in the candidate's diff, so the endpoint is unreachable on those cells.
- **Independent census.** At `BASE` (`cargo build --release --locked --features census --example
  census`, Rust 1.99.1), the six `ab gen` scale-4 guards record **0** Open blocks each (`text`,
  `records`, `random`, `runs`, `pattern`, `onebyte`; each summary line agrees with its TSV). All 12
  guard cells are therefore layout sentinels, and the route-scoped tight bar applies only to
  `mibz2/wikidata/4` and `/10`. `mibz2/wikidata/1` is a sentinel by route.
- **Harness.** All 26 original unit tests pass. VOID handling fails closed on a missing census,
  a census for a corpus that isn't there, parity, codegen identity, incomplete grids and host
  checks. The recipe bundles incomplete runs and does not retry.
- **Gate 1 at the exact head:** every check run succeeded, including `rust`, `miri`,
  `fuzz-smoke`, `moonshot`, `pre-commit (all files)`, `scope`, `no-ai-attribution`, `bench` and
  `pre-commit.ci`.

## The one targeted correction (fail closed)

`open_blocks` classified a cell as zero-Open whenever no run recorded a worker thread in
`thread_cpu`. At one thread that inference is vacuous rather than wrong. `ab` runs no thread
sampler there (`examples/ab.rs`, the `threads == 1` branch), and the route itself is what makes
the cell zero (above). At two or more threads, though, a run with a missing or unparsed
`thread_cpu` field would have turned `mibz2/wikidata/4` or `/10`, which have hundreds of Open
blocks, into a layout sentinel with the lenient bar. The cause would be a recording fault, not the
route.

The correction makes zero require a one-thread cell. Every cell of two or more threads takes the
corpus's census count, whatever its `thread_cpu` record. This only tightens the rule, so C2 is not
engaged. The registration's rule 3 wording is updated to match, and a new unit test
(`test_rule3_parallel_cell_without_worker_record_is_never_a_sentinel`) fails on the original
harness and passes on the corrected one (27 tests in all).

## Observation, not a defect

Section 5 states the expected effect (2.2-2.8% matched, 0.976 on CI's one-lazy-worker diagnostic)
beside a rule-1 bar of 0.970 with CI upper < 0.990 at `mibz2-workers-lazy/wikidata/1`. STOP is a
likely outcome, and the registration says so. The bars are the claim's frozen stop test (#1795's
rule 1, unchanged), and this review does not move them. A STOP binds this candidate and these
bars, not the endpoint's advantage. Any rescue would be a distinct candidate under PERFORMANCE-POLICY
§2b, never a re-run of this one.
