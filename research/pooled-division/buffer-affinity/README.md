# Writer-affine output recycling

Diagnostic, not a production change. Change only the pool's output reuse order.
Each completed block stores the ID of its worker. The existing shared free list
holds the owner ID beside the buffer. On a new block, select the newest buffer
written by the requesting worker; on a miss, fall back to the same shared LIFO.
Both arms retain every available buffer up to the same capacity. No worker
waits for its own buffer, and ownership is not carried past the next decode.

This can reduce changes of writer for output pages, a distinct hypothesis from
fresh allocation or peak buffer occupancy. Same-worker counts are not cache
counters. The OS may move a worker to another core; the consumer still reads
the data; Open scratch is unchanged. The extra bounded search and vector
movement are charged. A blank or negative wall result does not rule out other
sources of pool contention.

Run the standalone example on canonical Wikidata (the file digest must match
the existing corpus receipt), four copies, eight and nine workers, seven pairs
with alternating arm order. Both policies are verified byte-for-byte against the
reference before timing; the measured sink does not copy. Report paired wall
ratios, fresh picks and foreign-writer fractions. VM timings are diagnostic.
My go/no-go rule for an i9 candidate is at least 30 percentage points fewer
foreign-writer picks among reused buffers and no VM median regression above
3% at either worker count. An i9 transfer still needs wall time and DIMM bytes.

## VM observation, 8 December 2026

Base commit: de58e8b8b61506fa92c856a4ced4e4ec9af0d712. Input digest:
82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.
Rust 1.99.1. Both pool tests pass, including injected false candidates and
truncated streams. The exactness passes verified all bytes of x4 at 8 and 9
workers against the ordinary decoder. The candidate never fell back.

| Workers | Other-writer reuse, LIFO → affinity | Median paired wall, affinity / LIFO |
| --- | --- | --- |
| 8 | 83.5% → 15.7% | 1.003 |
| 9 | 87.2% → 28.9% | 1.020 |

In every valid timed pair the number of fresh buffer picks was unchanged
(32 at 8 workers and 36 at 9). The 9-worker wall sample contained two large
slow rounds on the affinity side. No speedup or hardware traffic reduction is
established; the predeclared median/count screen does justify an i9 traffic
test if this lever is pursued. See `vm.tsv` for all seven alternating pairs
at each worker count.

    cargo run --locked --release --features pooled-division --example pooled_buffer_affinity -- /path/to/wikidata.bz2

## i9 registration (frozen before data, 8 December 2026)

Claim `pooled-buffer-affinity-i9`. Diagnostic only: `decode_pooled_with` keeps the shared LIFO,
and no production path, adoption or release gate changes.

**Question.** On the i9-10900K, does writer-affine recycling change the pool's wall time or its
memory-controller (DRAM) bytes per decode against the current shared-LIFO pool, at 8 and at 9 pool
workers? The pool's eight-against-nine run (oracle-crossing `pool8`, pin 7e477d58) found the ninth
worker adds about 0.5 GB per decode at flat wall; this asks whether the writer of a reused output
page is part of that traffic. The VM above cannot see DIMM traffic.

| arm | pool workers | reuse |
|---|---|---|
| `L8` | 8 | shared LIFO (the current pool, the control at 8) |
| `A8` | 8 | writer-affine |
| `L9` | 9 | shared LIFO (the current pool, the control at 9) |
| `A9` | 9 | writer-affine |

**Child** (`src/main.rs`, its own crate here). One process per decode. An untimed pass under the
arm's own policy and worker count pipes every byte to `sha256sum`, which must equal libbzip2's
digest of the input. After a 100 ms pre-spin the timed pass decodes once more through
`decode_pooled_with_reuse` with a sink that folds every delivered byte (eight-byte wrapping sum,
no copy) and must reproduce the untimed pass's fold and length. `threads` is 10 (used only by the
pool's whole-input fallback, which must not fire). The child reports the timed pass's
same-writer, other-writer and fresh picks.

