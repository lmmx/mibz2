# Worker-count recalibration for the 0.5.30 candidate

The 0.5.30 candidate is master `932299414300` (the merge of #3468; `src/`, `Cargo.toml` and `Cargo.lock` equal to every later master head, which changed only research and frontier files). It contains one default-path change since 0.5.29 (`v0.5.29`, `13b237d20a70`, the base for the subsequent §3.5 preflight): four to seven requested default workers take the lazy OpenCells kernel at full count (#3468, the reviewed #3431 candidate). On the i9 the shipped trims already select Open at 4, 6 and 7; five is the changed cell.

Run `bench-recalibrate-0530` from `bench/recalibrate-0530`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin.

## Why the sweep is required

A kernel change at a worker count changes what a worker costs (RELEASING §5c.1: work per block, working set and scratch layout), including where the Open and eager kernels cross over. The #3431 fixed-count screen found Open ahead of eager at every judged 4–7 Wikidata cell and left the neighbouring trims untouched, but a screen of that kind is not the worker-count sweep.

## Frozen design

The 0.5.29 design is reused unchanged (`2026-12-15-recalibration-0529-registration.md` and its amendments, through the 0.5.26, 0.5.25 and 0.5.24 designs): pinned grid 4, 6, 8, 10; unpinned grid 4, 6, 8, 10, 12, 16, 20; Wikidata ×4, text and random; twelve paired rounds; the same placements, settles, guards and memory gate; each placement one Holm family at α 0.025; and the in-memory dispatch family (`mibz2-inmem` against `mibz2-mem`, unpinned at 10, 12, 16, 20) scored by `bench/two_arm.py`. The harness carries the eager occupancy arms (`mibz2-oce-N-S`) of the 0.5.29 repair on today's compiled-arm structure (`Decoder::OccupancyEager`), so the sweep can still compare the other kernel at each count. Only the recipe name, output directory and decoder pin change. `tests/recalibrate_arms.rs` is carried unchanged and asserts that every shipped reference is still the arm the default builds.

Nothing about the rule moves: an ADOPT is recorded (C2) and needs its C6 review and then the §3.5 preflight on the retuned pin; the dispatch family's frozen verdict stands as scored (the 0.5.29 text-cell reading is carried as the same reported trade-off, not re-opened); a VOID family is repaired under the existing rule.

## Prediction, recorded before the data

Open is already the shipped kernel at 4, 6, 7 and the unpinned counts above them on the i9, so those references should not move. The new default at five is not a sweep cell. The likeliest finding is therefore no adoption in any family. If one occurs, the likeliest is the dispatch family's text cells again. No MONODROMY contention-model prediction is computed (§5c.3); that is recorded as not run, not as agreement.

Record the physical bundle digest, run commit, decoder pin and every family's verdict. Publication stays blocked until `bench/release_preflight.py verify` passes on exact-pin evidence.

## Compiled plan repair before dispatch

The original #3483 regression test still required rejection of the now
supported eager occupancy arm. On 37a59d4df2ffd3e73c43b9a8a958b7af5e4913ee
that case instead created the common rows file and contaminated both
following assertions. Validate the eager arm and the real reader pair as
supported. Check malformed eager arms and both unsupported dp names after
a valid arm with independent paths for each negative case.

`just validate-bench-recalibrate-0530` builds the locked release binary
and walks the same 4 pinned, 7 unpinned and 4 dispatch calls with
`ab validate run`. It also checks the dry and optional diagnostic arm
lists. The shallow checkout check hashes the exact tree entries from
`git ls-tree 932299414300129270dc412b9320aa1b31fc213a -- src Cargo.toml Cargo.lock .github/ci_scope.py`.
The full recipe retains the git comparison to that commit and validates
the whole grid again using the measured binary before opening the first
row. The untimed preflight checks child success and SHA-256 agreement
across every arm. No timing parameters, hypotheses or verdicts changed.
