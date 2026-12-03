# Guarded A6a V2: early physical elapsed-wall screen

Registered before physical data, 3 December 2026. Claim `a6a-v2-i9-screen`.
This is a C1a diagnostic under PERFORMANCE-POLICY sections 2b–2c, using the
existing C5 workstation submission path. It neither adopts a production default
nor supplies a final release gate. The original VM clause-3 CPU-target STOP is
unchanged. Physical elapsed benefit is unknown until this experiment returns.

## Frozen comparison and safety

- Candidate: guarded V2 `6908d990ae94ec0648a7902d3aacd31633771e2e`, preserved on
  `build/default-a5a6a-fast-v2`.
- Base: `59065a5b73c5406e8c035a0e6b5136df929b39c8`.
- Only `src/open.rs`, `src/open/outq.rs`, and `src/open/checks.rs` differ in the
  compiled source. The first two forbid unsafe code; V2 keeps `src/runs.rs`
  byte-identical to the base. No production source is changed by this screen.
- At recipe preparation on master `c3e4b65ed1cccba3ecba34ef5eb9b8479f2582fd`,
  `git diff 59065a5b origin/master -- src Cargo.toml Cargo.lock build.rs
  rust-toolchain.toml` was empty. Thus the matched base retains current shipped
  performance inputs, including the reversal of the failed v0.5.24 candidate.
- Shared-dependency check following #2404: neither frozen root Cargo build
  depends on `research/fused-scan-mtf` or either direct-MTF research crate. No
  unchecked MTF column path from those crates is linked. The rolling-slab #2398
  safety obstruction remains outside this experiment.
- Existing V2 evidence: 52 Open tests and 42/42 SHA-256 oracle checks across seven
  corpora and lazy/shipped paths, recorded in
  `docs/notebook/2026-12-02-default-a5a6a-vm-gate/`. This screen additionally checks
  every registered arm/corpus/thread cell on the target before any timing.

## Executable protocol

`just bench-a6a-v2-screen` runs `bench/a6a_v2_screen.py` and archives a bundle
through the existing `bench/bundle.sh` and `just submit` machinery. It records
both code pins and the exact recipe checkout pin in `commits.txt` plus
`commit.txt`, so the exact-pin queue ledger can identify its result.

Build both exact commits separately with locked dependencies, Rust 1.99.1,
default features and baseline x86-64 code generation. No native/JCC flags or
ambient Cargo/Rust build overrides; binary SHA-256 and observed toolchain are
recorded. Reject a non-i9-10900K host, a restricted affinity mask, a topology
other than 10 cores / 20 logical CPUs, or a CPU quota. The recipe does not
change governor, affinity policy, services or any other job.

| Corpus | Requested threads | Pairs |
|---|---|---|
| Wikidata ×4 | 1, 4, 8, 10, 12 | 8 |
| pinned text, generated at scale 4 | 1, 4, 8, 10, 12 | 8 |
| records, random, runs, pattern, onebyte, scale 4 | 1, 8 | 8 |

The Wikidata ×4 compressed SHA-256 is the existing `forward_adopt.X4_SHA256`
(`0b820d14…`); its entire decompressed output is paid. Text must come from the
existing generator's `BENCH_TEXT_COMMIT`; a working-tree fallback is invalid.
Each input's compressed SHA-256, decoded length and independent C libbzip2
SHA-256 are archived. For both builds at every cell, an untimed `ab child mibz2`
with `AB_SHA256=1` must match that oracle. Timed outputs must match the verified
length/hash. No hash work is added to the timed path beyond existing `ab`.

The entry point is shipped `mibz2` / BzReader at every count. One thread and the
small eager-path counts are negative controls; 8/10/12 exercise the affected
many-worker Open path. Use `ab run --spread`, the first available physical CPU
for 1T, 0.5 seconds of settle before each child, default 1.5-core ambient-busy
limit, and the existing order-balanced AB, BA, BA, AB rotation. Every decode is a fresh child.
Elapsed decode wall time includes construction, output consumption and cleanup;
CPU and peak RSS are diagnostic/resource outcomes. No fixed-worker substitution,
precomputed constructor, warmed cross-decode output or timing subtraction.

