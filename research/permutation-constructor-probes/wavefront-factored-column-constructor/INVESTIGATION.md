# Investigation: complete wavefront derived-column constructor, with factored acquisition priced

Append-only record for `permutation-constructor-golf--wavefront-factored-column-constructor`
(mechanism `f-band-wavefront-column-constructor`). Frozen registration
[`registration.md`](registration.md) at commit `94485428d11a51d6e5076c14953d1dac751eaea2`
(SHA-256 `3cd337f8f331b74a979ecd87ba725c32ed28b80f0a4fefc0dd9c64ee64463fb6`), before any new arm,
census or timing.

## Pins

- Base `origin/master` `b0f25f8c543cd4aae4b435812d11d9f49e2ecf2c`. Draws on `#2561`
  (`bwt-direct-return-boundaries` at `cf60e0e9`), `#2568` (`depth-one-routing-acquisition` at
  `e96ff91b`) and `#2519` (`derived-column-rle-constructor`, whose crate this one copies).
- Copied modules, byte-identical to `derived-column-rle-constructor/src/` at `b0f25f8c` except where
  noted: `census.rs` `2dd2b635…`, `endpoint_ind.rs` `8cc17e78…`, `endpoint_v4b.rs` `cb1f9de2…`,
  `endpoint_v4c.rs` `36df6cd2…`, `open_core.rs` `92a27156…`, `rle.rs` `4f430246…`;
  `constructors.rs` (`9e650b81…` plus one scratch field) and `main.rs` (`53347ec8…` plus the new
  arms and commands) are extended, not altered in any existing arm. New: `wavefront.rs`,
  `factored.rs`.
- Corpus `wikidata.bz2` rebuilt from `origin/bench-data` windows with `#2561`'s lbzip2-free builder,
  SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (431 blocks, 233
  admitted, held-out = last 116, `104,398,845` B).
- Development container: 4-vCPU KVM, Intel Xeon @ 2.30 GHz, 2 MiB L2/core, `rustc 1.99.1`.
  **Container timing is diagnostic only (registration); the verdict comes from the i9.**

## 1. Exactness (registration gate) — PASS

`exactwf` (commit `c497d9a8`): `wf0`, `wf1` and the diagnostic `wf1b` are byte-identical to
`mibz2::bwt::walk` and their run-coded column equals `v4e`'s (`off_run`, block bases, every band's
delta and word bytes, primary-row rule and `s1`/`s2`/self bytes) on:

- 15/15 routing fixtures (all three primary-row cases, periodic, multi-cycle);
- 14/14 crate synthetic suite;
- guard corpora with decline decisions identical to `v4d` (`guard_runs` 8 declined,
  `guard_text` 8 exact, `guard_random` 8 declined);
- 233/233 primary Wikidata blocks (`1,489,653` bands).

## 2. Count census, 116 held-out blocks (`data/census_wf.tsv`)

| quantity | total | note |
|---|---:|---|
| seeds `r - 1` | 7,508,577 | |
| step-0 hits | 46,468 | `= #2561` |
| deaths | 6,767,294 | `= #2561` non-hit total |
| pair moves | 13,561,070 | `= #2561` exactly |
| `B_wave` distinct `(step, F-band)` among moves | 1,767,332 | `= #2561` exactly |
| lookups paid by grouped batching (`wf1b`) | 4,745,149 | 1.62M step-0 movers + 3.13M group activations |
| hits = `L_D` boundaries | 741,283 | `r_D = 741,399` runs |
| spelling `LF` steps, `wf0` (full words) | 34,522,200 | `= #2561` `C_word` |
| spelling `LF` steps, `wf1` (fused tails) | 24,333,697 | `0.705x` |
| letters copied from the previous word, `wf1` | 10,188,503 | |
| seeds straddling `I`'s edge (full-walk fallback) | 0 | |
| `σ_D` (dictionary words) | 422,571 | `=` derived-column-routing |
| pieces after `write_rle` | 741,399 | `= r_D` |

The fused residual here is `24.33M` against `#2561`'s estimated `23.59M`: `#2561` subtracted every
hitting seed's step count, while a run's copy is bounded by the shared prefix actually travelled
by the pair that hit its own start.

## 3. Factored and multi-context pricing (registered rule) — factored arm NOT timed

`factoredwf` (`data/factored_wf.tsv`), `C = I(w[0])`, contexts = top trigrams of `C` by size.
Stage-2 hits equal the direct wavefront's hits on all 16 contexts of all 116 blocks.

