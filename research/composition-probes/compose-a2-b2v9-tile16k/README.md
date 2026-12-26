# Composing Exact Decoder Changes on v0.5.38 (Whole-Call Pricing + Empirical Additivity)

**Branch:** `research/compose-a2-b2v9-tile16k` (off `origin/master` @ `29ce1ebc82`, v0.5.38 + `#4027`)
**Objective:** Fresh public `decode_parallel` on `wikidata-x4.bz2` (838,800,784 B, 204,786 4 KiB output pages, 932 Open blocks), 10 workers, i9-10900K: **125.77 ms (6.67 GB/s) → 83.88 ms (10.00 GB/s)** (`-41.89 ms` gap).
**Scope:** Research, modeling, and disposable-worktree empirical verification only. No `src/` edits on master, no PRs, no hardware dispatch, no heavy CI, no release-policy changes, no reopening of held huge-page work.

**Checkpoints synthesized (without duplicating their active mechanisms):**
- `claude/loving-goodall-dg1hv3` @ `396adb69` (`research/composition-probes/fresh-output-pay-once/`)
- `claude/quirky-hopper-j5ap9r` @ `e1a43808` (`research/explorations/compressed-front-end/`)
- `b95d013c8803` (`research/uc-intermediate/`)
- Plus open PRs `#4109` (`A2` tape ownership), `#4111` (Rust-1.80, bounds-check-restored, runtime-dispatched, `h06`-gated `H81`/`b2v9`/`LB64`), `#4100` (`S_sparse`), `#4097` (`W1_J3`), and `a292752b` (`Program::emit TILE=16K` + `early` safety audit).

## Headline Finding

Across **10 real release binaries** compiled on `29ce1ebc82`, **150 public + 100 direct exactness checks**, **500-case malformed-input differential parity on both public and direct routes**, a **40-cell `10t_direct` Callgrind additivity matrix** (`LL=2 MiB` per-worker share & `LL=16 MiB`, Wikidata train, held-out `wikidata-distinct`, and ELF binary), and **multi-worker `minflt` measurements** on all 431 real Wikidata blocks (`209.7 MB`):

1. **The 100%-safe-Rust, zero-new-`unsafe` triple composition `A2 (#4109) + b2v9 (#4111) + TILE=16K (a292752b)` reaches ~`120.25 ms` (`-5.52 ms`, 13.2% of the gap) and *beats* `A2 + b2v9 + LB64 + TILE=16K` (`120.51 ms`, `-5.26 ms`, requires B5 `unsafe` review) once real `minflt` and L1d/LL collisions are counted.**
2. **`LB64` collides directly with `TILE=16K` on L1d reads** (empirical `D1mr` additivity `0.621×`, inside our preregistered `[0.55, 0.90]` band!): `LB64`'s `-108.6k` `D1mr` win over `b2v9` flips to **`+20.8k D1mr`** on top of `A2 + b2v9 + TILE=16K`. Meanwhile `LB64` incurs **`+92.3k DL` misses** at `LL=2 MiB` (23× worse than `+4.0k` at `LL=16 MiB`), **`+2,370` minor faults** (`+9.5 MiB`) at `W=10` on 431 real Wikidata blocks, and drops from `-9.84M Ir` (`wiki_train`) to `-2.24M Ir` (`23%`) on held-out `distinct_held`.
3. **`A2 + b2v9 + TILE=16K` is 1.000×–1.026× additive** on `Ir`, `Bcm`, and `D1mr` across both `wiki_train` and held-out `distinct_held`, passes **354/354** release library unit tests, **100/100** direct exactness checks, and **0/500** direct malformed-input mismatches.
4. **No composition of open or drafted non-held mechanisms reaches `83.88 ms`.** `A2 + b2v9 + TILE=16K` leaves **36.37 ms**; even `MAX non-held + A1 + B5` (~`113.1 ms`) leaves **29.2 ms**.

## Wave 1: Blind-Calibrated Pricing Model & Corrected Pareto Frontier

Run: `python3 model.py && python3 pareto.py` (outputs: `results/calibration.json`, `results/pareto.json`).

