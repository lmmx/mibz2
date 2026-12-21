# Checks on the post-MTF dispatcher

21 December 2026. These checks supplement the measurements in [the
journal](../../../docs/journal/2026-12-21-post-mtf-dispatch.md). All times
in the registered comparison must come from uninstrumented binaries.

## Structured columns and recovery

The original [parity check](parity.json) compares the two pre-change
controls and the paid dispatcher. It covers all six repeated files and
630 transcripts for corruptions, truncations and concatenations. To
exercise the new attempts on data which ordinary encoders would often
avoid, [the structured check](structured.py) uses the independent wire
writer in `tests/common` on [168 more streams](structured.rs). It covers
columns near the two size cutoffs, zero and nonzero start positions,
stripes, short cycles, irregular long runs, more runs than the sparse
bound, incomplete RLE1 tokens, bad pointers and CRCs, a valid prefix and
a full 900,000-row block.

A private copy of the registered candidate records which paths a stream
took. Check reference acceptance and successful bytes against libbzip2
and the serial decoder. Compare delivery up to failure, diagnostic with
position, success counts and entry to streaming recovery at 1, 4 and 10
threads. Use both detected and scalar kernels. Compare each transcript
also to both fixed release-mode controls from `d22f44bb1` and the paid
release-mode dispatcher at `2a8961ca5`. The registered candidate
`bfec3a06e` has the same decoder tree and sorted feature dependencies.

The [504 new transcripts](structured.json) agreed. There were 345 complete
successes without recovery, 99 incomplete runs, 36 invalid pointers, 21
block CRC errors and 3 stream CRC errors. Every error entered streaming
recovery, with identical delivered bytes and diagnostic. Counts below
are numbers of stream/thread pairs with at least one visit. One input
can visit several paths.

| Path | Detected | Scalar |
|---|---:|---:|
| Short block | 141 | 141 |
| Sparse success | 132 | 132 |
| Sparse retry | 105 | 105 |
| Staged success | 114 | 114 |
| Staged retry | 39 | 39 |
| Bounded reserve | 21 | 21 |
| Early capacity refusal | 48 | 48 |
| Streaming recovery | 159 | 159 |

Reproduce from the repository root with a full source history and the
pinned toolchain. Leave Python assertions enabled.

```sh
P=research/composition-probes/post-mtf-dispatch
work=$(mktemp -d)
python3 -B "$P/structured.py" "$work" "$work/result.json"
cmp "$work/result.json" "$P/structured.json"
```

The optional `--reuse` argument accepts a directory of original
parity binaries after checking each digest. Starting from scratch
and reusing the verified binaries gave identical JSON, including
the coverage counts. The digest of the wire inputs and delivery
transcripts excludes the private coverage masks.

## Build checks

The VM exposes five logical CPUs under a four-CPU quota. The default
library run initially tripped the existing available-parallelism check.
Binding the test process to CPUs 0–3 gave 315 passes by default and
327 with the feature, seven ignored in each, plus the two integration
tests. All-target, all-feature Clippy passed with warnings denied.
A clean archive passed whitespace checks. An ignored binary Wikidata
window had prevented the workspace-wide text scan on the first attempt.
The strict traced recipe validator reported zero uncovered inputs.
Local native clock checks and two stock driver rounds verified the
output checks and stable executable identities. Those runs have no
workstation decision weight.

## CI incident record

All three project-step failures below are class A in
[the incident guide](../../../docs/team/CI-INCIDENTS.md).

* PR #3860, head `5bfcbaef4a60b2a99242ce18e7b4cb42d0a1c968`.
  `ledger` job 156789716008 ran `ledger.py --check --require-pr` and
  reported “ledger.tsv has no row for it”. Add the PR-specific software
  row. The `pre-commit (all files)` job 156789716706 stopped during
  `just code-quality` with “taplo:format_files: the file is not properly
  formatted” for Cargo.toml. The subsequent whitespace, machete and
  format checks did not run there. Sort the new feature dependencies
  and refresh the candidate pin and hashes. Both corrections passed
  at `5013760c8fb5fc0fb286a0b7ed598c8e3904c1a4` in jobs
  156799052278 and 156799217796.
* On the superseded feature head, commit checks, package builds,
  frontier, attribution, scope, changelog, typing, fuzz smoke, moonshot,
  version discovery, walk stats and Benchmark passed. The AB plan and
  factorial stack and v5 validations passed, as did the site pages check.
  The other AB jobs, Rust, Python matrix, submit, Miri and remaining site
  build work were cancelled or skipped. Release publishing did not run.
* PR #3861, head `b5589cac10379403e5410837c224cfc7916877c7`.
  The frontier `check` job 156790765885 ran `frontier.py check --pr-event`
  and reported “frontier PR needs its existing Claim: <id> or Claim:
  none first line”. Correct the two-card PR description to begin with
  `Claim: none`. The edited event passed on that same commit, including
  attribution. Ledger, commit, scope, changelog and all-file pre-commit
  passed. Frontier-only scope skipped packaging, Rust, Python, typing,
  submit, moonshot, fuzz smoke and release. The squash record in
  `268015598` names the remaining AB legs with identical inputs to
  green parent `b83e00db8`. Neither registration card issues a signal.
