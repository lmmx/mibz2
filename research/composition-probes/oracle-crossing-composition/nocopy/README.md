# What did the unread scratch copy cost the composition arm?

Part of investigation `decoder-composition--oracle-crossing-composition` (lease
`hold/decoder-composition--oracle-crossing-composition`). Registered 7 December 2026, **before any
timing**. Diagnostic oracle screen: it changes no production path, adoption or release gate.

## Question

The composition run (`../README.md`, bundle
`oracle-crossing-composition/run-20261207T000427Z.tar.gz` on the evidence branch) found ideal
MTF/RLE2 alone (`SCM`) at 88.89 ms and the same with supplied codes and order (`SCMa`) at
113.14 ms, slower by a paired ratio of 1.213 [1.132, 1.300]. A review in the journal
(`docs/journal/2026-12-05-algebra-of-computational-structures/recovering-open-returns-from-incoming-words.md`,
checked against `src/open.rs` and `src/open/lanes/crossing.rs` at `dddc5807`) found that `SCMa`
still pays the construction oracle's 425,081,296 B edge scratch copy per decode although its
supplied-code walk receives an empty scratch slice and its bounded fallback reads the immutable
recorded edges. The copy was kept in every arm by design, so the arms would differ only in the
information supplied; for this arm it is work nobody reads.

Two comparisons, paired in every round:

| arm | ideal parts | walk | edge scratch copy |
|---|---|---|---|
| `SCM` | S, C, M | shipped | yes (**control**) |
| `SCMa` | S, C, M | codes and order supplied | yes (the composition arm, replicated) |
| `SCMa0` | S, C, M | codes and order supplied | **skipped**; allocation, growth and zero-fill unchanged |

1. **`SCMa0` against `SCMa`** prices the unread copy: wall, and memory-controller bytes per decode.
2. **`SCMa0` against `SCM`** asks whether codes and order help once that copy is gone, and whether
   the pair crosses 83.88 ms.

## Prior attempts

- The 2x2 and the composition run (this investigation and `research/oracle-crossing-2x2/` on its
  branch): the harness, oracles and child invariants, reused unchanged.
- The zero-copy floor (`docs/journal/2026-11-24-algorithm-level/ideal-parts/results/floor/`): an
  earlier case where oracle copying, not the decoder, explained a rise in wall (112 to 142 ms from
  8 to 10 workers), and the source of the memory-controller method used here.

## Implementation

- `src/ideal/crossing.rs`: `set_skip_unread_copy`, a research-only switch (feature
  `ideal-crossing`). `src/open.rs`: in the crossing replay, the scratch buffer is still grown and
  zero-filled exactly as before, and the copy runs unless the walk does not chase forward links
  and the switch is on; the replay counter then records 0 copied bytes. Arms that chase links
  always copy. No default or other feature build changes.
- `src/main.rs`: the composition child with the arm table replaced by these three arms; `SCMa0`
  sets the switch before the timed decode. Every other line is unchanged.
- `physical.py`: the composition scorer adapted. Memory-controller bytes come from
  `perf stat -a -e uncore_imc/data_reads/,uncore_imc/data_writes/`, enabled only around the
  timed decode through the child's existing control FIFOs, with an idle reading of 0.25 s before
  each child; a row's decode bytes are its reads plus writes less the idle rate times its wall.
  System-wide counting needs `perf` and `kernel.perf_event_paranoid` of 0 or less (the floor run
  had both); the preflight records which.
- Not measured: per-worker finish times (deferred so the run is not delayed; wall and bytes answer
  the first question).

VM smoke at the registering head (2 vCPU, smoke corpus, Rust 1.97 offline, no `perf`, so bytes
unmeasured; not evidence of time): three rounds, every arm libbzip2-identical, both supplied arms
supplying every four-lane block, `SCMa0` copying 0 B and `SCM` and `SCMa` the same 893,224 B, no
fallback. The root crate's library tests could not be built offline in the VM; CI runs them.

## Frozen contract

As the composition run's: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked
--release`, fat LTO, one codegen unit, clean checkout at the ready pin; Wikidata x4 (838,800,784 B
out) checked against an independent libbzip2 decode; each child one fresh process,
`BzReader::parallel(data, 10)` unpinned (8 lazy workers), record pass, timed decode into a sink,
hashed check pass. 12 complete paired rounds, arm order from `random.Random(20261208 + round)`,
no settle, per-child timeout 180 s, package temperature before each child. One attempt, no
rerun, extension or selective rejection; measurement cap 1,800 s; whole recipe at most 45 minutes
(about 4 minutes of measurement expected).

## Frozen decision rule (`physical.py score`)

**VOID** if any row is missing, duplicated or failed; any output differs from libbzip2; the
decoder plan differs between children; a supplied walk lacks supplied information, a replay falls
back, or construction is not ideal; `SCMa0` copies any scratch bytes, or `SCM` and `SCMa` do not
copy one identical positive count; any arm's median package temperature differs from `SCM`'s by
more than 5 °C, or (outside smoke) a temperature is unreadable.

Memory-controller bytes are **unmeasured** (not void) if the preflight fails or any row lacks a
reading or shows an event enabled for less than 99.5% of its window; the wall comparisons then
stand alone and the class names say so.

Copy price, from the paired 95% interval of `SCMa0/SCMa` wall and the paired 95% t-interval of
the `SCMa0 - SCMa` byte differences:
- **COPY-WALL-AND-BYTES**: wall interval wholly below 1 and byte interval wholly below 0;
- **COPY-WALL-ONLY**: wall below, bytes not resolved;
- **COPY-BYTES-ONLY**: bytes below, wall not (no constructor budget follows);
- **COPY-NEITHER**: close this copy-only explanation.

Codes once the copy is gone, from the paired interval of `SCMa0/SCM` wall: **CODES-HELP** if wholly
below 1, **CODES-HURT** if wholly above 1, otherwise **CODES-UNRESOLVED**; the `SCMa0 - SCM` byte
difference is reported beside it. `SCMa0` **crosses** if its median is at most 83.88 ms, at least 8
of 12 rounds are at most 83.88 ms, and its paired interval against `SCM` lies below 1. `SCMa/SCM`
is reported as a replication of the composition result.

## What follows

- COPY-WALL-AND-BYTES with CODES-HELP: the harness hid the composition; the delivery question
  (decoder-composition lead 7, the incoming-word theorem in the journal) reopens with this arm as
  its control.
- COPY-NEITHER or CODES-HURT: the reversal is not the copy; per-worker finish times and the
  timing of memory traffic are the next measurements.
- Results return here (`findings.tsv`, a delta) under `Claim: decoder-composition--oracle-crossing-composition`.

## Running it

Workstation: `just submit bench-oracle-crossing-nocopy` at the ready pin. Local smoke (any host,
smoke corpus, not evidence):
`python3 research/composition-probes/oracle-crossing-composition/nocopy/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/oracle-crossing-composition/nocopy/test_physical.py`.
