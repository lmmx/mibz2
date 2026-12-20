# Post-#3772 Inventory & Forecast Calibration Record (20 December 2026)

Machine-readable table: [`results/calibration-record-2026-12-20.tsv`](results/calibration-record-2026-12-20.tsv).

Parent baseline: **`worker-kernel-stack` (`#3772`, `a65ee40f2`)** — Wikidata ×4 (`838,800,784 B`, 10T unpinned) `101.13 ms` default / `102.13 ms` jcc32 (`#3800` paired control: `102.4245 ms` D / `102.782 ms` J).

## 1. Key Calibration Finding: New vs Recombined Operations

Today's forecasts separate cleanly into two regimes:

- **Recombined operations** (re-porting or stacking already-measured loops with `plan.py`'s overlap correction `COMPOSITION_OVERLAP_ALPHA = 0.1641`) stayed within **~0.01–1.3 percentage points** of physical measurements:
  - `#3772` `worker-kernel-stack`: forecast `101.57 ms` (overlap-adjusted) vs `101.13 ms` i9 (`-0.44 ms` error).
  - `#3786` `A1 retained-ranks` (on `split-flatq`): forecast `0.9629 D / 0.9687 J` vs `0.9629 D / 0.9556 J` i9 (`-0.005 pp` D, `-1.31 pp` J).
  - `#3812` `retained-ranks` (Candidate B on `worker-kernel-stack`): forecast `98.552 D / 98.646 J` (`99.187 / 99.325` conservative) vs `#3822` i9 readback (`jcc32` `100.43` vs `104.21 ms`, `0.9607 [0.949, 0.973]`; `default` x1 1T `0.9787`, x4 10T `1.0097 [0.963, 1.058]` pending `#3824` rerun).
  - `#3823` `P33` prior (`100.055 ms` D / `100.181 ms` J) vs post-timing projection (`100.027 D / 101.408 J`, `-0.028 ms` D / `+1.227 ms` J).
- **New operations** (paper-only forecasts of novel representations, fused stages, or microarchitectural claims) ran **30–150%+ optimistic** — often flipping sign:
  - `#3800` `split-flatq`: forecast `-5.34 ms` vs `-0.894 ms` D / `-1.868 ms` J (`16.7%` / `35.0%` of forecast; L2 residency absent, `runs` 10T `+14.59%`).
  - `#3791` `W1` width queues: paper `-0.771 ms`, VM `0.894x` D / `0.819x` J vs i9 `1.0029x` D / `1.0000x` J (STOP).
  - `#3794` `R1` clean-word certs: kernel forecast `0.9727x` vs VM `1.2584x` D / `1.2147x` J (STOP).
  - `#3815` `L05-R` / `L07-R` / `L14-R`: paper `-6.83%` / `-2.26%` / `-4.10%` vs VM real-data kernels `3.462x` / `1.604x` / `1.249x` D (STOP).
  - `#3817` `B3-fuse` (`mtf-fold`): R3 pre-reg `-8.57%..-4.49%` vs VM `1.1860x` (`+4.31%` wall, STOP).
  - `#3818` `rank/lanes` (`F1–F3`): forecast `+6.19 / +7.85 ms` vs VM `1.300–1.419x` (STOP).
  - `#3813` `Bridge A/I` + `M1–M4`: paper `0.80–0.90x` vs VM `1.113–2.841x` (`M3` VM trap `0.879x` inverted on i9 L1d `167%` misses, STOP).
  - `#3821` `law-aware-mathematics`: `A1`/`A2`/`B1`/`B3`/`C2` pre-reg `0.76–0.88x` vs real-data kernels `1.040–2.166x` (STOP); only `C1_spell8_xmm` (`0.988x D / 0.996x J`) beat `1.0x` in both builds.
  - `#3814` `D5` fused seal+wire: R1 paper `-21%` vs measured `-6.1% D / -4.5% J` (`29% / 21%` realized, still a real KEEP).
  - **Notable new-op exceptions that passed real-data kernels** (all uniform contiguous SIMD removing real instructions, matching `#3815` Law 1):
    - `I1b` (`atlas-magic-avx2`): R1 `0.45x` vs measured `0.386x D / 0.396x J` (**beat forecast**).
    - `D1` (`atlas-elim-bm8`): R1 `0.895x` vs measured `0.910x D / 0.920x J` (matched cleanly).
    - `H2` (`atlas-settle-v6`, Step 3.1 kernel gate): real 22,385-chunk 233-block gate (`209,495,219 B`, `clean=18,993`, `quartet=3,392`, `prefix_reused=3,198`, `11,664,960 B` saved) measured **`0.9687x D (15/15)` / `0.9672x J (13/15)`** (initial run `0.9610x D / 0.9520x J`, `14/15` each) with exact CRC parity and `#3820` AVX2+CLMUL confirmation.

## 2. Step 3.1 Kernel Gates for Paper-Only Candidates (`H2` and `D9`)

Script & archived disassembly: [`../composition-probes/factorial-stack-composition/kernel_gate/run_gates.py`](../composition-probes/factorial-stack-composition/kernel_gate/run_gates.py) (pinned CPU 0, Rust 1.99.1, `default` + `jcc32`, exact parity before timing, `#3820` `objdump -d -C`). Raw results: [`../composition-probes/factorial-stack-composition/kernel_gate/results/kernel_gate_summary.json`](../composition-probes/factorial-stack-composition/kernel_gate/results/kernel_gate_summary.json).

| Candidate | Scope | `default` base -> cand (ratio, wins) | `jcc32` base -> cand (ratio, wins) | Parity / `#3820` | Admission |
|---|---|---:|---:|---|---|
| **`H2` (`atlas-settle-v6`)** | All 22,385 real `spell_settle` chunks (233 Open Wikidata blks, `209,495,219 B`) | `42.3411 -> 41.0879 ms` (**`0.968691`**, 15/15) | `42.6656 -> 41.3893 ms` (**`0.967163`**, 13/15) | Exact CRC; 3,198/3,392 quartet prefixes reused (`11.66 MB` saved); AVX2+CLMUL verified | **ADMIT (`S`)** |
| **`D9` (`atlas-elim-v6c`)** | Classic Narrow construction (`retained-ranks` OFF, 233 Open blks) | `97.5853 -> 90.7018 ms` (**`0.920090`**, 14/15) | `89.2254 -> 84.2966 ms` (**`0.950971`**, 13/15) | 233/233 exact (`acc=9484769`); `#3820` verified | **EXCLUDED** (structurally 0 instructions whenever `R=1`) |

## 3. Equivalence & Subsumption Notes

- **`capRank/tile` (`#3816`, `58dfb8f7e`)** is the e-graph algebraic twin of **`retained-ranks` (`#3812`, `90c711f87`)**. It is subsumed by `R` (`retained-ranks`) and does not receive a separate flag.
- **`#3821` (`law-aware-mathematics`)** merged on `origin/master` as `a4625fcb9`; **`#3823` (`flat-pair-price`)** merged on `origin/master` as `0d000a6a5`.
- **`#3814` (`atlas-hill-climb`)** merged on `origin/master` as `561bcddf3` (`atlas-stack` meta-feature and `bench-atlas-stack-i9` retained intact alongside our individual opt-in flags).
- **`#3826` (`seal-reference-census`, `b216addb3`)**: block-local dictionary code reuse census across 11 worker arms found only **1,139 / 106,866** long requests repeat a reference including suffix (all within 13 bands); even free structural handles miss the 3% gate on both retained and Atlas forecasts -> **STOP** (no flag).
- **`#3825` (`spell-long-fresh-transfer`, `043e951af`)**: pins the 3,532-block distinct Wikidata corpus (2.67 GB decoded) and registers `bench-spell-long-fresh-i9` (fresh-buffer `decode_parallel`, prediction `~0.985`, NO TRANSFER; not yet signalled; separate from the recycled-buffer `par_fused` factorial).
- **Pending i9 readbacks (design NOT yet frozen):** `#3824` (`bench-retained-rank-stack-x4-default-i9`, pin `274223792c2c95458e660e33a7be8a3f9be3497b`) and `#3814` (`bench-atlas-stack-i9`, pin `561bcddf319890fee68233320693b4cee6bdb560`) are queued in `#3827` (`b24bcd6e0`) and signalled via `run-signal.yml` (`ready/` tags verified on `origin`) to run right after the untouched 0.5.34 release runs. The provisional 7-factor factorial design below remains unfrozen until both i9 readbacks land.

## 4. Provisional 7-Factor Resolution-IV Factorial (`2^(7-3)_IV`, 16 Runs; Unfrozen Pending #3824/#3814 i9 Readbacks)

Every admitted candidate met the calibration rule (i9-measured win, real-data kernel win, or near-tie winning/tying in at least one build included as a cheap factor):

| Factor | Cargo Feature | Source | Loop / Stage | Evidence Level | Same-Loop Merge / Interaction |
|---|---|---|---|---|---|
| **`R`** | `retained-ranks` | `#3812` (`90c711f87`) | Pass 1 + `elim_construct` | i9 KEEP (`#3822`) | Shares `induced_out_scratch_flat_fused_narrow` with `F` (`fused_rank_res`) |
| **`B`** | `atlas-elim-bm8` | `#3814` (`d0593bd3e`) | `elimination` | Kernel KEEP (`0.910x D / 0.920x J`) | Merged with `P` as `H33` (`eliminate_narrow_pair33_bm8_avx2`) |
| **`F`** | `atlas-fused-seal-wire` | `#3814` (`d0593bd3e`) | `elim_seal` + `wiring` | Kernel KEEP (`0.939x D / 0.955x J`) | Shares `induced_out_scratch_flat_fused_narrow` with `R`; resolves `P` before seal |
| **`S`** | `atlas-settle-v6` | `#3814` (`d0593bd3e`) + Step 3.1 | `spell_settle` (CRC/RLE1) | Kernel PASS (`0.9687x D` 15/15 / `0.9672x J` 13/15) | Separate loop from `X` inside `out_tail_tour.rs` |
| **`X`** | `spell-xmm8` | `#3821` (`a4625fcb9`) | `spelling` | Kernel near-tie (`0.988x D / 0.996x J`) | Merged into `P6` (`spell_inline_long_xmm8_avx2`) |
| **`P`** | `elim-pair33` | `#3823` (`0d000a6a5`) | `elimination` + `assign_bottom` | Kernel near-tie as `H33` (`0.9985x D`) | `P33` (`B=0`) vs merged `H33` (`B=1`); resolves before `seal`/`seal_fused_avx2` |
| **`M`** | `atlas-magic-avx2` | `#3814` (`d0593bd3e`) | `magic_scan` | Kernel KEEP (`0.386x D / 0.396x J`) | Orthogonal; helps all 6 corpora |

Generator equations (all 16 runs in Yates order, `arm00_BASE` all-OFF, `arm15_RBFSXPM` all-ON):
- Base columns: `1 = R`, `2 = B`, `3 = F`, `4 = S`
- Generators: `5 = X = 1·2·3`, `6 = P = 2·3·4`, `7 = M = 1·3·4`
- Resolution IV: all 7 main effects are clear of all 2-factor interactions; physical same-loop/adjacent interactions (`R×B`, `R×F`, `B×F`, `B×P [H33]`, `F×P`, `S×X`) sit in distinct alias triples.
