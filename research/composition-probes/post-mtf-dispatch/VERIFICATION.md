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

## Repeated files with ten workers requested

[Observe the actual routes](routes.py) in private copies of the
registered source. Record the result of the count check, early cap
prepass and attempted consumer at each compressed marker. Refuse a
different path on a later repetition or a mismatch to any original's
row count, output length or predicted family. Compute no block times.
Compare every byte to the reference and require no streaming retry.

```sh
python3 -B "$P/routes.py" "$work/routes" "$work/routes.json"
cmp "$P/routes.json" "$work/routes.json"
```

The [two layouts](routes.json) agreed on all 1,868 delivered blocks
per layout and 979,105,736 bytes. Counts below are per original file.
All attempts of the two new consumers succeeded.

| Corpus | Observed route |
|---|---|
| Wikidata | 233 fused Open, 150 small count refusals, 48 columns |
| text | 4 staged after a cap refusal, 4 staged after a count refusal |
| runs | 1 staged with the bounded reserve after a cap refusal |
| pattern | 6 sparse inversions after a count refusal |
| records | 3 columns |
| random | 3 columns |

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

## Matched clocks

Using the same Rust 1.99.1 toolchain, [rebuild both fixed controls](control_code.py)
from the untouched parent and from PR #3860 at `5013760c8` with the
dispatch feature off. Require the v5 machine-code checks on both sides,
identical feature lists, instruction flags and inspected functions,
then compare the complete ELF `.text` sections byte by byte. All four
pairs agreed. The [section digests](control_code.json) cover 864,182
and 870,374 bytes for default M and RBSM, and 892,998 and 899,462
bytes for jcc32. This is a local control check. On the i9 the registered
build separately audits all six clocks.

```sh
P=research/composition-probes/post-mtf-dispatch
python3 -B "$P/control_code.py" | cmp - "$P/control_code.json"
```

## Archive checks

[The reader](readback.py) checks the started, batch, evidence and ended
receipts, source head, roles, registration and budget. It verifies each
bundle at its cited evidence commit and compares the earlier batch files
to the final ones byte for byte. Only the full, matching dispatch grid
can reach the unchanged [decision code](i9/score.py). Rehearsal on the
original v5 archive verified all four bundles and 6,144 samples. It
returned no dispatch verdict. All 13 changes to metadata or partial bytes
in the [negative tests](test_readback.py) were rejected.

Use Python with tar extraction filters and a checkout containing the
source pin, the reviewed head and the evidence branch.

```sh
git fetch origin evidence:refs/remotes/origin/evidence
python3 -B "$P/readback.py" --check-v5
python3 -B "$P/test_readback.py"
# Once the exact attempt ends, supply its recipe/timestamp-head and ready SHA.
python3 -B "$P/readback.py" "$attempt" --pin "$ready_head"
```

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
  green parent `b83e00db8`. All 26 jobs in run 50805692216 subsequently
  passed. The exact-head checks command returned success. Neither
  registration card issues a signal.

## Sensitivity of the local totals

Each of the six shuffled schedules was followed by its reverse. Omit one
such pair at a time from all three arms, keep every original, and recompute
the sum of per-block medians on the other ten sweeps. Ranges over those
six omissions describe sensitivity to a single pair. They give no
confidence level and add no samples.

| Local downstream ratio | Default range | jcc32 range |
|---|---:|---:|
| Wikidata / star | 0.9906–1.0010 | 0.9647–0.9868 |
| Wikidata / base | 0.9238–0.9329 | 0.9281–0.9410 |
| text / star | 0.9025–0.9442 | 0.8572–0.9129 |
| runs / star | 0.5797–0.6709 | 0.6816–0.6899 |
| pattern / star | 0.0892–0.0939 | 0.0850–0.0904 |
| records / star | 0.9374–1.0077 | 0.9433–0.9998 |
| records / base | 1.0341–1.0765 | 1.0148–1.0653 |
| random / star | 1.0490–1.0687 | 1.0391–1.0797 |
| random / base | 1.0335–1.0631 | 0.9841–1.0442 |

Every numerator is the paid dispatcher on the indicated file. The
records and random differences survive dropping any one pair against
base and star respectively. Both use the column path, which never
calls the new record dispatch. Its four main kernels have matching
instruction listings and identical byte counts across all three
instrumented arms and all three uninstrumented local clocks, within each
layout. The check preserves instruction offsets, branch target labels,
padding and operands except for link addresses and RIP displacements.
It cannot compare referenced data, the callers, placement or cache state.
For example the 6,714-byte reverse LF walk in default starts at offsets
32, 48 and 48 modulo 64 for base, star and route in both sets of binaries.
In jcc32 its 6,858 bytes start at 32 in all six. There is no basis here
to assign the differences to an instruction, to induction or to alignment.

Recompute all contrasts with `python3 -B "$P/sensitivity.py"`. To include
the static check, add `--binaries "$work/final" target/post-mtf-i9` using
the preserved [paired builds](paired/builds.json) and clocks from
`5013760c8`. This only reads files. The four symbols are Segmented's
`invert_in_place`, reverse `room_segments`, `unrle_avx2_2load` and
`clmul_update`. Keep the original rule, timing limit and hardware gates.

## Current source and workstation gate