**Frozen contract.** i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`
(the child's profile: fat LTO, one codegen unit), clean checkout at the ready pin; Wikidata x4
(838,800,784 decoded bytes) against libbzip2; memory-controller reads and writes and system-wide
cycles and reference cycles counted only around the timed pass (perf control FIFO), corrected by
an idle reading before each child; package temperature before each child. 12 complete paired
rounds, arm order from `random.Random(20261208 + round)`, per-child timeout 180 s. One attempt;
measurement cap 1,800 s.

**Frozen decision rule (`physical.py score`).** **VOID** on an incomplete grid, a failed or
timed-out child, any output differing from libbzip2 (hash, length or timed fold), any pool
fallback, a child reporting the wrong worker count or policy, unreadable package temperature, or
a candidate's median package temperature more than 5 C from its control's. Otherwise, for each
worker count separately, writer-affine against LIFO at the same count:

- wall: the paired geometric-mean ratio `A/L` and its 95% t-interval: **AFFINITY-FASTER** if the
  interval lies wholly below 1, **AFFINITY-SLOWER** if wholly above, else **WALL-UNRESOLVED**;
- DRAM: the paired difference of idle-corrected memory-controller bytes `A − L` and its 95%
  t-interval: **LESS-TRAFFIC** if wholly below 0, **MORE-TRAFFIC** if wholly above, else
  **TRAFFIC-UNRESOLVED** (**TRAFFIC-UNMEASURED** without valid readings, counters enabled under
  99.5% of the interval included).

A count where the median other-writer share of reused buffers under affinity is not at least 30
percentage points below LIFO's is marked **INERT** (the mechanism did not engage on this machine);
its classes are reported but say nothing about affinity. Explanation only, never the verdict:
effective clock, CPU seconds, peak RSS and fresh picks per arm. No comparison with other runs.

**Disposition.** Any LESS-TRAFFIC or AFFINITY-FASTER cell opens an idea for the pool's production
route; neither at both counts closes the lever with a scoped dead-ends row.

## Running it on the i9

Workstation: `just submit bench-pooled-buffer-affinity` at the ready pin. Local smoke:
`python3 research/pooled-division/buffer-affinity/physical.py run DIR --smoke`. Tests:
`python3 -m pytest research/pooled-division/buffer-affinity/test_physical.py`.

## Result (i9, 8 December 2026, 04:01Z)

Bundle `pooled-buffer-affinity/run-20261208T040133Z.tar.gz` on the evidence branch (sha256
a7ccb013…bec69ea, evidence commit 2b19a283; receipts
`receipts/bench-pooled-buffer-affinity/20261208T040128Z-762d4c51bd48/`). The pin is 762d4c51, the
#2802 merge; checks were green at c0f847fc, whose tree differs only in a frontier card. The frozen
scorer, re-run from the bundle, reproduces the outcome (`findings.tsv`):
**VALID: AFFINITY-SLOWER, MORE-TRAFFIC at both worker counts.** Neither count is INERT.

| Workers | Other-writer reuse, LIFO → affinity | Wall, affinity / LIFO | DRAM per decode, LIFO → affinity |
| --- | --- | --- | --- |
| 8 | 73.0% → 15.0% | 1.0159 [1.0133, 1.0185] (166.65 → 169.03 ms) | 1.878 → 2.499 GB, +0.607 [+0.518, +0.696] |
| 9 | 77.1% → 11.8% | 1.0309 [1.0225, 1.0394] (153.83 → 157.79 ms) | 2.485 → 3.202 GB, +0.734 [+0.644, +0.825] |

On the i9 the mechanism engages fully: writer affinity cuts foreign-writer reuse by 58 and 65
points. It then costs about 0.6–0.7 GB more DRAM traffic per decode and 1.6–3.1% wall. Fresh
picks, clock (4.91 GHz) and peak RSS are unchanged between paired arms; package temperature 33 C
throughout.

Explanation only, not tested here: the shared LIFO hands a worker the buffer the consumer released
most recently, whose lines the consumer has just read and which are likely still in the shared L3.
Writer affinity reaches past it to the newest buffer this worker wrote, which is usually older, so
its lines have more often been evicted and the new block's stores miss to DRAM. On this machine,
recency of the buffer matters more than which core last wrote it. The lever is closed: no
production follow-up. A pool that wants fewer bytes should keep LIFO recency.
