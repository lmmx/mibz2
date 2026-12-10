# Strict-only deferred suffix splice on actual Open traces

**Logical opportunity: 4,860,704 packed link stores avoided (57.80%) against the
explicit scalar schedule.** This is a census with exact phase-boundary checks,
not an implemented optimization or a prediction of generated instructions or wall time.
Production and the i9 queue are unchanged.

The 12 pinned Wikidata windows contain 431 whole blocks and 209,700,196 decoded
bytes. The shipped `OpenCells` dispatcher executes **Open Narrow on 233 blocks**
and falls back on 198. Here “OpenCells” is the public wrapper's historical name;
this instruments `src/open/endpoint.rs`, not `src/cells.rs`. No Wide block occurs.
All blocks' bytes and CRCs match Plain, on both complete executions.

| Phase exit | Phases | Distinct strict cuts | Explicit scalar stores | Deferred stores | Avoided |
|---|---:|---:|---:|---:|---:|
| Tie | 380,179 | 1,055,234 | 5,275,809 | 2,051,277 | 3,224,532 |
| Reversal | 277,642 | 626,855 | 3,134,198 | 1,498,026 | 1,636,172 |
| Full-turn seam | 9 | 9 | 0 | 0 | 0 |
| Arena, remaining, common-tail or spiral | 0 | 0 | 0 | 0 | 0 |
| **Total** | **657,830** | **1,682,098** | **8,410,007** | **3,549,303** | **4,860,704** |

There are **233 remaining-row returns and zero arena-growth returns**. Every
remaining-row return follows a tie, so it finds no pending strict suffix. There
are 986,872 proper ties in total, zero common-tail removals and zero executed
spiral batches. Only ties with a preceding nonempty strict phase appear in the
table. All nine seams are single-loser adjacent identities; there is no saving
from complete turns on these actual traces. Ties and reversals supply the gain.

A phase contains a mean 2.557 distinct losers, median 1, p90 4, p95 7, p99 25,
maximum 291. Singletons account for 396,482 phases (60.27%). The 261,348 phases
with at least two losers carry 76.43% of strict cuts. Side 0 avoids 1,558,778 of
3,160,596 stores; side 1 avoids 3,301,926 of 5,249,411. The full integer histogram
and exit/side totals are in [results/summary.json](results/summary.json); each
block's grouped raw rows are retained in [results/trace.tsv](results/trace.tsv).

## What was counted and checked

[registration.md](registration.md) freezes the question, input, decision and
90-minute budget. The control is master `cae52bc5cc3cff0d8d35d90b2b90c19ef5249499`,
with its production endpoint source unchanged. [prepare.py](prepare.py) copies
that exact commit to an ignored build directory and adds observation calls;
[results/instrumentation.patch](results/instrumentation.patch) is the complete
diff. Actual joins, survivor handles, rule IDs, widths, arena allocations and
scalar link updates are untouched. Rust is 1.99.1, as recorded in
[results/rustc.txt](results/rustc.txt).

A strict phase fixes the winner and active side, and ends before a tie, reversal,
common tail, spiral batch or either `eliminate` return. It also ends immediately
after consuming the winner's **original active-side successor**, the full-turn
seam. Testing only the moving tail's current predecessor against the winner
would miss multi-loser seams: scalar insertions have already changed that link.
The instrumentation asserts that no loser repeats within a phase.

Each scalar strict step costs 0 final packed stores for adjacency, 4 for a
one-node middle, or 5 otherwise. Each deferred suffix costs
`6 - [k=1] - [one-node middle]`, or 0 at a full turn. All exit materializations
are charged. Width stores, handle writes, rule work, reads and stack spills are
outside this packed-link ledger and remain costs.

For **every real phase**, the tracer lazily retains each touched packed word's
original value, independently composes the journal's six final assignments,
merges destination aliases and compares every touched final word against the
unchanged scalar execution. It also verifies that the count of words whose
value changed equals the deferred store formula. The maps and sets used for
this proof are instrumentation only; they are neither a proposed cache nor an
implementation cost estimate.

The tracer's independent list-edit test covers both sides, lists of 2–9 nodes,
every winner position, partial phases and more than two turns, checking the
seam location and final links. The existing journal checker also passes all
126,871 single steps, 158,323 suffix splices and 48,659 cache-window steps; the
last category is reused validation only, not an investigated cache arm.
[results/tracer-tests.log](results/tracer-tests.log) and
[results/finite-checks.json](results/finite-checks.json) retain the checks.

Two full corpus executions produced byte-identical trace files; their hashes
are in [results/reproduction.json](results/reproduction.json). The first census
version is preserved in `trace-v1.tsv.gz` and `summary-v1.json`; version 2 adds
explicit return counters and portable input filenames, without changing phase
segmentation or any counted stores. It also carries the standalone tracer test.

## Interpretation and next implementation

The frozen diagnostic passes: exact schedules hold and aggregate avoided stores
are positive. It earns a **strict-loop range descriptor prototype**, preserving
the scalar join and rule sequence, first on Narrow. Retain the original successor
and suffix endpoints; commit before tie/reversal, arena growth and remaining-row
return, and reset at a full-turn identity. No loser array or preliminary scan is
needed by the mechanism. Keep the median-one phase fast: most phase entries
cannot amortize extra bookkeeping, even though longer phases carry most cuts.

The next paid comparison should start from unchanged production, check bytes,
LF arrows and exact rules, then compare pinned Rust 1.99.1 generated instructions
and stack traffic. PR #2982's proper-tie rewrite saved source-attributed stores
but increased actual constructor instructions/stores; that STOP remains intact.
This ledger licenses no speed claim and does not depend on that failed rewrite.
A production claim and its normal gates are separate from this completed census.

## Reproduce

Provide the 12 `w00.bin`–`w11.bin` files from `bench-data`'s
`windows/wikidata-20261019/`; the script verifies every `bench/wikidata.json`
digest before running. With Rust 1.99.1 available:

```sh
bash research/composition-probes/open-strict-suffix-price/run.sh \
  /path/to/windows/wikidata-20261019 target/suffix-reproduction
python3 docs/journal/2026-12-08-routing-and-spelling/endpoint_packed_words/check.py
```

Compare `target/suffix-reproduction/trace.tsv` and `summary.json` with the
committed files. The raw trace is deterministic; no timing fields are collected.