All reported PR #3860 checks at `5013760c8` passed, including the Test,
CI, Miri, documentation and AB workflows. The repository's exact-head
checks command returned success. The actual AB manifest for this head
lists 24 live recipes. It omits this one because the pin has no live
row yet. Its local traced validation is useful for preparation only.
Check the manifest again on the row-carrying reviewed head before
requesting a signal. Keep the release reservation and priority intact.
For an observed example, the workstation recorded admission refusals
at evidence commits `8a168deb0` and `12d74652b` on 21 December at
17:40 UTC. Both jobs had a ready tag but no live row on their pin.
Neither was a dispatcher attempt. Check `refusals/<recipe>/` as well as
`receipts/<recipe>/` on the evidence branch.

If release preparation lands first, protect the matched controls.
The release proposal at `73b4712404059afb695e0d37ea2fbfdedfda178a`
adds the star features to its defaults. Applying just the decoder,
manifest and integration-test diff of #3860 to a private archive of
that proposal preserved every existing feature and default. All four
dispatcher unit tests, both integration tests and formatting passed.
This check also found a pending shared ledger append conflict. Neither
release files nor any default were edited on either branch. The registered
source checks and compiled control checks must still pass on the
experiment's own head. In particular, a base built by enabling M on
top of the proposed new defaults would already include RBS.

Repeat the compatibility check on the revised proposal,
`11f684fcbc71582033cd770a44cf5d801adeb94a`. Apply only the same five
files from `git diff b83e00db8 5013760c8` to a private archive. Removing
the added opt-in feature from the parsed manifest gave the original
manifest exactly. Formatting and all four dispatcher unit tests passed.
With the verified Wikidata file in `MIBZ2_WIKIDATA`, run the proposed
route tests and the dispatcher tests without a timer.

```sh
cargo test --locked --offline --release --features kernel-hits,post-mtf-dispatch \
  --test kernel_routes --test post_mtf_dispatch -- --nocapture --test-threads 1
```

All four tests passed with no skips, including 12 damaged-stream cases.
The pooled engine and the lent in-memory reader used retained ranks,
BM8 and V6 on all 233 Open blocks. The direct contiguous path captured
233 Programs, built no retained ranks and did no V6 settlement. All
three had 190 AVX2 scanner hits. This local routing test exercises the
proposed API split. It has no weight in either hardware decision.

## Compatibility after the streaming worker change

On 22 December, compare master `b100254e9106882bf97cbf8bf9a04c80b5f77da8`
with the prospective merge tree `e5e3667912350268e17979bc25d2a3dc5194eadc`
of that master and candidate `49f4f9b2ff258348eefb415bbe293e27837942e4`.
Use separate private archives, locked release builds and the registered
single-copy Wikidata file in `MIBZ2_WIKIDATA`. Run
`cargo test --locked --offline --release --features kernel-hits --test kernel_routes --test service_default -- --nocapture --test-threads 1`
on the former, adding the `post-mtf-dispatch` feature and
`--test post_mtf_dispatch` on the latter. The first six and all eight
tests on the merged code passed, without skips. Both rejected the same
12 damaged inputs. All 64 counter lines (four paths, 16 sites) matched,
including 233 rank builds, 233 BM8 eliminations and 233 V6 walks on
the factorial engine. The six-worker plan applies to the streaming
fallback at this cell. The normal recycled engine still uses the
requested ten threads. These are local compatibility tests only.

## Exercising the complete reader

[The contract test](test_grid_readback.py) feeds the reader four in-memory
archives in the order of the dispatch registration. All wall times and
resource counts are synthetic. The attempt has an impossible date. Only
the shape and host facts come from the checksum-checked v5 archive.
[The six disassembly records](local-audit.json) come from the local
smoke test of `5013760c8`. All six clock file digests and the digest of
the stock driver matched the local binaries again on 22 December.
The registration at this commit is byte-identical to the one at
`49f4f9b2f`. No signal, trial, evidence record or score is published
by the test.

Each of the two successful cases must traverse 5,184 cells and match
its specific joint criterion. Five valid grids must give HOLD, including
a Wikidata case with a ratio of 1.000 by construction. Alternating
the log effect between twelve-round cycles leaves its ordinary interval
too narrow. The registered wider interval correctly blocks retention.
Sixteen damaged fixtures must fail despite recomputed archive checksums.
They include a wrong hash shared by every arm on one file, a missing
scanner marker in one control and different binaries across batches.

Run in a full checkout containing the smoke-test commit and
`origin/evidence`. Both suites passed on 22 December.

```sh
P=research/composition-probes/post-mtf-dispatch
python3 -B "$P/test_readback.py" -v
python3 -B "$P/test_grid_readback.py" -v
```

## Validation boundary on 22 December

As of 09:41 UTC the exact-head checks on PR #3860 at
`49f4f9b2ff258348eefb415bbe293e27837942e4` passed. The manifest
still omits this recipe. The local strict validator reported zero
uncovered reads. A validation of this checkout cannot substitute for
the exact ready pin's manifest. The checked registration digest is
`b6df1f13dac52cca865383e24e65b35120108a7244abf6b93a48694f36345440`.
The source, criteria and experiment budget are unchanged.

The code and validation-input reservations are released. Their
completed work is preserved at the PR head. The independent review
and waiting run are on master through #3861. The review continuation
pins the checked head. Before any request, check current admission,
the release hold, the full queue history and the receipt and refusal
trees. A first live row on the candidate needs queue authority. Obtain
review and CI at the row-carrying commit and check its actual manifest.
Do not request a signal on the earlier head. The 88 signalled entries
reported at this checkpoint all had evidence. There was no dispatcher
row, tag, receipt or attempt. No physical seconds were spent.
