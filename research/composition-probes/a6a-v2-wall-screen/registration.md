# A6a V2: prospective physical elapsed-wall screen

This C1a diagnostic asks whether preserved guarded A6a V2 has useful physical
wall-time transfer without credible primary harm. It is not production admission,
release qualification, a reinterpretation of the frozen VM STOP, or permission to
merge decoder code. The pending #2405 admission retains its separate ownership and
lineage obstruction. This investigation owns only its research directory; root
recipe integration and queue publication need their ordinary independent acquisition.

## Exact inputs and safety

- Baseline: `59065a5b73c5406e8c035a0e6b5136df929b39c8`.
- Candidate: `6908d990ae94ec0648a7902d3aacd31633771e2e`.
- Exactly three decoder files differ: `src/open.rs`, `src/open/checks.rs`,
  `src/open/outq.rs`. V2 leaves `src/runs.rs` and its unsafe front implementation
  unchanged. No new unsafe code is introduced. Existing V2 byte/parity, Miri and
  disassembly evidence remains in the original VM-gate archive.
- The complete `src/`, `Cargo.*`, and `examples/ab.rs` baseline inputs match master
  `e3e80e46325f05fa8dde51500664c81578632fe9`; checked with an empty Git diff.
  Both revisions are exported verbatim and compiled separately. No patch is
  applied to production or silently rebased at execution.
- #2404 repairs research fused-MTF column allocations. Neither frozen arm depends
  on that research crate; both build the root production decoder. Do not claim
  this excludes unrelated unsafe obligations or clears #2398's hold.
- The executable and reused `bench/forward_adopt.py`, `bench/mtf_fold.py`,
  `bench/wikidata.py` and root benchmark are frozen by the recipe ready commit.
  Record recipe SHA, arm source SHA, binary SHA-256, toolchain, host, input and
  independent output hashes in the bundle. Final integration must ensure these
  helpers have not changed since their tests/review.

## Machine, workloads and paid outcome

Physical Intel i9-10900K, unrestricted 10 cores / 20 logical CPUs, no cgroup CPU
quota, Rust 1.99.1, default baseline x86-64 code generation, no ambient Rust flags.
No `target-cpu=native`, JCC alignment variant, CPU-time adoption proxy or new
worker-plan tuning. The existing benchmark pins the 1-worker OpenCells route to
one allowed CPU; parallel public-API runs are unpinned, recording actual dispatch.
Requested threads are a resource request, not a claim of equal worker counts.

Primary: existing SHA-pinned Wikidata ×4 (839 MB decoded) and `ab gen` text, each
at 1/4/8/12 requested threads. At 1 use `mibz2-workers-lazy` to exercise OpenCells;
at 4/8/12 use shipped `mibz2`. This includes the physical scaling knee and the
high-count cache regime. Guards: records, random, runs, pattern and onebyte at
1/8, retaining their established generator and scale 4. No corpus reweighting.

Run the existing libbzip2 size/SHA-256 oracle against both arms for every cell
before measurement. Timed decodes must retain the oracle-established output
length and hash. Scanner, construction, walk, RLE, CRC, delivery/hash and all
allocation within the existing decode call remain paid. The decisive observation
is `ab` elapsed wall seconds, with decoded throughput derivable from output size.
Process CPU and peak RSS are reported diagnostics, never substitutes for wall.

## Frozen protocol, validity and decision

One run, 18 cells × 10 paired rounds × 2 arms = 360 decodes. Balanced AB/BA order follows
the existing driver: AB, BA, BA, AB, repeated; the ten rounds give five of each. One second quiet settling and 100 ms prespin
precede each measured run. No fitted stopping or data-dependent repeat. Reuse the
paired log-ratio Student-t 95% interval from `mtf_fold.paired_ratio_ci`; no new
statistical method. Retain raw individual rows and per-cell medians.

VOID for host, quota, compiler, flags, input or parity failure; duplicate,
unexpected or missing rows; nonpositive/nonfinite measurements; wrong pair order;
missing machine facts; positive steal or throttling; or other-process occupancy
above 1.5 cores during a decode. Do not discard contaminated pairs and continue
with a favorable subset. Any missing primary cell leaves evidence unknown.

For each valid cell, HARM means paired wall CI lower bound > 1, WIN means upper
bound < 1, otherwise UNCERTAIN. A supported primary harm of any magnitude gives
REGRESSES and blocks a production port pending a distinct repair or defer. With
complete valid coverage and no primary HARM, at least one primary WIN gives
PROMISING; otherwise INCONCLUSIVE. PROMISING is a transfer signal, not proof of
no harm/equivalence and not adoption. Inconclusive or invalid evidence is no pass:
inspect the failure mechanism and choose only a separately justified smallest
follow-up; never repeat unchanged to chase a pass.

Every guard result and positive guard cost is retained. Ordinary §2 limits,
random's specific exception, trade-off attribution and RSS limits still govern
production admission; this architecture screen waives none. Peak RSS ratio >1.10
is explicitly flagged and precludes treating PROMISING as production readiness.
The frozen 4% VM target is not reintroduced as a new physical threshold.

## Duration, execution and continuation

Expected workstation duration 10–15 minutes including two release builds, inputs,
parity and 360 decodes. Settling alone costs six minutes; there is one screen and
no automatic rerun. Unexpected quiet-wait/build delay must be reported rather than
misrepresented as scientific failure. Existing workstation locking, once-per-pin
submission and incident machinery apply, with `expect=15m` when supported.

Executable now: `bash research/composition-probes/a6a-v2-wall-screen/run.sh`.
`--smoke` is non-evidentiary: one round, compact stand-in inputs, current local
compiler, no settling or prespin, unrestricted local host; it always reports
SMOKE and cannot qualify target transfer. It still builds both exact revisions
and checks all 36 arm/cell outputs against libbzip2.

After independent method/code scrutiny and green exact-head checks, acquire root
recipe integration and queue publication legally, add a thin just wrapper, signal
`ready/bench-a6a-v2-wall-screen` through run-signal.yml at that reviewed commit and
verify the exact remote tag plus queue row. Do not touch another holder's queue or
Justfile. Before signalling, check evidence and queue history for this exact pair.

On return: verify archive SHA-256 and recipe/source pins; read summary and every
primary, guard, memory and validity result; record machine/corpus/count/base,
paired wall intervals and REGRESSES/PROMISING/INCONCLUSIVE/VOID disposition. Only
then pursue the existing A6a ordinary production admission or a justified repair,
and retire the exact queue row/tag through the existing route. A pending run is
an evidence-readback continuation, not completed validation.
