# x4-dig / limits — results

Lens 8 of 8 (limits). Run 20261217T204856Z-ac351a. Research only: no src/ edits on master,
no i9 or queue spend. Branch `research/x4-dig-limits`.

## Pins and method

- Baseline: `git archive v0.5.33` (3271d52f66). `stage.py` copies it, adds the
  x4-core-ms-ledger thread-CPU timers (adapted to v0.5.33's `plan`/`try_program`/`finish`),
  and adds run-time arm switches (`mibz2::limits`, env `LIMITS_MODE`; `LEDGER_THP`).
  Every arm is the same binary per build; only the environment differs.
- Driver: `driver.rs` (`examples/ledger.rs` in the stage) calls the direct whole-output route
  (`placed::contiguous::budget::attempt_budget`, which `decode_parallel` takes on the i9; its
  i9-only admission declines on this VM). It checks one attempt against
  `mibz2::decode_parallel` before timing, and **every timed call's output against it byte
  for byte** (outside the timing). In-API core-ms = getrusage user+sys around the call.
- Corpus: 4 × `corpora/wikidata.bz2` (x1 SHA-256 82f65ace…29915), 838,800,784 B decoded.
- Host: 4 vCPU Intel Xeon @ 2.10 GHz (2 MiB L2/core, 260 MiB L3; VPCLMULQDQ present),
  rustc 1.99.1, Linux 6.18. THP `madvise` mode.
- Builds: default `cargo build --release`, and JCC-32B
  (`-Cllvm-args=-x86-align-branch-boundary=32 -Cllvm-args=-x86-align-branch=fused+jcc+jmp`).
- `run.py`: 7 outer rounds, arm order rotated per round, one process per arm per round,
  3 calls per process, call 0 discarded, process median of calls 1–2; ratios are
  geometric means of per-round paired ratios against arm L, with [min, max].
- W = 4 workers.

## Round 1 — ceilings for the writing side (provisioning, spelling, CRC)

Floors (microbench `mb/prov.c`, 4 threads, 838,800,784 B fresh anonymous memory): 4 KiB
first touch 407–460 core-ms; MADV_POPULATE_WRITE 257–383; THP + memset 182–292; a second
memset over already-provisioned pages ~95–130 (pure store floor ≈ 0.12–0.15 ns/B).

Arms (one binary, run-time switch):
- **P\*** oracle: the destination is allocated and every page written before the call
  (outside the timing); the call takes it instead of `alloc_zeroed`.
- **S\*** oracle: each program block's finish becomes a `memcpy` of the reference bytes
  into its interval (from DRAM: the reference is 838 MB) with the same 32 KiB tile CRC.
- **C\*** oracle: program finish skips the CRC (and the check).
- **POP** mechanism: `MADV_POPULATE_WRITE` over each block's interval just before finish.
- **THP** mechanism: `MADV_HUGEPAGE` on the destination interior (ledger arm H).

Raw: `results/r1-ceilings-w4.jsonl`, score: `results/r1-ceilings-w4.score.txt`.

| arm | default core-ms (median) | default core ratio gm [min,max] | JCC-32B core-ms | JCC-32B core ratio gm [min,max] | wins (def/JCC) |
|---|---:|---|---:|---|---|
| L | 1904.7 (user 1550, sys 395) | — | 1947.0 (user 1540, sys 391) | — | — |
| P\* | 1529.8 (sys 19) | **0.788** [0.700, 0.885] | 1531.7 | **0.804** [0.760, 0.878] | 7/7, 7/7 |
| S\* | 1877.3 (user 1342, sys 518) | 0.941 [0.817, 1.026] | 1862.8 | 0.968 [0.846, 1.117] | 4/7, 4/7 |
| C\* | 1843.3 | 0.944 [0.830, 1.035] | 1847.1 | 0.984 [0.837, 1.155] | 4/7, 4/7 |
| POP | 1844.8 (sys 333) | 0.945 [0.823, 1.153] | 1923.8 | 1.014 [0.910, 1.172] | 5/7, 4/7 |
| THP | 1869.9 (sys 314) | 0.968 [0.887, 1.028] | 1817.4 | 0.966 [0.869, 1.067] | 5/7, 4/7 |

API wall ratios track core ratios (P\* 0.796 / 0.812).

Reading:
- **Provisioning is the largest single gap on this VM: ~20% of in-API core-ms (both
  builds, 7/7).** P\* removes ~375–415 core-ms, almost all of it sys (395 → 19).
- The legal provisioning mechanisms recover little of it: THP removes ~99% of faults yet only
  ~80 ms of sys (395 → 314); batched POPULATE ~60 ms of sys, and neither holds as a gain under
  JCC-32B beyond noise. So on this guest the cost is the kernel's zero-fill rate (~2.7 GB/s
  per core, vs ~8 GB/s for a user memset over provisioned pages), not trap count. A fresh
  `Vec` must be zero-filled; that zero-fill is the floor the contract imposes. Only recycled
  memory (caller-owned destination, #3634) avoids it.
- **Spelling and CRC are near enough to their floors to fail the 10% bar**: S\* replaces
  spelling by the ideal copy and gains ≤6% (default) / ≤3% (JCC-32B), with sys rising
  (+120 ms: the DRAM-sourced copy competes with the fault path). C\* removes the whole CRC
  and gains ≤6% / ≤2%. Ideas 4, 5, 6, 7 (spelling/CRC family) are killed by ceiling.
- The writing side outside provisioning therefore holds less than ~10%; the 10% must come
  from construction (construct+capture ~40% of worker CPU) or the reading front (~20%).
