# `zero-memset-u9u10-i9`: registration (frozen before any physical data)

> **Status, 5 December 2026: not dispatched; superseded for its primary question by #2507.**
> The independent investigation `decoder-composition--u9-u10-i9-transfer` (#2506/#2507,
> `research/composition-probes/u9-u10-i9-transfer/`) registered the same physical U9/U10
> question with a wider grid (1-20 threads; Wikidata, text and runs panels; A/A; RSS), merged
> first and is queued. It also found and repaired the same pool liveness defect. Running this
> plan as well would spend the i9 twice on one question, so its two recipes were withdrawn
> before merge and kept, frozen, under `plans/` (no queue rows, never under `bench/cooperative/`).
> What this record adds: the C3/C4 attribution arms (whether U9/U10's gain *over #2485/#2487*,
> not over the shipped decoder, transfers; and Aos4 against Aos6 at 8-10 threads), the
> error-kind divergence in `findings.tsv`, and a validated `ARM@EXE` child harness.
> **Conditional next step:** if #2507's readback shows U9 or U10 transferring against the shipped
> decoder at 8 or 10 threads, register `plans/` as a new experiment at a fresh pin (re-pinning
> `roles.candidate`, budget within this investigation's ceiling) as the attribution follow-up;
> otherwise this record closes with its findings.

**Investigation:** `decoder-composition--zero-memset-u9u10-i9` (programme `decoder-composition`;
draws on `decoder-composition--zero-memset-clamped-direct-open`, #2499, without owning it).
**Purpose:** `comparative-development`. No production adoption, root default or gate change
follows from any outcome here; a transfer only names the next eligible production path.
**Authority:** owner direction of 4 December 2026 (decisions PR #2500): physical i9 experimentation
on the existing native cooperative runner does not wait for Podman housing.
**Recipes:** `bench/cooperative/bench-u9u10-i9-wikidata.json` (primary) and
`bench/cooperative/bench-u9u10-i9-text.json` (workload guard), both schema 2, `measure` plans.
`roles.candidate` = `fc562f72be34aae28cb0281831d682803dd8b807` (master holding #2499's probe
crate). Dispatch only where `git diff --quiet <candidate> <pin> -- src Cargo.toml Cargo.lock
rust-toolchain.toml examples/ab.rs research/composition-probes/zero-memset-clamped-direct-open
research/fused-scan-mtf research/parallel-bitstream-scan` holds (the decoder sources, the frozen
probe crate, its path dependencies, the harness and toolchain); this crate is the registered
harness at the pin. The check is the dispatcher's (the ready tag is set only at a pin where it
holds), not the runner's.

## 1. Question

#2499 found, on a 2-vCPU Xeon VM and in Callgrind's simulated 256 KiB L2 / 2 MiB L3, that U9
(`OverlayU16Chunk512` + `Stride256Clamped8` chase + `u128 PerChFull` Aos6 + V3 pre-Huffman
header routing + `open_cap_sandwich`, pool cap `(2t).min(8)`) and U10 (the same with Aos4) beat
#2487's C4 by 7-13% and #2485's C3 by 2-7% at one and two threads, with 118-410 KiB less Open
heap. Its physical transfer was `UNKNOWN`. On the i9-10900K (10 cores, 20 threads, 256 KiB L2 a
core, 20 MiB shared L3):

1. **Transfer:** do U9 and U10 keep a material wall-time advantage over C4 (primary reference),
   the shipped decoder in the same process and loading (C0_ship) and C3, at 1, 4, 8 and 10
   threads on the pinned Wikidata corpus?
2. **Aos4 against Aos6 under a real shared L3:** at 8 and 10 threads, where 8 pools share the
   L3, does U10's 26.6% lower simulated L3 write-miss count make it faster than U9?
3. **Memory:** is any U arm's peak RSS more than 1.10 x C0_ship's at any thread count?
4. **Guard:** on the text guard, where C3/C4 regressed +85-90% on the VM and V3 header routing
   rescued it, is any U arm materially slower than C0_ship?

## 2. Arms, harness and corpora

Seven arms in registered order: `mibz2` (examples/ab.rs's own in-process arm: the shipped
decoder streaming from the file; the external anchor), and, through
`ARM@research/composition-probes/zero-memset-u9u10-i9/coop-arm.sh`, `C0_ship`, `C0_ship_AA`
(the same shipped decoder under a second name: the A/A control), `C3_2485_m3_ovl`,
`C4_2487_v7_smart`, `U9_ovl_clamped_aos6_L16`, `U10_ovl_clamped_aos4_L16`. The probe arms are
#2499's `ArmSpec`s, called through `decode_arm_sink_arc` with `cold16 = false`, from a copy of
its sources in `zmcd-live/` that differs from the frozen crate only by four lines in
`pool.rs` (`diff -r` shows exactly that): a liveness fix, `notify_all` on `cv_work` when a
worker leaves `take_job` on a drained queue. Without it, whenever threads exceed the pool cap
`(2t).min(8)` (9 or more threads), workers parked while `in_flight >= max` can outnumber the
recycles left after the queue drains (each `notify_one`), one stays parked and the decode never
joins: 3 hangs in 240 ten-thread text decodes on the VM (C3 once, U10 twice; gdb: main in
`join`, one worker in `take_job`'s wait), 0 in 480 with the fix. #2499 measured 1 and 2
threads and never reached it. The fix changes no decode work; the original crate (held by its
own investigation) is untouched. The child also exits nonzero after a 120 s watchdog, so any
other liveness fault fails one run instead of stalling the runner. Every probe arm reads the whole file into one buffer and then decodes, so
loading is matched among them. `mibz2` against `C0_ship` is an anchor only: it differs in loading,
build unit (`moonshot` feature, the probe's LTO unit), process start through the shim, and output
delivery (`C0_ship` reads through `BzReader::read` into a 256 KiB buffer; the composed arms deliver
through sink callbacks, so ratios against `C0_ship` include that API copy). C4 is therefore the
primary reference for speed and the informative one for memory; C0_ship's whole-buffer RSS makes
`MEMORY-HARM` against it a loose bound.

`coop-arm.sh` builds this crate (`--offline`, untracked `Cargo.lock`, no registry dependencies,
its own target directory) once per checkout HEAD,
inside the first spawn of the discarded warmup round, and then `exec`s `u9u10-child`. The child
prints ab's child record: `wall` (decode + hash, after the whole-file read, which is reported
apart as `read_s` and is not kept by the cooperative samples), `cpu` (`/proc/self/stat` user + system,
10 ms ticks), `rss_kb` (`VmHWM`, reset at `exec`, so the shell never counts), `out`, and `hash`
(examples/ab.rs's `Hash`, verified equal to ab's own on all three corpora). The cooperative
driver (`bench/coop_measure.py`) runs the prepared `ab run` with `--settle 0 --unpinned
--prespin-ms 100 --sysfs-state`, a 120 s `ab settle` before each batch (60 s in the first draft; raised with #2510's evidence), rotate-and-reverse arm
order by global round, and `verify_grid` (one output hash over the whole grid, every run a
success, regime equality across batches).

| recipe | corpus (sha256) | threads | batches x rounds | warmups | batch_seconds | budget_seconds |
|---|---|---|---|---|---|---|
| `bench-u9u10-i9-wikidata` | `corpora/wikidata.bz2` (`82f65ace...`, 431 blocks, 209,700,196 B out) | 1, 4, 8, 10 | 3 x 7 (21 rounds; 14 complete one rotate-and-reverse cycle of 7 arms) | 1 a batch | 900 | 2100 |
| `bench-u9u10-i9-text` | `research/composition-probes/zero-memset-u9u10-i9/corpora/text.bz2` (`dfdb0c7c...`, `ab gen DIR 4`, pinned v0.5.22 text, 15,875,364 B out, the size #2499 used) | 1, 4, 10 | 3 x 7 | 1 a batch | 400 | 900 |

Investigation ceiling: `investigation_budget_seconds` 4800 (both plans; 3000 s registered here,
1800 s left for evidence-informed variants under section 5). Equal total thread budgets: every
arm at a cell receives the same requested thread count, unpinned; the probe pool's cap
`(2t).min(8)` is part of the arm as registered in #2499.

## 3. Pre-data validation (VM, not evidence)

- `u9u10-child verify 1,2,4,10` on Wikidata, text and runs: every arm at every count, full-output
  SHA-256 and ab hash identical (72/72); ab's in-process `mibz2` hash equal on all three.
- `u9u10-child malformed 1,3,10` on the 15.9 MB text (6 truncations, 8 single-bit flips at
  spread offsets): every arm ends exactly as `C0_ship` except one case, a truncation at byte
  2378 (inside the first block's tables), where all composed arms (C3, C4, U9, U10, every
  count) report `BadCodeLength` and the shipped decoder `Truncated`. On the earlier 1.2 MB
  text all 14 cases matched. This is #2499's own error-kind divergence (its 13/13 suite did not
  cover it), recorded as a finding; it does not touch valid-input timing, but it blocks any
  production use of these arms as they stand.
- Real `coop_measure.measure_batch` + `verify_grid` smokes of both plans at reduced grids
  (`smoke/`): one hash across each grid, every run a success, CPU positive.
- An independent review (before merge) found that a tracked lock with `--locked` would fail the
  build after any root version bump, that a 7-round text guard on a 1.2 MB corpus would leave
  A/A undecidable and could read 0 CPU ticks, and that the read inside `wall` diluted ratios;
  all fixed above before data.
- No unsafe code (`#![forbid(unsafe_code)]`); clippy with `-D warnings` clean.

## 4. Decision rule (frozen)

Statistic: per thread count t and arm pair (X, R), the paired ratio `wall(X)/wall(R)` by global
round; its geometric mean g and a 95% percentile bootstrap interval [lo, hi] over rounds
(10,000 resamples, seed 2499). `score.py` implements this and is the only scorer.

- **Validity:** at each t, the A/A *median* paired ratio `C0_ship_AA/C0_ship` must lie within
  [0.97, 1.03] (inclusive, linear). The median, not the geometric mean, because the first
  cooperative i9 screen of this programme (#2510, cycle-tape) was voided by three isolated
  single-cell spikes moving an A/A geometric mean to 0.962; spikes still widen every verdict's
  bootstrap interval. The A/A geometric mean and interval are reported beside it; otherwise every verdict at that t is `INVALID(A/A)`, and the
  overall reading reports that count as undecided, never as a non-transfer. Known before data:
  the shipped decoder was the noisiest arm on the VM (1-thread runs 0.39-0.65 s), so the gate can
  invalidate a count even where the composed arms are steady; that is accepted as the price of
  a conservative harness check. `verify_grid` must accept
  the grid first; a grid it refuses is no evidence.
- **Transfer (U9, U10 against C4; the same reading against C0_ship and C3):**
  `TRANSFERS` iff hi < 1.00 and g <= 0.97; `REVERSES` iff lo > 1.00 and g >= 1.03;
  `SMALL-GAIN` / `SMALL-LOSS` for an interval wholly below / above 1 with |g - 1| < 3%;
  otherwise `NULL`.
- **Aos4 against Aos6 (U10/U9, reported at every t, answered at 8 and 10):** `AOS4-BETTER` iff
  hi < 1.00; `AOS6-BETTER` iff lo > 1.00; otherwise `EQUIVALENT`.
- **Memory:** `MEMORY-HARM` for a U arm whose median `rss_kb` exceeds 1.10 x C0_ship's at the
  same t. Peak RSS against C4 and the anchor's are reported.
- **Guard (text plan, U9 and U10 against C0_ship):** `GUARD-HARM` iff g >= 1.05 and lo > 1.00
  at any t; else `GUARD-OK`. C3/C4 on text are context only.
- **Overall, per U arm (against C4):** `TRANSFERS` iff `TRANSFERS` at >= 3 of the 4 counts,
  including 8 or 10, with no `REVERSES` and no `MEMORY-HARM`; `PARTIAL` if `TRANSFERS` somewhere
  else (marked `with MEMORY-HARM` where it applies); `REVERSES` if any count reverses; otherwise
  `NO TRANSFER`; counts invalid by A/A are listed as undecided. A `GUARD-HARM` for that U arm is
  appended to its reading (`... ; GUARD-HARM at t`), and a guard count invalid by A/A is
  `GUARD-UNDECIDED` there.
- `C0_ship/mibz2` is reported as the loading anchor, never judged.

## 5. Evidence-informed variants (chosen by this rule, within the 4800 s ceiling)

"The better U arm" is the one with the lower geometric mean against C4 pooled over 8 and 10
threads. The cases are taken in this order; the first that applies decides.

- **U arm transfers at 8 and 10** (or SMALL-GAIN there): the variant extends the same arms
  (`mibz2`, `C0_ship`, `C0_ship_AA`, the better U arm, C4) to 12, 16 and 20 threads, where SMT
  siblings and the fixed pool cap of 8 bind. Question: does the advantage survive when the pool
  cap, not the core count, limits concurrency?
- **Transfers at 1/4 but NULL or worse at 8/10:** the variant adds cap-ablation arms
  (the better U arm at caps `2t` and `t + 2` through the probe's own `decode_parallel_sink`
  with an explicit cap; no decoder change) at 8 and 10 threads, testing whether the cap of 8,
  rather than the kernels, removes the advantage under contention.
- **REVERSES at 1 thread:** stop; a scoped obstruction for the composition's physical
  transfer, with the cache-model mismatch recorded (Callgrind's 2 MiB L3 against the i9's).
- **A/A INVALID at any count:** a new plan repeating only the invalid counts, with 21 rounds,
  scored alone by this rule (not pooled), the delta saying why; a second failure stops those
  counts as harness-limited. This case is taken first when it applies to 8 or 10.
- **Anything else** (for example TRANSFERS at 8 but not 10, or no transfer anywhere without
  reversal at 1): stop. The reading is recorded as it stands, with no variant.

## 6. Readback

Read through the exact-pin continuations `evidence:bench-u9u10-i9-wikidata@<pin>` and
`evidence:bench-u9u10-i9-text@<pin>`; extract the final bundle, run
`python3 research/composition-probes/zero-memset-u9u10-i9/score.py BUNDLE --plan
bench/cooperative/<recipe>.json --json research/composition-probes/zero-memset-u9u10-i9/data/<recipe>.json`, and append the reading to
`READBACK.md` and `findings.tsv` citing `receipts/<attempt>/`. Partial batches are progress,
never evidence.