- **Blind fit** on 5 `0.5.35` rows (`W_eff = 10.0`, zero fitted slope DOF): `F = 1.142 µs/fault`, `R = 0.291 µs/populated page` (`22.2 cyc/line` @ 4.89 GHz), `gap_base = 2.38 ms`, `gap_free = 1.93 ms`, train RMSE **`0.386 ms`**.
- **Blind held-out classification:** **15/16** WIN/STOP/NULL correct (the single miss is `prefault_block_stop`, where median perf cycles dropped `-12.7 core-ms` while paired wall regressed `+5.0 ms` from blocking `MADV_POPULATE_WRITE` tail serialization).
- **Release chain:** `0.5.34→0.5.35` (`-5.88` obs vs `-5.95` pred), `0.5.37→0.5.38` (`-10.27` obs vs `-10.12` pred).
- **Fixes vs `whole-call-pricing-0538/pareto.py`:**
  - Overlap factor `c ∈ [0.65, 1.00]` (central `0.88`) applies **strictly** to overlapping CPU-execution savings, never to physical kernel-fault or serial-gap bills.
  - Updates `H81`/`b2v9`/`LB64` from `#4105/#4106` to `#4111` (Rust-1.80, bounds-check-restored, runtime-dispatched, `h06`-gated: `LB64` `h06` risk drops from `+0.56%` to `+0.11%`).
  - Adds `tile16k` (`a292752b`), `W1_J3` (`#4097`), `early_place_fixed` (requires `a292752b`'s fail-closed `PlanOutcome::Failed` fix), and the superadditive `early + links_hosted` synergy from `fresh-output/pool-1.txt` (`-1,018` extra scratch DRAM lines/blk, `-473` fewer output L3 hits/blk, `0%` spelled elsewhere, `10.0/10/12` live buffers).
  - Uses Monte Carlo propagation (`N=4,000`, seed `20261226`).
- **Key Wave 1 non-dominated DRAM composition:** `A2 + b2v9 + early + links_hosted` (`121.64 ms`, **`ΔDRAM = -0.59 GB`**, dropping `E2@3.45` from `101.9` to **`84.3 ms`** — conditional on `#4104` confirming `R4 ≥ +0.15 GB`, fail-closed `early`, and B5 lease proof).

## Wave 2: Empirical Verification on Real `10t_direct` Code Path

> **Route catch:** On a 4-vCPU VM without SMT (`shared_cores == false`), public `decode_parallel` falls back to `StreamDecoder` (`pool`) and never enters `Program::record`/`emit`. Wave 2 caught this via `callgrind_annotate`, then re-ran exactness, malformed parity, `minflt`, and a 40-cell Callgrind matrix through a minimal counting shim calling `placed::contiguous::Decoder::plan` + `Buffer::finish` (`visit`) and `decode_whole` directly.

### Corpora (from `origin/bench-data` + local host)
- `wiki_train.bz2`: 63 real Wikidata blocks (**37 Open-`Program`**), 33,300,030 B, FNV-1a `f8a5fad506e4fdd2`
- `wiki_w02_w03.bz2`: 89 real Wikidata blocks (**45 Open-`Program`**), 40,500,009 B, FNV-1a `b00a71aa1696c280`
- `wiki_all.bz2`: 431 real Wikidata blocks (full `w00..w11`), 209,700,196 B, FNV-1a `7e03818a3b10adaa`
- `distinct_held.bz2`: 40 held-out `prefix/wikidata-20261214` blocks (**23 Open-`Program`**), 24,299,967 B, FNV-1a `d3eddd3b767b8bd9`
- `elf_bin.bz2`: `/usr/bin/git` (`bzip2 -9`, 0 Open-`Program`), 4,640,384 B, FNV-1a `b890b5457944b096`
- `text.bz2`: `docs/site/**/*.md` (`bzip2 -9`, 0 Open-`Program`), 5,124,257 B, FNV-1a `f79abd6cd4f7631e`

### Exactness, Tests & Malformed Parity
- `cargo test --release --lib` (`a2_b2v9_tile16k`): **354 passed, 0 failed, 7 ignored**
- `cargo test --release --lib open::` (`a2_lb64_tile16k`): **84 passed, 0 failed, 5 ignored**
- Public `decode_parallel` exactness (10 variants × 5 corpora × `W=1,4,10`): **150/150 PASS**
- Direct `visit` + `decode_whole W=4` exactness (10 variants × 5 corpora): **100/100 PASS**
- 500-case malformed-input differential parity (seed `20261226`, `W=1:250, W=4:250`): **0/500 mismatches** for all 9 variants on **both** public and direct routes.

### Zero-Double-Count Calibrated i9 Projection (`direct-callgrind-matrix.tsv` + `direct-wiki-all.tsv`)

`A2`'s `__memset_avx2_unaligned_erms` cut (`-6.18M Ir`, `-96.7k D1mw`, `-107.7k DLmw` in `visit` mode) is **inside** Callgrind deltas below (no separate `-1.10 ms` added). `tile16k` is priced at conservative prefetch-hidden `2.5 cyc/D1mr` (`[1, 4]` sensitivity). `flt_ms = Δminflt(W=10) × 4 × 1.142 µs / 10`.

| Variant | `wt2_no_d1` | `wt2_t2.5` | `wt16_no_d1` | `dist_t2.5` | `Δminflt` (W=10) | `flt_ms` | **`tot_wt2_ms`** | **`api_ms`** | B5? |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **`a2_b2v9_tile16k`** | -4.78 | -5.07 | -4.52 | -4.10 | **-986** | **-0.45** | **`-5.52`** | **`120.25`** | **no** |
| **`a2_h81_tile16k`** | -4.69 | -5.03 | -4.34 | -4.03 | -983 | -0.45 | **`-5.48`** | **`120.29`** | **no** |
| **`a2_b2v9`** | -4.86 | -4.86 | -4.60 | -3.99 | -1,156 | -0.53 | **`-5.39`** | **`120.38`** | **no** |
| **`a2_lb64_tile16k`** | -5.73 | -6.00 | -6.04 | -4.39 | **+1,609** | **+0.73** | **`-5.26`** | **`120.51`** | **YES** |
| `b2v9` | -3.49 | -3.49 | -3.39 | -2.64 | -237 | -0.11 | -3.60 | 122.17 | no |
| `lb64` | -4.59 | -4.59 | -4.98 | -2.98 | **+2,370** | **+1.08** | -3.50 | 122.27 | **YES** |
| `h81` | -3.25 | -3.25 | -3.17 | -2.50 | -288 | -0.13 | -3.38 | 122.39 | no |
| `a2` | -1.47 | -1.47 | -1.16 | -1.34 | -987 | -0.45 | -1.92 | 123.85 | no |
| `tile16k` | +0.08 | -0.21 | +0.08 | -0.11 | -92 | -0.04 | -0.25 | 125.52 | no |

*(Caveat: VM `W=10` oversubscribes 4 vCPUs; i9 `minflt` deltas may be smaller in magnitude, e.g. ~50% on `LB64`, leaving `a2_b2v9_tile16k` and `a2_lb64_tile16k` within ~0.3 ms while the former stays 100% safe and avoids `LB64`'s `+92k DL` and held-out drop.)*

### Empirical Additivity Ratios (`actual / sum_of_singles`)
- **`a2_b2v9_tile16k`:** `wiki_train LL=2m`: `Ir 1.000×`, `Bcm 1.026×`, `D1mr 1.019×`, `DLmw 0.681×`; `distinct_held LL=2m`: `Ir 1.000×`, `Bcm 1.023×`, `D1mr 1.001×`, `DLmw 0.978×`.
- **`a2_lb64_tile16k`:** `wiki_train LL=2m`: `Ir 0.997×`, `Bcm 0.958×`, **`D1mr 0.621×`**, `DLmr 1.045×`, **`DLmw 3.082×`**.
- **`b2v9 - h81` replication:** `wiki_train`: `+1.31M Ir`, **`-73.4k Bcm`**, `+51.5k D1mr`, `+4.7k DLtot`; `distinct_held`: `+857k Ir`, **`-36.9k Bcm`**, `+29.8k D1mr`, `-184 DLtot`.

## Scorecard vs Frozen Wave 1 `PREDICTIONS.md`

| Prediction | Status | Observation |
|---|---|---|
| 1. `A2 + b2v9` trivial signature merge, 0 new `unsafe` | **CONFIRMED** | 3-line merge in `open.rs`/`program.rs`; 354/354 tests pass |
| 2. `A2` removes tape `memset`, no `DL` regression | **CONFIRMED (larger)** | `-6.18M Ir`, `-107.7k DLmw` in `memset`, `-987` `minflt` at `W=10` |
| 3. `b2v9` vs `H81`: higher `Ir`/`D1`/`DL`, lower `Bcm` | **CONFIRMED** | `+1.31M Ir`, `+51.5k D1mr`, `+4.7k DLtot`, `-73.4k Bcm` |
| 4a. `tile16k` + `A2` + `b2v9` near-additive (`[0.85, 1.05]`) | **CONFIRMED** | `1.019×` (`wiki_train`), `1.001×` (`distinct_held`), `DLtot +151..+263` |
| 4b. `tile16k` + `LB64` sub-additive (`[0.55, 0.90]`) | **CONFIRMED** | `0.621×` (`wiki_train`); `LB64` `D1mr` flipped `-108.6k → +20.8k` |
| 5. Exactness & 0/500 malformed parity | **CONFIRMED** | 150/150 public, 100/100 direct, 0/500 malformed across all 9 variants |
| 6. Gap to `83.88 ms` remains `~30+ ms` | **CONFIRMED** | `36.37 ms` remains after `A2 + b2v9 + TILE=16K` |

## Where the Remaining 36.4 ms Must Come From & Reopening Predicates

No combination of incremental strip-wiring, tape, or CRC-tile changes can close **36.4 ms**. Closing it requires at least two of:
1. **Fresh-output page cost** (`~23.4 ms` kernel faults + `~4.4 ms` user fresh-line): owner-held `2 MiB` pages (remains closed until owner lifts hold + measures i9 clearing rate) OR contract-change output reuse.
2. **Compressed front end** (`~224 core-ms` remaining after `#3940`): `A1_late_labels` (`~5.9 ms` target) plus multi-stream Huffman or rank-emission elimination.
3. **Inverse-BWT + spelling** (`~390+ core-ms`): a new intermediate whose constructor + consumer jointly beat `~10–14 ms` and cuts DRAM reads below `2.88 B/B`.

**Reopening predicates:**
- `A2 + b2v9 + TILE=16K`: ready for a **single** matched i9 A/B once `#4109` and `#4111` report (forecast: **`120.25 ms [119.3, 121.6]`**; beats `b2v9` alone by `~1.9 ms`).
- `LB64`: only reopen if i9 proves `a2_lb64_tile16k / a2_b2v9_tile16k < 0.992` in both `D` and `J` AND Rust 1.80 + B5 unsafe review pass AND `minflt` overhead is bounded.
- `links_hosted + early`: reopen if `#4104` confirms `R4 ≥ +0.15 GB` AND base `0.5.38 ≥ 3.1 GB`, after fixing `early`'s fail-closed `PlanOutcome::Failed` invariant (`a292752b`) and B5 lease proof.

## Reproduce

```sh
python3 research/composition-probes/compose-a2-b2v9-tile16k/model.py
python3 research/composition-probes/compose-a2-b2v9-tile16k/pareto.py
python3 research/composition-probes/compose-a2-b2v9-tile16k/scripts/compose_patches.py <WORKTREE_AT_29ce1ebc82> a2_b2v9_tile16k
python3 research/composition-probes/compose-a2-b2v9-tile16k/scripts/analyze_wave2.py
```

Resolved standalone patches: `patches/composed-a2-b2v9-tile16k.patch` (zero new `unsafe`) and `patches/composed-a2-lb64-tile16k.patch` (competing B5 control).
