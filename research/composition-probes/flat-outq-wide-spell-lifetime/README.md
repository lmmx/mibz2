# Flat OutQ, wide spelling and buffer lifetime through direct placement

**The proposed lent i9 comparison is withdrawn. Do not queue it.** The
[original report](DEC15.md) and [frozen protocol](PROTOCOL.md) concern the
December 15 decoder. The [repair log](RECOVERY.md) records a separate check
of what survives when the same overlay meets 0.5.31 direct placement.

## Decision on 0.5.31

**The VM timing grid is invalid. Do not score it.** The
[eligibility note](results/direct-before-screen.txt) required a
successful library suite under the same conditions. After all 55 raw
rows were recorded, the corrected suite reported a failure in
`parallel::plan_tests::the_policy_here` at `src/parallel.rs:7218`.
The [invalidation record](results/direct-invalidation.txt) preserves
the table's digest. No retry, performance verdict, release claim or
workstation request follows. The following logical counts and output
checks stand independently of the invalid timings.

Linux allowed five distinct cores on CPUs 0–4. Rust's
`available_parallelism()` returned four under the four-CPU cgroup quota.
The unchanged stock test requires the first count to be no greater
than the second. The [stock reproducer](check_topology.sh) extracts
the production topology functions and that assertion from 0.5.31.
[Both it and the staged test](results/direct-topology.txt) fail with
`5 cores of 4 CPUs` under the original affinity and pass on CPUs 0–3.
Changing affinity changes the conditions and cannot repair the grid.
The [test log](results/verified-library.txt) and [per-test table](results/library-matrix.tsv)
record both attempts. Unfinished cases have no verdict.
A separate invalid empty-orbit fixture was corrected before collection.
The [stale test build](results/original-fixture.txt) was stopped after
reproducing the empty-orbit and topology failures. It is diagnostic only.

The structural result narrows the problem. Active direct placement
does not consume the old lending optimization. Read-only projection
delivers its missing plan, but still visits the entire raw stream and
copies the complete logical result. The gate rules out a performance
claim here. For any separately authorized successor, first run the
topology check under the actual measurement affinity and complete
the library suite. A prospective experiment could then price the
remaining copy against hot-page work. This investigation authorizes
no such run.

## Library test accounting

| Build and conditions | Outcome across 292 tests |
|---|---|
| Corrected fixture, original CPUs 0–4 | 285 passed, 1 failed, 6 ignored, 0 unfinished |
| Same corrected executable, CPUs 0–3 | 286 passed, 0 failed, 6 ignored, 0 unfinished |
| Superseded release executable, CPUs 0–4 | 184 passed, 2 failed, 5 ignored, 101 unfinished |

The corrected test executable used opt-level 1 and no LTO to finish
validation within the finite VM window. The superseded diagnostic used
opt-level 3 and fat LTO. The decoder binaries in the grid all used
opt-level 3 and fat LTO. The test fixture is the only difference in
staged Rust source. The original-affinity failure is sufficient to
invalidate the entire timing comparison.

## Why the original plan could not run