| quantity | total |
|---|---:|
| seed tests `r - 1` | 7,508,577 |
| moves `L -> C` | 3,659,654 |
| `r(L_C)` | 925,000 (`= #2568`) |
| `B_C` (`LF` steps building `rho_C`'s band shifts) | 20,088,745 |

| `K` | `DK` direct | `FK` factored | `FK / DK` | rule `<= 0.90` |
|---:|---:|---:|---:|---|
| 1 | 21,069,647 | 33,246,495 | 1.5779 | does not pay |
| 2 | 43,844,816 | 35,174,745 | 0.8023 | pays |
| 4 | 132,110,096 | 46,363,107 | 0.3509 | pays |
| 8 | 326,898,404 | 70,564,957 | 0.2159 | pays |
| 16 | 886,243,120 | 145,837,755 | 0.1646 | pays |

Charging the construction of `rho_C` that `#2568`'s counts omitted reverses the single-context
result: `B_C` alone (`20.09M`) nearly equals the whole direct acquisition (`21.07M`). Factoring is a
multi-context mechanism (`K* = 2`), not a single-target one. Per the registration, `wf2_factored`
is not implemented or timed; multi-context is count-only (no `K >= 2` consumer exists here).

## 4. Implementation iterations (container, diagnostic)

Phase split from `phasewf` (ms, sums over the 116 blocks, one core, warm; same container):

| step | change | `rank` | `wave` | `walk` | `asm` | `wf1 C+E` |
|---|---|---:|---:|---:|---:|---:|
| A | per-run sequential `LF` spelling (one walk at a time) | 35 | 85 | 342 (walk + intern) | — | 497–513 |
| B | tails walked in 8 interleaved lanes; words assembled after | 33 | 82 | 138 | 35 | 338 |
| C | one 64-byte line per 64 rows (bits, base, 13 inline entries) | 65 | 91 | 200 | 33 | 440 (reverted) |
| D | split `bits`/`base` arrays, 4-byte run entries | 46 | 77 | 133 | 31 | 338 |
| E | step 0 inline over sorted seeds, one-pass rank build, chunked reversal | 31 | 68 | 118 | 34 | 300–307 |
| F | M1 grouped batching (`wf1b`) | 34 | 97 | 117 | 31 | 330 |

- Lanes 4/8/16 differ by noise (B): with all tables in L2 the walk is instruction-bound, not
  miss-bound, on this container.
- C lost: mostly empty inline slots grow the tables to ~1.8 MiB per block, past the 2 MiB L2 once
  both sides are live.
- F lost here: groups average ~4 members per band, so the band-change branch mispredicts often,
  and the per-member lookups it replaces are L2 hits. It is kept as the ungated diagnostic arm
  `wf1b_fused_batched_diag` (declared below) because the i9's 256 KiB L2 makes lookups dearer.

Same-run `benchwf` at E (5 repeats, warm / evict64, `C + E` ms; control spreads 1.016 / 1.065):
`ctrl_open_fwd_4lane` 117.7 / 116.4, `v4d` 300.3 / 296.5, `v4e` 298.9 / 281.6, `wf0` 314.8 /
312.6, `wf1` 290.2 / 284.9 (`2.47x` / `2.45x` Open). Peak scratch `6,340 KiB/blk` (`wf`, lane
buffers hold every tail) vs `2,440` (`v4d`).

## 5. Addendum before the workstation run: diagnostic arm

`wf1b_fused_batched_diag` = `wf1` with levels `>= 1` processed as sorted groups sharing one
`F`-band lookup (the `#2561` M1 activation form). It is exact (section 1), it is reported, and it
does not enter G1/G2 or the verdict, which remain on `wf1` as registered.

## 6. Frozen implementation and the decisive recipe

- Final kernel change (G): the lane loop runs with every lane live until the run list is exhausted
  (no dead-lane test), then drains; lane buffers are reserved up front. Exact (section 1 rerun);
  container phase split within noise of E (walk 111–118 ms).
- Recipe `bench-wavefront-column` (`.just/wavefront-column.just` -> `run.sh` -> `physical.py`):
  i9-10900K check, baseline codegen check, corpus SHA-256, baseline and `-C target-cpu=native`
  builds (`--locked`, binary SHA-256 recorded), `exactwf` on both builds as a hard gate (15/15
  fixtures and 233/233 Wikidata or the run is `INVALID`), then `benchwf` pinned to CPU 2, 7
  rotated repeats, `WARM` and `EVICT64`, guard on with fallback to Open. `physical.py` scores the
  registered G1/G2 per cell and writes `summary.txt`, `summary.json` and the outcome line;
  `physical.py --score DIR` rescores a bundle. 20-minute cap, `expect=10m`.
- Container dry run of the full scorer (diagnostic; `physical.py --score` over container TSVs,
  7 repeats, CPU 1), median `C + E` ms:

  | cell | spread | `ctrl4` | `v4d` | `wf1` | `wf1/v4d` (paired) | `wf1/ctrl4` | `wf0/v4d` | `wf1b/v4d` |
  |---|---:|---:|---:|---:|---:|---:|---:|---:|
  | baseline WARM | 1.374 VOID | 120.4 | 315.4 | 287.8 | 0.912 (6/7) | 2.389 | 1.021 | 1.010 |
  | baseline EVICT64 | 1.038 | 117.3 | 290.5 | 268.0 | 0.923 (7/7) | 2.284 | 1.019 | 1.051 |
  | native WARM | 1.023 | 120.2 | 321.3 | 244.4 | 0.761 (7/7) | 2.033 | 0.823 | 0.952 |
  | native EVICT64 | 1.226 | 120.4 | 320.8 | 241.6 | 0.753 (7/7) | 2.007 | 0.822 | 0.930 |

  The scorer would read `SCOPED` here (G1 in 3/3 valid cells, G2 fails by ~2x). Native codegen
  helps `wf` (popcount/`tzcnt` in the rank and lane kernels) and not `v4d`.

## 7. Ready pin and handoff (no physical data yet)

- **Exact-head CI** is green at `b10d680b9717a4b3029be413817c7bc9f890c7c1`
  (`coord.py checks`: `success`).
- **Independent exact-head review** came from the holder of the sibling investigation
  `permutation-constructor-golf--derived-column-wavefront-constructor` (#2578), which implemented
  the same question separately: https://github.com/lmmx/mibz2/pull/2576#issuecomment-7462113293
  - Verdict: sound to queue, no blocking findings.
  - Its census replicates this one within seeding differences: moves 13,561,102 vs 13,561,070,
    and fused spelling 24,333,706 vs 24,333,697.
  - Its two-ended fusion walks 23,573,168 steps.
  - The reciprocal review of #2578 is review 6212252601.
- **Ready signal:** `run-signal.yml` was dispatched for `ready/bench-wavefront-column` at the pin.
- **Queue row not yet merged.** It is prepared (one line, `bench/test_workstation_queue.py`
  passes), but pushing the queue-only branch was refused by this session's permission policy.
  - Text of the row:
    `bench-wavefront-column  research/wavefront-factored-column-constructor  expect=10m  <description>`.
  - Until the row is on master, the workstation queue will not run the recipe.
  - The alternative needs no queue row: `just submit bench-wavefront-column` at the tag.
- **Readback continuation:**
  `permutation-constructor-golf--wavefront-factored-column-constructor--read-physical`, pinned to
  `evidence:bench-wavefront-column@b10d680b9717a4b3029be413817c7bc9f890c7c1`.

## 8. Attempt 1 at `b10d680b`: harness crash before data, and its repair

- **Queued** by #2634 (merged `02eb5815`) after the investigation was re-acquired from its expired
  hold. The runner started it at 00:42:48Z on 7 December and it ended at 00:43:18Z with exit 1.
- **Bundle:** `evidence` commit `172fdfb80034af58b65b3bf08e0b255b1f7cc6f0`,
  `wavefront-column-runs/run-20261207T004252Z.tar.gz`, SHA-256
  `953ef289a94ea4e5b2ddc8fdc268c4a3da126d8a02d26c0dbb633f65f10a7da9` (verified). Outcome
  `INCOMPLETE (exit 1)`.
- **Cause:** `physical.py` passes `results/corpus` to `bench/text_knee.materialize_wikidata` without
  creating it. That function creates the directory only on its fetch path. On the i9,
  `corpora/wikidata.bz2` is present, so it went straight to writing the x4 wall input and raised
  `FileNotFoundError`. Every other caller creates the directory first. The container development
  runs never took this path.
- **Nothing was measured.** The crash came after the machine check and the `windows` build, before
  the corpus hash, the binary builds, the exactness gate and any timing. No arm ran, so there is no
  cell to judge and nothing to discard.
- **Repair:** one line, `(res / "corpus").mkdir()` before the call. Registration, arms, repeats,
  regimes, validity rule, G1/G2 and the verdict mapping are unchanged. The registered allowance of
  one attempt plus one retry concerns valid cells from a run that measured. This attempt measured
  nothing, so the repaired recipe runs as the registered attempt and keeps the registered retry.
- **Dry run of the repaired harness** on this container takes the i9's code path: base corpus
  pre-placed in `corpora/`, and only `check_machine` and `check_baseline_env` stubbed. Result below.
  - The dry run completed end to end on the 4-vCPU container: corpus SHA-256, both builds,
    exactness `exact=233 declined=0` on baseline and native, all four `benchwf` cells and
    `score()`.
  - Its timings are diagnostic only and decide nothing. Scorer output: SCOPED with 2/4 valid
    cells; `wf1/v4d` 0.87 baseline WARM and 0.79 native EVICT64, 7/7 paired; `wf1/Open` 2.0–2.4.
  - The decisive verdict remains the i9's, at the new ready pin (this commit).

## 9. Decisive i9 run at `f5678994`: STOP

- **Attempt** `bench-wavefront-column/20261207T015321Z-f5678994e2b7`, 01:53:21–01:55:24Z on 7 December,
  exit 0. Bundle on `evidence` `47804f7d25a1e20ed1a59b0a714e87a4d358d0f1`,
  `wavefront-column-runs/run-20261207T015325Z.tar.gz`, SHA-256
  `66e216097cd933bb12326dbf703e5adce64e14e58627d798af480c4c7abfbc77`; the digest was verified.
- **Machine and inputs:** i9-10900K from the bundle's `lscpu.txt`; rustc 1.99.1; corpus SHA-256
  `82f65ace…c29915`; pin and registration in `commits.txt` (`f5678994`, `94485428`).
- **Exactness on the i9, both builds:** 15/15 routing, 14/14 synthetic, guard declines as `v4d`,
  and 233/233 Wikidata blocks (`wf0`, `wf1`, `wf1b` against `walk` and `v4e`).
- **Rescore:** `physical.py --score` at the pin, rerun from the raw TSVs after deleting the
  bundle's outcome and summary, reproduces `outcome.txt` and `summary.json` byte for byte.
- **Verdict under the frozen rule: STOP.** All 4 cells are valid (control spread ≤ 1.0028), so
  the registered retry does not apply. G1 fails in both baseline cells.

| cell | Open C+E | v4d | wf1 | wf1/v4d | paired lower | wf1/Open |
|---|---:|---:|---:|---:|---:|---:|
| baseline WARM | 111.93 | 247.65 | 283.29 | 1.144 | 0/7 | 2.53 |
| baseline EVICT64 | 112.06 | 247.72 | 283.15 | 1.143 | 0/7 | 2.53 |
| native WARM | 112.86 | 241.83 | 234.67 | 0.970 | 7/7 | 2.08 |
| native EVICT64 | 112.88 | 241.66 | 234.66 | 0.971 | 7/7 | 2.08 |

- **Phases (WARM, ms, baseline / native).**

| arm | disc | tables | prop |
|---|---|---|---|
| `wf1` | 24.1 / 24.1 | 31.6 / 30.9 | 214.2 / 166.5 |
| `v4d` | 24.1 / 24.1 | 51.2 / 48.9 | 161.0 / 157.6 |

  - In `wf1`, `prop` is the wavefront plus fused spelling; in `v4d` it is band elimination plus
    interning.
  - Emission `E`: `wf1` 13.2, `v4d` 11.1–11.5.
  - Peak scratch: `wf1` 6,867 KiB against `v4d`'s 2,440 KiB.
- **Diagnostics** (reported, not gated; ratios to `v4d`, baseline / native):
  - `wf0` (unfused spelling): 1.29 / 1.07.
  - `wf1b` (M1 grouped batching): 1.22 / 1.09. Batching loses on the i9 too.
  - `v4e`: 1.01 / 1.02.

### What it means

- **Run-space tables pay; the wavefront does not.** The run-space rank tables save about 18–20 ms
  over `v4d`'s tables. The wavefront plus spelling costs more than `v4d`'s elimination plus
  interning: about 9 ms more with native codegen, about 53 ms more on baseline x86-64.
- **Native codegen nets a small win; baseline loses.** Native carries `wf1` to a small,
  consistent win over `v4d` (0.97, 7/7). Baseline lacks `POPCNT` in the rank lookups, which
  accounts for the gap between the builds, so `wf1` loses there.
- **G1 needs every valid cell,** so the frozen verdict is STOP, not SCOPED.
- **Against the sibling.** Fused prefix copying (`wf1` against `wf0`: -36 ms baseline, -23 ms
  native) is what moved this constructor from the sibling's 1.15–1.38× `v4d`
  (`derived-column-wavefront-constructor`) to 0.97–1.14×. Nothing on this route approaches
  Open: construction alone (221 ms native) is about twice Open's entire C+E (113 ms).
- **Container timings misled.** The container dry runs (§6, §8) read SCOPED with `wf1/v4d`
  0.71–0.92. On the i9, `v4d` is far cheaper relative to the rest (248 against about 340 ms on
  the container), consistent with its elimination being latency-bound rather than
  cache-capacity-bound.
- **What is left on this route.** The rank-lookup cost is the residual lever for any successor:
  popcount-free rank (for example cumulative counts per 64-row word with an inline in-word
  table) would remove the baseline penalty. It cannot reach G2 on its own. A successor would
  need to remove spelling, about 24M LF steps, not make it cheaper.

The raw i9 files are in `data/i9/`, with digests in `data/i9.SHA256SUMS`. The queue row and the
dead-ends row land in a follow-up records PR.
