# A parallel scanner comparison must preserve overlap and its consumer

This synthesis reads the scanner/composition contributions merged after the
segmented-scratch synthesis: `c61f3b63` (whole-block pool), `bf5a9482` (safe finder
and windowed scan), `91891cb2` (compact Huffman LUTs), and `68a77665` (chunk MTF
fusion). Source snapshot: `43340e7d`. This is a bounded cold audit, not a new
timing run, production acceptance or an amendment of a historical verdict.
The current ideal-parts matrix remains stale; its renewal is separate.

## The reusable relation

The investigations expose three independent choices: **where blocks execute**,
**whether symbols are materialised**, and **how decoded output is consumed**.
An unfused whole-block worker already keeps `Vec<u16>` private to its core.
Removing cross-core symbol handover therefore does not require eliminating the
symbol vector. Chunk fusion can then remove local widening/materialisation, but
its benefit must be measured against that local unfused worker, not credited
again for eliminating the old scanner-to-worker handover.

This separates the new safe finder/windowed implementation from the fused MTF
implementation into usable components. It also explains why the existing
composition investigation's unfused pool is an essential control. The compact
LUT investigation's scoped two-lane failure makes independent single-lane
workers a credible route; it does not prove that every possible intra-thread
algorithm is impossible or require a separate scanner-only thread pool.

## What the actual comparisons contain

| Comparison | Source-observed contract | What remains confounded |
|---|---|---|
| fused-scan-mtf V3 vs `ctrl_seg` | Both use Segmented; control scans **all** blocks into `Vec<Symbols>` before spawning decode workers (`parallel_pool.rs:627`), whereas V3 workers scan and decode whole blocks | The control has a phase barrier, no scanner/worker overlap, and retains whole-file symbols. Its speed ratio does not isolate fusion or improvement over the shipped pipeline. |
| fused-scan-mtf V3 vs `ship_t2` | Both return `Vec<u8>`, but V3 uses Segmented and the shipped control selects its own backend/worker plan | Backend, allocation, actual active cores and fusion all change. Open-regime loss cannot be attributed **solely** to OpenCells absence from this comparison. |
| parallel-bitstream D3 sink vs D0 | D3 calls a byte-count/pointer sink; D0 allocates and returns the full `Vec<u8>` (`main.rs:378–425`) | Delivery/materialisation and backend/worker plan change alongside scheduling. A sink win is useful but is not a matched decoder-architecture win. |
| decoder-composition V5 | `prod_open_w{w}` vs unfused/fused pool at `w+1`, with a matched OpenCells backend and returned output; process CPU is recorded separately | This is the closest existing scheduling control. It is an unpinned VM comparison with summaries rather than archived per-round samples; it does not prove a physical-core cap or an i9 gain. |

The D3 bounded window is a **compressed candidate-position window**, not an
output-byte budget or streaming-input implementation. Its API accepts the whole
compressed slice; `run_fused_stripe` may scan beyond the window and accumulated
decoded candidates are reconciled after workers join. A 2 MiB position window
does not alone bound expansion, false-candidate work, ready bytes, or the number
of active Segmented walks. These are existing composition obligations, not a
new objection to exact output in the tested fixtures.

## Cold numeric readback

`verify.py` reads immutable Git blobs, records SHA-256 for 13 evidence/source
files, and independently recomputes Attempt 5's log-paired geometric means and
t intervals from **352 S+M samples / 128 ratio triples**. All 48 primary triples
agree within 0.0002 absolute after archived timer rounding. The maximum over all
128 is 0.000792, from tiny timers rounded to 0.0001 ms. This supports the
single-core default obstruction; no Rust benchmark or exactness suite was rerun.

The 16 V3 parallel rows contain summaries only: their intervals cannot be
independently reconstructed from this archive. Nevertheless their reported
values do not satisfy the written V3 requirement to beat shipped decoding on
**random, records and text**:

| Build | Text / shipped | Records / shipped | Random / shipped |
|---|---:|---:|---:|
| default | 1.0094 [0.9343, 1.0905] | 0.9716 [0.9358, 1.0087] | 0.9551 [0.9119, 1.0003] |
| JCC-32B | 1.0537 [0.8608, 1.2898] | 1.0109 [0.8780, 1.1640] | 1.0830 [0.9747, 1.2035] |

Text does not win even by point estimate in either build, and none of these six
reported intervals excludes 1. Against the phase-barrier `ctrl_seg`, default
text is slower, 1.0469 [1.0270, 1.0672]. Preserve the author's historical V3
PASS label as written, but its conjunction is **not established by the archived
rows**. Finder feasibility, exactness fixtures, and records/random gains over
the barrier control remain separately useful findings. This is not a STOP for
the entire architecture or a reason to repeat the same arms until they pass.

The safe parallel-bitstream registration names a **total CPU** overhead gate,
but `main.rs` times its scan arms with `Instant::now()` / elapsed wall time.
The reported 1T +1–5% wall taxes therefore do not establish that registered CPU
gate, particularly under its documented host contention. Its per-phase values
are the last round's `Instant` durations, not CPU totals or median phase sums.
The 20 round-2 scan cells have summary-only archives; no CPU conclusion is
manufactured from them. Likewise, median milliseconds and paired ratios need
not divide to the same number: those are distinct estimators, not an arithmetic
error in the D3 tables.

## Smallest discriminating composition

The existing `decoder-composition-capability` can reuse the safe finder and
window reconciliation, then compare (A) the shipped overlapped pipeline,
(B) a whole-block **unfused** pool, and (C) the same pool with chunk fusion.
Keep input, OpenCells/Segmented policy, output consumer, actual core budget,
allocation/recycling, ordering and malformed-input contract identical. Charge
finder, reconciliation and false candidates in every applicable arm. Record
wall, whole-process CPU, output/ready bytes and peak RSS; save per-round rows.
A sink consumer needs a sink control, and a returned vector needs a vector
control. The existing `pooled-division-equal-cores-i9` idea already owns the
hardware question; no additional claim, hardware run or root-code edit follows.

Reproduce with `python3 docs/notebook/2026-12-02-scanner-composition-controls/verify.py --check`.
`summary.json` contains the audit and immutable source digests. Historical
registrations, results, claims and surface entries are unchanged.
