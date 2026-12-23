# V6 in context

Claim `v6-in-context` (owner direction, 19 December 2026). V6 is #3724's production port of the
elimination-chain register-chain kernel (`docs/journal/2026-12-19-elimination-chain.md`). It cut
the Narrow elimination loop 27-29% on the i9 kernel bench (#3733) but moved 1T Wikidata decode
only 0.4-0.7% in `bench-elimination-chain-i9` (run-20261219T144021Z). Its frozen verdict there
(STOP against a 2% bar) stands. Its disposition is **parked: composable candidate**. It is not a
dead end. (#3724 added a `frontier/dead-ends.tsv` row anyway, and Louis decides whether it stays.) This directory asks whether the gain is
real, why it shrank from loop to decode, and what sets the pace instead.

## 1. Interval readback of run-20261219T144021Z

The bundle is on `origin/evidence` at `elimination-chain-i9/run-20261219T144021Z.tar.gz`, SHA-256
`4ea3dc59…0f3d`, receipt `bench-elimination-chain-i9/20261219T144016Z-8f9c9d8f121e`. Run
`python3 -I readback/intervals.py RUN_DIR` to reproduce `readback/run-20261219T144021Z.txt`. Each
interval is the geometric mean of the rounds' paired cand/base wall ratios, with its 95%
t-interval (bench/report.py's convention).

| cell | n | geo mean [95%] | median | sd of log ratio | 80%-power MDE |
|---|--:|--:|--:|--:|--:|
| default wikidata 1T | 16 | 0.9939 [0.9842, 1.0036] | 0.9928 | 1.82% | 1.28% |
| jcc32 wikidata 1T | 16 | 0.9981 [0.9927, 1.0035] | 0.9960 | 1.01% | 0.71% |
| default wikidata 10T | 16 | 0.9958 [0.9577, 1.0353] | 0.9977 | 7.31% | 5.12% |
| jcc32 wikidata 10T | 16 | 0.9750 [0.9397, 1.0115] | 0.9907 | 6.91% | 4.84% |

**Neither 1T interval excludes zero.** The run could resolve only about 1.3% (default) and 0.7%
(jcc32) at 80% power. The same bundle's whole-process `perf stat` at 1T (5 repetitions per arm,
pinned) is much tighter, and it does exclude zero:

| build | cycles cand/base [95% Welch] | instructions | `ld_blocks.store_forward` |
|---|--:|--:|--:|
| default | 0.9974 [0.9955, 0.9994] (−3.3 M of 1,296 M) | 0.9870 (−37.3 M) | 0.390 |
| jcc32 | 0.9948 [0.9924, 0.9972] (−6.8 M of 1,300 M) | 0.9839 (−47.0 M) | 0.397 |

So V6 saves cycles in the whole decoder, but only 0.3-0.5% of them. The kernel bench predicts
about 38 M cycles a decode: `A` 145.7 M, V6 107.8 M over the same 2,668,970 steps.

## 2. In-context attribution on the VM (indicative only; no timing evidence)

These are VM measurements: 4 vCPU Xeon @ 2.30 GHz, rustc 1.99.1, the release profile
(fat LTO), `corpora/wikidata.bz2` at 1T. Raw data and scripts are in `vm/`.

**Instructions (Cachegrind and Callgrind, whole decode).** The total falls 36.9 M Ir, which matches
the i9's −37.3 M. The elimination inlined in master's
`induced_out_scratch_flat_with::<Narrow>` takes about 295.7 M Ir, or **110.8 Ir/step**, against
the verbatim kernel copy's 136. V6's out-of-line `eliminate_narrow` plus `put_cold` take 235.4 M
(88.2 Ir/step). The other change is a **libc `memset` call per arena node**: 1,803,440 calls
against 466, and +23.4 M Ir inside `memset`. V6's `node()` zeroes its link words with
`self.a[at..at + L::STRIDE - 2].fill(0)` (invariant I of its B5 argument). LLVM did not fold
that slice's length, so each of `node()`'s five inlined sites calls `memset@GLIBC` for 8 bytes.

**Time per stage.** This is #3718's stage-counter harness with induction split by
`i9/stage_patch.py` into `elim_construct` (the arena's construction, `node`/`append_to`/`close`)
and `elimination`. It ran 6 rounds per arm in rotated order on one pinned CPU, as wall-clock
`wall` passes (the VM exposes no PMU). Medians are in ms per decode:

| stage | base | V6 | V6b | V6c (ceiling) | V6 − base | V6b − base |
|---|--:|--:|--:|--:|--:|--:|
| `elimination` | 34.13 | 26.62 | 26.67 | 26.53 | −7.51 | −7.46 |
| `elim_construct` | 10.26 | 16.67 | 12.92 | 10.61 | **+6.41** | +2.66 |
| every other stage | 310.95 | 310.10 | 311.88 | | ≈0 | ≈0 |

- In context, the loop is cut **22%**. The kernel bench's 27-30% was measured from the verbatim
  copy; in-context master already runs leaner, at 110.8 against 136 Ir/step.
- The elimination's in-context share is **9.6%** of decode, close to the instruction share (10%)
  that the projection used.
- **The port's construction overhead cancels 85% of the loop's saving** (+6.41 against −7.51 ms).
  No other stage moves.
- V6b, which stores the link words directly with the same semantics, removes the `memset` calls:
  0 `memset` calls in the function, and the construction overhead falls to +2.66 ms. The rest is
  the construction asserts V6 added (`node`, `append_to`, `close`). V6c makes those asserts
  debug-only. It is **not B5-valid** and is used only to price them: construction is then 10.61
  against 10.26 ms.

## 3. Frozen rule (bench-v6-in-context-i9), before any i9 data

Registered with the claim (#3744). Rounds, arms and cells are frozen here.

**Arms** (`arms/arms.json`): each arm is the base decoder (master's `src`, identical to
`f529dc4b`) with its patches applied in order. Every touched file is checked by its blob id, and
every untouched one must keep the base's.
- `v6`: #3724 at `8f9c9d8f` (`out_scratch_flat.rs` byte-identical to that head's; B5 ACCEPTED at #3741).
- `v6b`: V6 with `node()`'s link-word zeroing as direct stores (rescue).
- `t5`: **research arm, not B5-reviewed**. The hot-loop-chain-spelling `T5` shape in production
  `out_tail_tour.rs`: `LONG` words are copied inside the page loop (with an AVX2 32/64-byte copy
  where the CPU has it) instead of returning to the caller for each. It stops with the old
  `ChunkHit::Long` only where the caller's own checks would leave the fast path, so every
  truncation, evacuation and settlement decision is unchanged. This is the spelling keeper on
  the paths the cells measure: `T` is used by 1T `decode` and `BzReader::parallel`'s settle.
  `P6` (`Program::spell`) is used only by `decode_parallel`, which no cell runs, so it is not an
  arm.
- `v6b_t5`: **the composite**, `v6b` and `t5` together. single-thread-fused-settle has not landed,
  so it is not included.
- `v6c`: ceiling, **not B5-valid**, stage counters only, never a merge candidate.

**Powered A/B** (`v6`, `v6b`, `t5`, `v6b_t5` against base): one `examples/ab.rs` run per cell,
all five arms, the order rotated each round and reversed every other cycle (ab's `arm_order`).
Settle follows `bench/settle_policy.json`. Wikidata runs 1T pinned and 10T unpinned, 120 rounds
each. Text runs 1T pinned and 10T unpinned, 60 rounds each. Both default and jcc32 builds.
120 rounds give 80% power for a 0.5% 1T difference at a per-pair sd up to 1.95%
(run-20261219T144021Z measured 1.82% and 1.01%). At 10T the resolution is about 2.5% (sd about
7%); it is stated, not assumed.

**Statistic:** the geometric mean of paired arm/base wall ratios with its 95% t-interval.

**KEEP** an arm iff all of these hold:
- wikidata/1T's interval lies wholly below 1.000 in **both** builds;
- no other cell's interval lies wholly above 1.000;
- every decode is byte-exact against libbzip2;
- no cell's median peak RSS rises more than 1% at 1T or 5% at 10T (the claim's frozen wording).
  Unpinned 10T peak RSS moves ±7% between rounds of one binary. At 120 (60) rounds, the
  median's sampling error is about 0.5% (0.7%), far inside the slack. The paired RSS interval
  is printed as diagnosis.

Otherwise the arm is **NOT SHOWN**: recorded and not rerun at the pin.

**Additivity** (step 4, from the same rounds). For the composite, each round's interaction is
log(`v6b_t5`/base) − log(`v6b`/base) − log(`t5`/base), summarised by its geometric mean and 95%
t-interval per cell:
- an interval containing 1.000 means the gains **add**;
- wholly below 1.000 means the composite **exceeds the product** of its parts;
- wholly above 1.000 means the parts **interfere**. Diagnose an interference from the stage
  counters, through the `spelling`, `rle1` and `crc` stages and the two elimination stages. `i9/score.py` implements
the rule. The whole-process `perf stat` cycles at 1T (15 repetitions per arm per build) are
reported with Welch intervals as diagnosis, not as the decision.

**Stage counters** are diagnosis, not acceptance. They cover base, `v6`, `v6b` and `v6c` at 1T,
7 repetitions, the arms rotated each repetition, and the passes `discover_pmu.py` offers (cycles,
instructions, Top-Down Level 1 with #3718's single-active-thread correction). For each arm
against base, with E = base `elimination` cycles and T = base total:
- ΔE/E is the in-context loop cut, against the kernel bench's 0.730/0.711;
- E/T is the time share;
- ΔC/|ΔE| is the construction offset;
- ΔO/|ΔE| is every other stage's offset, naming the stage with the largest rise.

The explanation follows from which term accounts for the gap between the projection (kernel
cut × E/T) and ΔT:
- **(1) small share** if E/T < 4% (the projection assumed 10%);
- **(2) overlap / another limiter** if ΔO/|ΔE| > 0.5;
- **(3) harness misrepresents context** if ΔE/E > 0.86 (less than half the kernel's cut);
- **(4) port-added work outside the loop** if ΔC/|ΔE| > 0.5.

More than one may hold. `i9/stage_score.py` prints these terms per build and arm. The VM points
to (4).

## V6b against #3741's B5 argument

V6b changes one statement of #3724's port, in `node()`:
`self.a[at..at + L::STRIDE - 2].fill(0)` becomes direct stores to `self.a[at]` and `self.a[at + 1]`,
plus `self.a[at + 2]` and `self.a[at + 3]` when `L::STRIDE == 6`.

- **Same writes.** A `const` assert pins `L::STRIDE` to 4 or 6, so the build fails for any other
  layout. For those two strides, the stores zero exactly the indices the slice did, `at` to
  `at + STRIDE - 3` inclusive. Invariant I (a fresh node's link words are zero, so every link
  names a node or none) is established by the same values at the same indices.
- **Same safety.** All are safe, bounds-checked indexings, with no `unsafe`. The one difference is
  the order of failure: the slice checks its whole range before writing, while the stores check
  each index in turn. An out-of-range `at` would panic either way, before `node()` returns and
  before any elimination runs. #3741's argument relies on `node()` returning only with I
  established, which holds for both forms.
- **Checked.** V6b's lib tests pass (308), including #3724's
  `narrow_sound` tests (I checked before every register-chain run in debug builds). It is
  byte-exact on Wikidata and text at 1T and 10T in both builds.

A reviewer re-checking B5 for V6b needs only this delta against #3741's ACCEPT at `8f9c9d8f`.

## 4. Composite

The owner listed V6, the spelling keeper P6 (and the other #3721 keepers), and
single-thread-fused-settle if it has landed. On 19 December 2026:
- single-thread-fused-settle has not landed (claim open, no hold, no PR);
- no #3721 keeper (P6, P7, T5) has a production port (claim
  `hot-loop-chain-spelling-production` open, no hold, no PR).

So the composite is `v6b` plus a research port of T5, measured in the same run (section 3).
`t5` is not B5-reviewed and is not a merge candidate here. A KEEP for it or the composite says
the composite's gain is real and shows how much the spelling port is worth to
`hot-loop-chain-spelling-production`, which owns its production form. On the VM, `t5` is
byte-exact on Wikidata and on all six `ab gen` corpora at 1T and 10T, and passes its 303 lib
tests.

**VM indication (not evidence; `vm/stage_wall_composite.sh`).** Default build, 8 rotated rounds,
median ms per decode:

| stage | base | v6b | t5 | v6b_t5 |
|---|--:|--:|--:|--:|
| `elimination` | 34.25 | 26.34 | 33.77 | 26.60 |
| `elim_construct` | 10.29 | 12.79 | 10.28 | 12.75 |
| `spelling` | 44.29 | 44.48 | **40.32** | **43.77** |
| sum of stages | 350.21 | 342.77 | 344.36 | 342.66 |

The paired wall ratios against base, with 95% t-intervals, are:
- v6b 0.970 [0.951, 0.991];
- t5 0.979 [0.957, 1.001];
- v6b_t5 0.968 [0.945, 0.992].

The interaction is 1.019 [0.991, 1.049]. The elimination gains add, but T5's spelling gain
(−4.0 ms, every round) almost vanishes in the composite (−0.5 ms, every round).

The two patches touch disjoint files, and the composite's spelling functions are byte-for-byte
the same size. What differs is placement: the hot `spell_inline_long_avx2` starts at 0 mod 64
in `t5` and at 16 mod 64 in `v6b_t5`. In jcc32 builds both start at 32 mod 64, and spelling is
43.2 (`t5`) against 44.1 ms (`v6b_t5`), so T5's default-build gain is itself placement-dependent.
So on the VM the apparent interference is code layout, not a mechanistic interaction.
`run.sh` records every hot function's address and offset mod 64 (`layout.tsv`) so the i9
readback can tell the two apart.

## Files

- `readback/`: `intervals.py` and its output for run-20261219T144021Z.
- `vm/`: the TSC probe (`probe.rs`, `probe_main.rs`, `patch_probe.py`, `probe-runs.jsonl`,
  `probe_an.py`), the stage-counter wall runs, and Cachegrind/Callgrind summaries.
- `arms/`: the arm patches and `arms.json` (`t5.patch` touches `src/open/out_tail_tour.rs`; the
  rest touch `src/open/endpoint/out_scratch_flat.rs`).
- `i9/`: `run.sh` (the recipe, `just submit bench-v6-in-context-i9`), `stage_patch.py`,
  `stage_score.py`, `score.py`.
