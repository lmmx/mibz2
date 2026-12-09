# Exact endpoint bootstrap for the labelled g2 constructor

Claim: permutation-constructor-golf--rauzy-endpoint-bootstrap.

This safe Rust probe replaces the initial row scan and individual heap insertion
in #2927 with run-end enumeration and a bulk heap build. The remaining scheduler,
landing wakes, labelled geometry, marked-row transport and consumer are unchanged.
It is a standalone constructor experiment, with no production or queue change.

The exact reference is #2927 at `0ca2ebf958c25d2d22cdefc32ad289240b5e8157`.
`src/lib.rs` and `src/main.rs` were copied from that pin in the frozen protocol
commit `a96279e8`. The measured implementation is `c4cb85944293d99c75329c3c49d7bf162a06f917`.
`data/environment.json` pins the complete source, binary, inputs and toolchain.

## Mechanism and exactness

Every live letter has exactly one top endpoint. Before induction these endpoints
are already in increasing letter order, so the candidate visits them directly.
After the optional fixed descending sweep it collects surviving endpoints and
sorts them. This yields the same ascending candidate coordinates as the reference
row scan. Both evaluate identical geometry, push free events in identical order,
and append each paid event to the same landing waiter. Heap construction changes
from repeated push to `BinaryHeap::from`; the priority tuple `(cell, coordinate)`
is a total order on the unique initial coordinates. Thus both issue the same next
event, and the unchanged transition and notification logic preserve the same
subsequent schedule. No sweep events are hidden from the grammar or mark transport.

The secondary experiment performs one common dense right-to-left free sweep
before either bootstrap. It follows #2897's direction, with #2914's landing wake
retained in the remaining scheduler. This experiment measures handoff cost; it
does not optimize sweep execution. #2926's waiter packing and #2928's endpoint
storage are separate, uncomposed mechanisms. Peer investigation
`rauzy-initial-sweep` independently examines the sweep itself.

`cargo test --release --locked` passes 79,516 exhaustive binary/ternary
column/primary/lane cases, each at zero and one sweep. Every case compares full
issue traces, the complete rule vector, root, marked offset, period, step/paid/tick
counts, and both emitted byte vectors with `Plain`. Another 168 deterministic
cases cover uniform, periodic, long-run and seeded random columns through 8192
bytes. Empty columns, invalid primary and zero lanes retain the reference errors.
Every timed and memory-probe output is also compared byte for byte with `Plain`.

## Measurement contract

[PROTOCOL.md](PROTOCOL.md) is the pre-data decision rule. Five paired alternating
rounds charge run extraction, geometry, optional sweep, endpoint collection/sort,
heap construction, remaining scheduling, grammar, real emission and product drop.
Scanner/MTF and the independent oracle run before the comparison and have their
own acquisition timer. No cached product or oracle trace enters construction.
The existing reference terminal-capacity traversal remains charged to both arms.
A separate `memory` invocation enables the new bootstrap-capacity traversal, whose
timings are excluded from speed conclusions.

These are shared-VM diagnostics on a Xeon Platinum 8573C, pinned to logical CPU 3.
Other independent constructors ran concurrently on CPUs 1 and 2. Core pinning
reduces direct CPU competition but does not isolate cache, memory bandwidth or
host activity. The frozen control-spread rule remains binding. Wikidata was not
available. These data establish no i9 result, decoder adoption or target-machine
speed claim.

## Frozen result

**No overall speed gain established for either bootstrap regime.** The complete
screen has 44 blocks and 880 paired outputs; the four memory children add 60,
all byte-exact. Ratios below are median per-round summed C+E, bulk / scan.

| Family | No sweep | Verdict | One common sweep | Verdict |
|---|---:|---|---:|---|
| text (15 blocks) | 0.9854 | inconclusive | 0.9813 | inconclusive |
| runs (1 block) | 0.9314 | inconclusive | 1.1684 | inconclusive |
| pattern (22 blocks) | 0.9713 | no gain | 0.9365 | local pass |
| random (3 blocks, guard) | 0.9232 | inconclusive | 0.9868 | inconclusive |
| records (3 blocks, guard) | 1.0011 | no gain | 0.9237 | inconclusive |

The pattern one-sweep cell has maximum repeat ratio 0.9595 and reference spread
1.1237, passing its frozen local bar. That does not satisfy the five-family rule.
Six other cells have reference spread above 1.15; the records one-sweep cell also
fails the spread guard. The primary pattern and records cells fail their
performance thresholds. See [data/summary.tsv](data/summary.tsv) for exact values,
including maximum paired ratio and control spread. No unchanged rerun is used
to turn any verdict into a pass.

Separate text-child capacity/RSS observations:

| Arm | Maximum bootstrap bytes | Maximum terminal bytes | Process VmHWM KiB |
|---|---:|---:|---:|
| scan0 | 39,164,430 | 48,859,022 | 81,792 |
| bulk0 | 39,164,454 | 48,859,022 | 82,312 |
| scan1 | 40,854,942 | 45,248,610 | 79,768 |
| bulk1 | 41,903,542 | 45,248,610 | 79,540 |

Capacity observations name their phase, not a maximum over every intermediate
scheduler state. Bootstrap counts include transient endpoint collection, the
outer paid-vector buffer, geometry, ready storage and the original input-run
estimate. No-sweep enumeration needs no endpoint vector, adding only the 24-byte
outer vector allocation. After one sweep, collection/sort adds about 1 MiB at the
largest bootstrap. Peak RSS includes acquisition/oracle and output buffers too;
small differences between separate children are not a memory-saving claim.

The reusable outcome is exact handoff initialization in O(r) endpoint visits
instead of O(n) row probes, plus linear heap construction instead of individual
heap insertion. Sorting surviving endpoints costs O(r_live log r_live) after the
sweep. Existing row-sized geometry/waiter allocation and repeated later scheduler
work remain unchanged; bootstrap improvement alone does not establish a cheaper
whole constructor under the frozen guard rule. Further changes to those larger
costs belong to the independently held readiness/sweep/storage mechanisms. This
bounded bootstrap contribution ends with its complete exact implementation and
scoped measured obstruction; no further unchanged screen or new timing variant
is justified by these observations.

## Reproduce

From the repository root, with its pinned Rust toolchain already installed:

```sh
RUSTUP_AUTO_INSTALL=0 cargo test --release --locked --manifest-path research/permutation-constructor-probes/rauzy-endpoint-bootstrap/Cargo.toml
RUSTUP_AUTO_INSTALL=0 cargo build --release --locked --manifest-path research/permutation-constructor-probes/rauzy-endpoint-bootstrap/Cargo.toml
taskset -c 3 python3 research/permutation-constructor-probes/rauzy-endpoint-bootstrap/run.py /tmp/bootstrap-reproduction
python3 research/permutation-constructor-probes/rauzy-endpoint-bootstrap/summarise.py
```

`run.py` refuses to overwrite an existing output directory. The summarizer reads
the preserved `data/` screen. The standalone executable accepts input, repeat
count, optional `scan0|bulk0|scan1|bulk1`, and optional `memory`. Suffix 0/1 names
the common sweep count, and all constructor arms use eight logical slots.
