# default-a5a6a-fast-build: physical transfer screen of the guarded A6a V2

**Question (frozen 7 December 2026, before any physical data).** On the physical i9-10900K,
does the preserved guarded A6a V2 (`6908d990`: guarded 1008/1024 `OutQ16`, packed `Slot8`
with lazy `thin[a]`, and the batch-hoisted injective first pass, all in safe Rust) change the
shipped default decoder's elapsed wall time on the primary corpora, against current master, at
the thread counts users run? This is the early physical target screen PERFORMANCE-POLICY §2c
requires before a default-path change to worker working sets and output assembly merges.

**Why now.** §2b names this candidate (owner direction, 2 December 2026): its frozen VM clause-3
STOP stands, but all four primary VM CPU intervals lay below unity (Wikidata `workers-lazy` CPU
0.9161 [0.8869, 0.9440] at 1W and 0.9177 [0.8965, 0.9398] at 4W on the default build; 0.9388
[0.8997, 0.9934] and 0.9415 [0.9058, 0.9840] on JCC-32B). Those are CPU readings on a 4-vCPU VM.
Physical wall-time effect is **unknown**. The V2 decoder paths (`src/open.rs`,
`src/open/outq.rs`, `src/open/checks.rs`) were untouched on master between V2's base `59065a5b`
and `5beac1cf`, apart from feature-gated research hooks; V2 merges onto `5beac1cf` without
conflict. No other queued or returned run measures A6a.

## Arms (equal thread count in every cell)

| arm | executable | decoder |
|---|---|---|
| `mibz2` | `ab` at the dispatched pin (`measure.prepare`) | the candidate's shipped default decoder: in-executable reference and A/A control against `cand` |
| `cand` | `child.sh`: `ab` built from `git archive` of the pin | the candidate's shipped default decoder (`BzReader::new` at 1 thread, `BzReader::parallel` above) |
| `base` | `child.sh`: `ab` built from `git archive` of `5beac1cf` | master's shipped default decoder, same build recipe |

`cand` and `base` are built identically (`cargo build --release --locked --example ab`, same
toolchain, separate target directories) in a discarded warmup round, so the comparison is between
two executables built the same way, differing only in source. `mibz2` against `cand` is the same
source built twice: its interval measures the cross-executable offset this design is exposed to.

## Exact contract

- Output: `verify_grid` requires one output hash across each panel's grid: Wikidata
  `a8830caee5c511a6` (209,700,196 bytes), text `fc777964fd9417b8` (7,937,675 bytes); the scorer
  checks both values.
- Local exactness (`child.sh check`, 7 December, 4-CPU container): `cand` and `base` produce the
  same hash at 1 and 10 threads on text, `runs` and `pattern` (6/6 PASS; text `fc777964fd9417b8`).
  `cargo test --release --lib open::` on the candidate: 52 passed, 1 ignored.
- Safety: no new `unsafe` (`src/open/outq.rs` keeps `#![forbid(unsafe_code)]`; `src/open.rs`
  declares no `unsafe`).
- Memory: `rss_kb` is the child's `ru_maxrss`, as in every `ab child`.

## Registration

Two panels, one corpus each, because `verify_grid` requires a single output hash per grid
(found by the independent review before any data):
`bench/cooperative/bench-a6a-v2-transfer-i9.json` (Wikidata, `corpora/wikidata.bz2`, budget
1500 s) and `bench/cooperative/bench-a6a-v2-transfer-i9-text.json` (text, budget 900 s). Both allow 600 s per batch, so whichever panel runs first can absorb the two `child.sh` builds in its batch-0 warmup. Each is
3 batches of 8 paired rounds (24 rounds), 1 warmup, rotate-and-reverse arm order by global round,
unpinned (`--unpinned`), threads 1, 4, 8, 10 and 12, `--settle 0 --prespin-ms 100
--sysfs-state`, a 60 s machine settle before each batch, and `prepare` with `--locked`. Regime
keys as the sibling cooperative screens. `roles.candidate` is `698f6532` (V2 merged onto
`5beac1cf`); `roles.baseline` is `5beac1cf`. Dispatch only at a pin where `git diff --quiet
698f6532 <pin> -- src Cargo.toml Cargo.lock` holds. Expected duration about 10 minutes of
measurement for Wikidata and 3 for text, plus two builds in the warmup of whichever panel runs first.

## Frozen decision rule

For each primary corpus and thread count, pair `cand` and `base` by global round and summarise
`wall(cand)/wall(base)` with `bench/coop_decoder.py geo_ci` (geometric mean, 95% t-interval,
n = 24). CPU and peak-RSS ratios are reported the same way, as diagnostics.

- **Validity:** `verify_bundle` and `verify_grid` pass, both hashes match, and no run errored.
  Otherwise INVALID: nothing is concluded and the next step is recovery or a redesigned
  experiment, never an unchanged rerun.
- **Inconclusive cell:** where the A/A interval `mibz2/cand` lies wholly outside [0.98, 1.02],
  that cell's cross-executable offset is too large to read; it counts neither as harm nor as gain.
- **HARM** if any other primary cell's wall interval lies wholly above 1. This blocks production
  integration of V2; record the scoped evidence and repair or defer through the claim.
- **INCONCLUSIVE** if there is no HARM and a primary corpus has no readable cell (every cell of
  that corpus inconclusive, or its panel missing). Not a pass: the next step is the smallest
  justified redesign, never an unchanged rerun.
- **GAIN** if no HARM, not INCONCLUSIVE, and at least one Wikidata cell's wall interval lies wholly below 1.
  Production integration proceeds through PERFORMANCE-POLICY §1–2 and exact-head CI (the CI
  paired bench remains the acceptance; this screen is risk reduction, not adoption).
- **NEUTRAL** otherwise (both primary corpora readable): no credible physical primary wall harm. Production integration may
  proceed under §1–2, with the physical wall gain reported as unestablished.

Peak RSS above 1.10 (point estimate) on any primary cell is listed by the scorer and reported against PERFORMANCE-POLICY §2 rule 4 whatever
the verdict. The screen judges only primary wall time at these counts; secondary corpora and
other thread counts are left to the CI paired bench and to the next release's §3.5 gate.

Score: `python3 research/composition-probes/a6a-v2-transfer/score.py <Wikidata final bundle> <text final bundle>`.