There are 20 cells and 320 timed child decodes. Expected duration is **10–15
minutes including fresh builds, corpus materialisation and untimed parity**;
160 seconds is the minimum settle cost. A **20-minute whole-recipe timeout**
bounds this attempt. Busy-machine delays or a slow build can exhaust it: archive
INCOMPLETE/VOID, do not rerun automatically or loosen the rule. No further local
performance investigation is part of this contribution.

`--smoke` is an orchestration check only: synthetic compact corpora, 1/2 threads,
two pairs, and machine/toolchain exclusions relaxed. Every smoke result is
labelled `SMOKE-ONLY`, never physical or performance evidence.

## Frozen validity and decision

Reuse `release_preflight.judge_runs` and its paired log-ratio Student-t 95%
intervals, primary no-loss rule, secondary trade-off rules (including the
existing random exception) and memory rule. This is an already-reviewed test;
no new test or weighting is introduced. Require exactly eight pairs and the
complete registered cell set. A missing guard, duplicate/extra timed record,
parity failure, decoder error, wrong host/build/input, incomplete attempt or
invalid source record is **VOID**. During each timed decode, require finite
nonnegative `others_busy <= 1.5`, `steal_pct <= 1.0`, and `throttled_ms == 0`;
missing, nonfinite or exceeded fields make the whole screen VOID. These existing
`ab` measurements reject interference arising after the pre-run settle gate.
This prospective validity correction follows independent counterexample review
before any physical data; it is not a performance threshold adjustment. Check the bundle's digest and all pins before
reading any ratios.

Apply these rules in order:

1. **VOID:** any validity failure. No transfer conclusion.
2. **REGRESSES:** any Wikidata or text cell has wall CI lower bound above 1.00.
   This credible primary wall harm blocks production adoption pending repair or
   defer, regardless of CPU, memory, other gains or count of passing cells.
3. **GUARD-HOLD:** valid with no primary harm, but a secondary or RSS trade fails
   the existing policy. Report the exact costs; do not infer adoption authority.
4. **TRANSFERS:** valid, no primary harm, guards/resources within policy, and at
   least one primary cell at 8, 10 or 12 threads has wall CI upper bound below
   1.00. This earns ordinary production validation, not immediate merge.
5. **INCONCLUSIVE:** every other valid outcome. Absence of a significant loss is
   not proof of equivalence; do not repeat the unchanged run to chase a pass.

Report candidate/base elapsed ratios and intervals for all cells, machine,
corpus and concurrency first, then CPU/RSS. Any subsequent experiment needs a
specific unresolved question and a distinct justified registration.

## Publication and readback

Recipe name: `bench-a6a-v2-screen`; branch: `bench/a6a-v2-screen`. Freeze its exact
green reviewed head with `run-signal.yml signal=ready`, verify the remote tag,
and publish one queue row only after ordinary queue ownership is available.
The queue is currently held by `retire-coordinator-channel`; do not edit it
under this claim's documentation/benchmark reservation. The separate admission
PR #2405 still needs its producer-base lineage reconciled; this diagnostic does
not bypass that admission or hold a production path.

On `origin/evidence`, locate the `a6a-v2-screen/run-*` bundle whose recipe pin
matches the ready tag. Verify the published SHA-256, `commit.txt`, both source
pins, `registration.json`, `builds.json`, `host.json`, input hashes, all parity
records and absence of smoke mode. Extract into a fresh directory and run:

```sh
python3 bench/a6a_v2_screen.py judge EXTRACTED_RUN_DIRECTORY
```

Compare the recomputed verdict with `verdict.json`, record it with the immutable
bundle/digest in this journal and a frontier delta, and disposition the
production-admission or repair action. Retire the queue row and exact ready
signal only after that readback. A pending run is a continuation, not a result.