[Review #6360317725 and its addendum](../review-3503-flat-outq-wide-spell/README.md)
found a missing admission recipe, an external child that rejected the
compiled validation handshake and an incomplete description of changes
inside unsafe functions. The historical pin is
`c519ca1c3aec60fc5ab3337c70b696ffc122c8ff`.

Replaying necessary Tier 2 conditions also finds scientific blockers.
[The audit](admission.py) reads the supplied TSVs by exact cell, arm and
paired round. It uses the original CPU geometric mean of pair ratios and
ratio of median RSS. See the [full ledger](results/admission.txt).

| Required | Recorded |
|---|---|
| Six ×4 rounds on pool read 2W and whole 2T | Five at 4T on each, zero at 2 |
| Five rounds per guard on pool 2W and whole 2T | Three on pool and zero on whole |
| Guard CPU and RSS ratios at most 1.02 | full_wide random CPU 1.05239 and text RSS 1.03051, e_wide text RSS 1.03116 |
| Evidence for ber_wide | No Tier 2 rows. er_wide lacks buffer separation |

Those short guard records cannot establish population regressions. They
also cannot establish the frozen non-regression condition. The historical
driver compared error kinds between serial and whole for its six examples.
It checked only rejection on the two pools. Its examples do not cover all
specified malformed cases. This suffices to withhold admission without
assuming that any missing evidence would have been favourable.

The [exact registration](withdrawn.json) is preserved as a historical
fixture with canonical digest
`242ba8d385c5a3c279c0451508086e2e9be8ee7930b554fb11bd61ac40dc9cab`.
Its candidate and executable hashes refer to the pre-repair branch.
A digest or role update would define a new experiment. No active recipe
remains, so there is no Justfile admission target. The standalone
[validator](validate.py) checks both batch grids with a real compiled
`ab validate run`, requires all four compiled external replies and checks
rejection of malformed commands. It cannot authorize a run. Replay
`score.py --carry` only in the historical checkout. See the corrected
[B5 audit](B5.md) for all eight sites.

## Dry validation of the withdrawn lent plan

[The compiled log](results/compiled-validation.txt) checks the four
external child replies and both ten-round grids. Its head is the adapter
pin. The children are genuine `examples/ab.rs` binaries built with the
low-optimization dry-validation profile in the log. The child wrapper
still checks four distinct hashes. A separately built standard release
`ab` also validated rounds 0–9 and 10–19 using the same children.
There are no paid measurements in either dry run. They establish
command compatibility only. The registration's historical digest,
candidate and admission status are unchanged.

## What changed on 0.5.31

The original buffer separation operates in the lending pool. Its
in-place page settlement is armed from `decode_owned`. Direct placement
has another pool and calls plain `invert_runs`. The
[direct witness](results/direct-carried.txt) observes 932 OSF spells on
Wikidata ×4, zero arming calls and a complete late RLE1 scan and CRC.
The same whole API observed on an ordinary VM normally takes another
route. We substitute only the thread-local machine description for the
ten-thread cell and record the actual successful width. The native
four-thread cell uses the real machine description.

The [adapter](connect.py) applies to the isolated full stack only. It
keeps a small and a large raw vector in each pending buffer. It carries
one absolute edit list, the exact length and the CRC of the projected
prefix from spelling into placement. The [read-only cursor](project.rs)
leaves the raw buffer and every live code page untouched. The final
worker still owns disjoint destination bytes and runs the unchanged
block CRC check. Ordered stream validation still follows worker joins.
The extra vector, sparse records and hot CRC operations are paid.

## Measurement boundary

Every row starts a fresh process. The API timer brackets
`decode_parallel(&data, threads)` and receives the contiguous Vec. Input
loading precedes it. Dispatch, any fallback, worker setup, allocation,
inversion, CRC, output writes and assembly are inside it. Wall time and
`wait4` process totals also include reading the input, a wrapping
little-endian u64 sum over the complete output (zero pad the final
word), release and exit. CPU sums all threads in that process. The
independently decoded folds are `7a6d88e87877ba40` for ×4 and
`238229c819372e45` for ×1. Width zero denotes the native route with no
direct grant. [Raw rows](results/direct.tsv) record each grant, complete
length, binary SHA-256 and fold, plus user and system time, faults and
context switches. Output SHA-256 and the exact errors were checked
before timing on those binaries.

The machine override selects release code paths on a Xeon Platinum
8573C VM sharing a four-CPU quota. Multiple compilers and other work
were active. No exclusive window was available after two waits. All
rows used the same unpinned settings. Elapsed time includes contention
and descheduling. Even paired log intervals would depend on a
repeated-pairs assumption. They cannot correct changing interference
or establish workstation performance.

The [pre-screen note](results/direct-before-screen.txt) predates the
first row. The [collector](screen_guard.py) watched the corrected test
logs and used a last-start cutoff at 15:19:10 UTC. The budget ended at
15:20 UTC. It permits one pass and retains partial rows. No retries.

## Route and work accounting

[Carried](results/direct-carried.txt) and [projected](results/direct-project.txt)
are separate instrumented runs, both at width ten. The two builds have
the same output SHA-256, 1,724 plans and 48,116 edits. In the
allocation trace below, the comparison is stock versus projected.

| Observed work | Carried | Projected |
|---|---:|---:|
| OSF blocks | 932 | 932 |
| OSF blocks returning an exact edit plan and CRC | 0 | 932 |
| Raw bytes reaching the post-inversion scanner | 838,826,228 | 35,580 |
| Logical bytes read for CRC during placement | 838,800,784 | 35,568 |
| Raw length growth requested on the runs route | 445,486,340 | 38,729,904 |
| Bytes written into the contiguous result | 838,800,784 | 838,800,784 |

The scanner and CRC now run earlier. Final placement still writes all
838,800,784 bytes. A page revisits at most four bytes after consuming
at least 8,188. The 932 spells therefore revisit at most 409,764 raw
bytes at internal seams (under 0.05%). The 91.3% smaller
growth gap is a single observation of length reuse under dynamic
scheduling. Actual stores and allocation savings remain unknown. The old in-place settlement method remained unarmed
on both accepted direct paths.

An independent [untimed syscall trace](results/direct-maps.tsv)
([summary](results/direct-maps.txt)) on each matching binary records 108
writable anonymous mappings each. Both shrink a 962,318,336-byte mapping
to 838,803,456 bytes in place. Counts of 901,120 to 1,802,240-byte remaps
are 54 and 43 respectively. Those are process-level events and do not
identify the requesting Vec. The OSF path can ask for inline slack just
after the direct planner reserves n bytes. The remaining allocation
pattern is consistent with that. Mapping sizes include page rounding,
do not measure touched pages and do not cover every allocator operation.

[The heterogeneous stress case](check_edits.py) re-encodes 2.5 MB of
real text with repeated-byte lengths 4, 5, 6, 129 and 255 interspersed.
All three blocks projected, with 1,647 edits and 114,476 bytes of net
growth. [The trace](results/direct-edits.txt) includes exact BlockCrc and
StreamCrc errors in the first stream and after another complete member.
This reaches the direct placement consumer on positive growth where a
short artificial runs-only file usually refuses the speculative budget.

## Reproduction

Use a clean checkout of this repaired probe. The decoder code was
frozen at `133627972a18e62983df09a16045c5378b9bb580`. The only
subsequent Rust change is a test fixture under `#[cfg(test)]`.
See [compiler, inputs and digests](results/direct-provenance.txt).
The decoder builds use rustc opt-level 3, fat LTO, one codegen unit and
the shipped out-scratch-flat feature. The public call records a single
relaxed store after a direct grant in every timed binary. Instrumented
builds for the structural witness are separate. Spell uses the exact
#3492 B3_movups source via the #3567 transfer overlay. Carried uses
the earlier full_wide stack on current sources. Lifetime is carried with
direct buffer separation only. Project adds read-only settlement.

Prepare the ordinary `corpora/wikidata.bz2` input from bench-data.
The four-copy file is literal input concatenation. No decoded member
or metadata is reused. The input and independent output digests are
checked in [the builder](direct.py).

```sh
d=research/composition-probes/flat-outq-wide-spell-lifetime
python3 -B "$d/admission.py"
python3 -B "$d/test_admission.py"
python3 -B "$d/test_score.py"
python3 -B "$d/test_screen.py"
python3 -B "$d/maps.py" report "$d/results/direct-maps.tsv"
python3 -B "$d/check_rows.py"
```

These commands describe correctness checks on the recorded VM.
Use a valid local CPU list within the available quota elsewhere.
They do not grant admission, extend this check or reopen the historical
screen. The two recorded conformance logs were split by build availability
([four binaries](results/direct-four.txt), [lifetime](results/direct-lifetime.txt)).
Each guard comparison checks ErrorKind, block, bit and payload or the
SHA-256 of the complete returned bytes. `check_edits.py` additionally
requires the instrumented build.

```sh
cat corpora/wikidata.bz2 corpora/wikidata.bz2 corpora/wikidata.bz2 corpora/wikidata.bz2 > corpora/wikidata_x4.bz2
bash "$d/check_topology.sh" 0-3  # on the recorded VM
python3 -B "$d/direct.py" witness carried project
python3 -B "$d/direct.py" build stock spell carried lifetime project
taskset -c 0-3 cargo test --release --locked --lib --manifest-path target/flat-direct/project/Cargo.toml -- --test-threads 2
python3 -B "$d/verify_direct.py" stock spell carried lifetime project > target/verified.txt
python3 -B "$d/check_edits.py"
python3 -B "$d/check_seams.py"
```

Allocation tracing is separate from timing. The address-free TSV keeps
the sizes, operation order within each thread, mapping flags, and whether
the base changed. Thread identifiers are ordinal numbers within a
process. `brk` records distinguish queries and updates only.

```sh
mkdir -p target/maps
for arm in stock project; do
    strace -qq -ff -e trace=mmap,mremap,munmap,brk -o "target/maps/$arm" \
        "target/flat-direct/$arm/probe" corpora/wikidata_x4.bz2 service dump \
        2>"target/maps/$arm-width" | sha256sum > "target/maps/$arm-output"
done
python3 -B "$d/maps.py" capture target/maps > target/direct-maps.tsv
```

The archived lent contract has its own untimed `python3 -B "$d/validate.py"`
dry run. It does not time the adapter or test the service machine.

## Controlled follow-up: Word-Monoid Deferred Direct-Spell (`monoid-direct/`)

A prospectively registered follow-up ([`monoid-direct/PROTOCOL.md`](monoid-direct/PROTOCOL.md),
[`monoid-direct/PROTOCOL_V2.md`](monoid-direct/PROTOCOL_V2.md),
[`monoid-direct/README.md`](monoid-direct/README.md)) tested whether a 100%-safe
(`#![forbid(unsafe_code)]`) Word-Monoid RLE1 projection with single-word count-byte
replacement can eliminate `buf.pre` materialization, out-tail evacuation, and the
final 838.8 MB copy on 0.5.31 direct placement, evaluated under verified quota-aligned
affinity (`0-3`, stock `parallel::plan_tests::the_policy_here` PASS, 284/284 library
tests PASS) and exclusive heavy-lock windows.

- **Verdict for `monoid` / `monoid_sd` (`v1`) and `monoid_sd_v2` (`v2`): HOLD.**
  The construction eliminated 99.996% of `buf.pre` (`35,580` B vs `838,826,228` B across
  all 932 Open blocks), cut Callgrind `Dw` by `-38.24%` and `D1mw` by `-33.49%`, and
  lowered peak RSS by `-11.5 MiB` (`0.9875×`) and Sys CPU by `-5.1%`, but `v2` still
  cost `1.0990 [1.0079, 1.1983]` API and `1.0876 [1.0019, 1.1806]` CPU vs `stock`
  (`1.1834` vs `project`) because walking `106.27M` `u16` tour codes (`81.3%` 1-byte
  literals interleaved with multi-byte words) cost `59.30M Ir` and `597K Bcm` vs
  `8.08M Ir` and `1.7K Bcm` for AVX2 `rle::find_runs_avx2`.
- **Clean VM replication of `project` control:** Under the verified `0-3` topology
  and exclusive heavy lock, `#3503`'s `project` arm replicated `0.9302 [0.8761, 0.9877]`
  (Grid v1) and `0.9287 [0.8831, 0.9766]` (Grid v2) API vs `stock` (6/8 wins in both,
  CPU `0.9260` / `0.9297`, Sys `0.8657` / `0.8165`, RSS `0.9916` / `0.9906`, Callgrind
  `-11.92% Ir` / `-19.77% Dw`). VM diagnostic evidence only; no workstation queue action.

