# Investigation Log: Selective Partial Contraction with Open-Run-Skipping Fallback

- **Investigation:** `decoder-composition--selective-open-fallback` (session `18a2b434a6d8`)
- **Base commit (`origin/master`):** `8e6670c337c4bd88c63456f34ef9d6624dea399a`
- **Frozen pre-data registration:** `0e23a5049023b28ec8a56db8749a5e93ae922b61` (`registration.md`, SHA-256 `51f69f4693fb0a081701b1afa30a57dc5958db94f27cb9ec5efecda41d38aaa5`)
- **Frozen confirmation implementation:** `e7711e49d9f4e8b64a0b9d44d1e4993c0d8dee3c` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 1/1 PASS)
- **Frozen binaries (`data/binaries.sha256`):**
  - `sof-baseline`: `f01fa219dafcc0b3f72f16e88d36a7b9e30a1677100eddacaaba5bf1f7e61aca`
  - `sof-jcc` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`): `3254bbae733425f22760d7d821f596ec88fc9aeb5844eaa8c001dd7507ce7ca9`
  - `sof-native` (`-C target-cpu=native`): `62ccaeca3c7a0621cc4b530354d5a570ca186e30d247bc7c58bc486022889872`
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2/BMI2, 32 KiB L1d / 256 KiB L2 / 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned CPU 0 (`taskset -c 0`), thread CPU time (`/proc/thread-self/schedstat` field 0) + monotonic wall side-by-side (`data/environment.txt`).
- **Effort consumed:** ~`95 min` cumulative wall (including ~`45 min` shared-VM benchmark runtime under concurrent-peer loadavg `4.5–9.9`), zero root `src/`, `Cargo.*`, queue, or `catalog.json` edits.

---

## Stage 0 — Exact Contract Proofs, Malformed-Stream Parity, and Structural Census

- **Barrier-Safe Open-Embedded Hybrid Product (`OpenHybridContract`, `data/stage0_verify.log`):** **PASS (`0` failures).**
  - Exhaustive finite bijections ($m = 1..7$): `5,913` bijections, `80,638` single-cursor + multi-lane checks (`0` failures);
  - Random multi-cycle/periodic bijections ($m \in [8, 128]$, 16 anchors): `1,000` bijections, `2,000` checks (`0` failures);
  - Explicit invalid-contract rejections: `5/5` PASS (`BarrierCrossed`, `TargetMismatch`, `WordMismatch`, `ShortcutStepsTooSmall`, `NotABijection`);
  - Malformed/corrupt bzip2 stream parity vs `mibz2::decode`: `10/10` exact `ErrorKind` matches (`empty`, `bad_magic`, `bad_level_0`, `truncated_header`, `truncated_mid_block`, `truncated_before_eos`, `bad_block_crc`, `bad_stream_crc`, `randomised_block`, `trailing_garbage`);
  - Real-corpus exactness: `233/233` Wikidata Open blocks (`117` train / `116` held-out) + `23/23` guard blocks (`guard_text`, `guard_runs`, `guard_random`, `guard_records`), `0` byte or CRC mismatches across every arm.

### Structural Census A — Q1 `UnifiedTop3OpenHybrid` (`data/stage0_q1_census.tsv`, 116 held-out Wikidata blocks, `104,398,845` B)

| $\tau$ | trie steps | `m_plus` | `short_hits` | `open_fb_v` | total visits (`vs 13.53M open`) | coverage $\phi$ | `u1_sc` B | size MB (`B/B`) |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `1` | `14,945,222` | `16,215,756` | `2,830,408` | `50,748` | `2,881,156` (`0.213x`) | `99.91%` | `17,660,254` | `98.08` (`0.94`) |
| `2` | `2,915,456` | `16,163,570` | `2,490,379` | **`8,675,231`** | **`11,165,610` (`0.825x`)** | `82.99%` | `5,046` | `72.36` (`0.69`) |
| `4` | `1,637,998` | `16,145,873` | `2,418,961` | `9,810,177` | `12,229,138` (`0.904x`) | `78.79%` | `0` | `69.97` (`0.67`) |
| `8` | `1,014,080` | `16,114,963` | `2,335,695` | `10,955,405` | `13,291,100` (`0.982x`) | `74.26%` | `0` | `68.74` (`0.66`) |
| `16` | `483,194` | `16,049,882` | `2,165,290` | `13,069,415` | `15,234,705` (`1.126x`) | `65.68%` | `0` | `67.46` (`0.65`) |

**Correlated-repetition finding (falsifying `#2257` Next Question #2's `~2.3 M` extrapolation):** `#2257` extrapolated `17.72 M / 7.7 ≈ 2.3 M` Open fallback visits by applying the whole-block `7.7 B/visit` Open average to the `17.01%` pruned singleton bytes. In reality, those skipped singleton bytes are the exact non-repeated identifiers and literals that fall in thin $L$-runs, so OpenCells fallback averages only **`2.05 B/visit`** (`17.76 MB / 8.68 M` visits), generating **`8.68 M`** fallback visits (`64.1%` of all unmodified OpenCells visits!) and shrinking total visits by only **`17.5%`** (`0.825x`) at $\tau = 2$. At $\tau = 16$, keeping `A` in `R_plus` splits thick strips enough to raise total visits to **`1.126x`** unmodified `OpenCells`.

### Structural Census B — Direct `pi_open` Retained-Row Graph (117 train / 116 held-out Wikidata Open blocks)

- Held-out `116` blocks: `m = 13,525,480` retained rows (`avg 116,599/blk`), `429,370` bands (`avg 3,701/blk`), only **`1,104` original words/blk**, leaving **`13,656` free `u32` code slots/blk** inside existing `edges[0..m]` (`0` extra `edges` bytes).
- **Exact stride-+1 affine runs** (`same code && next[u+1] == next[u] + 1`): `60.93%` (`w >= 2`), `43.23%` (`w >= 4`), `28.28%` (`w >= 8`).
- **Same-code bands (`OpenCore.bands`):** `98.76%` (`span >= 4`), `89.69%` (`span >= 16`), `57.68%` (`span >= 64`).
- **2-step `(code(u), code(next(u)))` pair reuse:** `99.05%` (`t >= 2`), **`96.99%`** (`t >= 4`), **`92.95%`** (`t >= 8`), `84.28%` (`t >= 16`); **`85.29%`** short (`len(c1) <= 4 B`, `t >= 4`). Band-local (`0` global hash table): `96.08%` (`t >= 4`), `90.37%` (`t >= 8`). Train (`117` blocks) matches held-out within `< 3.5%` on every metric.

---

## Stage 1 (Q1) — Prebuilt Consumer Confirmation (`116` held-out blocks, `n = 11`)

Data: `data/baseline_q1_summary.tsv`, `data/native_q1_summary.tsv` (thread CPU median ms, ratio vs `ctrl_open_4lane`).

| arm | size MB | visits (`vs ctrl`) | `base WARM` | `base COLD` | `nat WARM`† | `nat COLD` |
|---|---:|---:|---:|---:|---:|---:|
| `ctrl_open_4lane` | `61.53` | `13,525,480` (`1.000x`) | `181.40` (`1.000x`) | `183.38` (`1.000x`) | `178.05` (`1.000x`)† | `178.16` (`1.000x`) |
| `sel_top3_open_t2` | `72.36` | `11,165,610` (`0.825x`) | `219.05` (`1.208x`)† | `214.93` (**`1.172x`**) | `215.93` (`1.213x`)† | `215.07` (`1.207x`)† |
| `sel_top3_open_t4` | `69.97` | `12,229,138` (`0.904x`) | `220.55` (`1.216x`)† | `223.65` (**`1.220x`**) | `219.35` (`1.232x`)† | `221.92` (`1.246x`)† |
| `sel_top3_open_t8` | `68.74` | `13,291,100` (`0.982x`) | `228.11` (**`1.258x`**) | `232.33` (**`1.267x`**) | `228.89` (`1.286x`)† | `225.23` (`1.264x`)† |
| `pi_open_v2c_16b` | `69.61` | **`8,693,897` (`0.643x`)** | **`163.40` (`0.901x`, DISJOINT)** | **`159.38` (`0.869x`)** | `160.14` (`0.899x`)† | **`159.01` (`0.892x`)** |

*† Marks cells where one concurrent-VM scheduler spike pushed `cpu_spread > 1.25` (`1.26–1.60`); pre-freeze `baseline` Run 1 had `4/4` `VALID` `sel_top3_open_t{2,4,8}` at `1.175x–1.284x` `DISJOINT_SLOWER`.*

**Frozen Q1 Verdict — SCOPED OBSTRUCTION (both families miss `<= 0.70x`):**
1. **`sel_top3_open_t{2,4,8}` (`#2257` Next Question #2):** Decisively obstructed (`1.172x–1.286x` **slower** than `ctrl_open_4lane` across `4/4` cells). Correlated repetition (`2.05 B/visit` on the `17%` singleton tail) leaves `11.17M` visits, while `+10.8 MB` `m_plus` growth and `LONG`-word spills (`> 16 B` routing through `spill_word_to_slab`) overwhelm the `-17.5%` visit cut.
2. **`pi_open_v2c_16b` (direct `pi_open` contraction, strictly `<= 16 B` inline, zero extra `edges` bytes):** Consistently beats `ctrl_open_4lane` by **`-9.9%` to `-13.1%`** (`0.869x–0.901x`, `DISJOINT_FASTER` in `base WARM`, cutting visits `-35.7%` to `8.69M`), confirming that staying on `OpenCells`'s native `m`-row graph and `inline16` fast path avoids both correlated-singleton bloat and `LONG` spills. However, `-35.7%` visits only yields `-10%..-13%` prebuilt `E` (`~18–24 ms`) because `+8.1 MB` added `inline16` entries spill L1d (`32 KiB`) and fixed 4-lane chunk-permute + tail-splice work stays constant — missing the frozen `<= 0.70x` Q1 bar and leaving at most **`~18–24 ms`** of online construction headroom!

---

## Stage 2 (Q2) — Paid Online End-to-End Composition (`C + K + E + Rle1 + CRC32`)

### Iterative Development on `train` (`117` blocks, `data/baseline_q2_train_*.tsv`)
1. **`v1_band_2pass`** (2-pass band-local counting + patching, `min_band=8, tau=4, len1<=8, joined<=16`): exact (`117/117`), cuts steps `13.04M -> 8.12M` (`0.623x`), `K = 198.5–246.2 ms`, total `468.8–476.4 ms` (`1.61x–1.76x` vs `ctrl_prod_open` `270–296 ms`). Diagnosed two causes: Pass 1 + Pass 2 loaded `edges[v]` twice, and `+2,083` words/block spilled `inline16` past Haswell's `32 KiB` L1d.
2. **`v2_1pass_16b` & `v2c_chained_16b`** (1-pass zero-`U_1` `seen_once` with 1-slot delayed patch, single load of `edges[v]`): exact (`117/117`), cut `K` from `246 ms` to `116.8–133.3 ms` (`v2_1pass_16b` total `416–425 ms`, `-53 ms` faster than `v1`), while `v2c` chaining bloated `seen_*` tables to `256 KiB` (spilling L2, `K = 240.7 ms`).
3. **`v3_affine_16b` / `v3c_affine_ch`** (stride-+1 exact affine runs only, `w >= 2`): exact (`117/117`), `K = 181.8 ms`, contracted only `4.49M` edges (`steps = 9.72M`), slower than `v2_1pass_16b` (`466–488 ms`) because run detection still scanned `edges` and paid branchy per-run overhead.
4. **`v5a_compact_l1d` / `v5b_compact_hot` / `v5c_compact_all`** (constructive rescue of `v2`: eliminated `14 KiB` `bar_flags` by reusing anchor `TAG` bit 31 directly, shrank hot `ep_nc` table to `4.4 KiB` L1d-resident `u32` indexed by `c2 < orig_words`, 4-way unrolled independent `edges[v]` MLP loads, and capped added dictionary words to `512–1024` / `+25–37 KiB` peak extra): exact (`117/117`), cut `v5b_compact_hot` to `400.5–401.0 ms` (`1.353x–1.367x` vs `ctrl_prod_open`, best of all paid variants), yet still **`+105 ms`** slower than `ctrl_prod_open`!

### Frozen Held-Out Confirmation (`116` held-out blocks, `n = 11`, `6/6` `{baseline, jcc, native} × {WARM, COLD_64M}` cells)

Data: `data/{baseline,jcc,native}_q2_heldout_{phases,summary,raw}.tsv`. Every arm `0` mismatches on `116/116` blocks (BWT + RLE1 + CRC32).

| arm | extra KiB | steps (`vs mirror`) | `base WARM` (`vs prod`) | `base COLD` (`vs prod`) | `jcc WARM` (`vs prod`) | `jcc COLD` (`vs prod`) | `nat WARM` (`vs prod`) | `nat COLD` (`vs prod`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_prod_open` | `0.0` | — | `321.92` (`1.000x`) | `323.49` (`1.000x`) | `279.01` (`1.000x`) | `274.72` (`1.000x`) | `296.85` (`1.000x`) | `303.47` (`1.000x`) |
| `ctrl_mirror_open` | `0.0` | `13.53M` (`1.000x`) | `338.91` (`1.053x`) | `351.91` (`1.088x`) | `297.51` (`1.066x`) | `291.73` (`1.062x`) | `331.06` (`1.115x`) | `331.02` (`1.091x`) |
| `v1_band_2pass` | `126.4` | `8.43M` (`0.623x`) | `512.68` (`1.593x`) | `517.03` (`1.598x`) | `435.54` (`1.561x`)† | `432.41` (`1.574x`) | `471.94` (`1.590x`) | `482.56` (`1.590x`) |
| `v2_1pass_16b` | `143.6` | `8.37M` (`0.619x`) | `454.32` (`1.411x`) | `456.64` (`1.412x`) | `387.40` (`1.388x`) | `383.70` (`1.397x`) | `449.68` (`1.515x`) | `446.22` (`1.470x`) |
| `v5a_compact_l1d` | `37.1` | `10.27M` (`0.759x`) | `444.84` (`1.382x`) | `438.07` (`1.354x`) | `380.71` (`1.364x`) | `378.84` (`1.379x`) | `429.38` (`1.446x`) | `432.30` (`1.425x`) |
| `v5b_compact_hot` | **`28.6`** | `11.35M` (`0.839x`) | **`429.00` (`1.333x`)** | **`426.61` (`1.319x`)** | **`359.69` (`1.289x`)** | **`361.11` (`1.314x`)** | **`410.95` (`1.384x`)** | **`419.02` (`1.381x`)** |
| `v5c_compact_all` | `88.1` | `8.34M` (`0.617x`) | `458.11` (`1.423x`) | `461.38` (`1.426x`) | `397.85` (`1.426x`) | `396.06` (`1.442x`) | `440.15` (`1.483x`) | `450.53` (`1.485x`) |

*All `35/36` candidate cells `VALID` (`cpu_spread = 1.052–1.233`) and `100%` `DISJOINT_SLOWER` vs `ctrl_prod_open` (`jcc WARM v1_band_2pass` had one scheduler spike `sp=1.427` while still `DISJOINT_SLOWER`).*

### Guard Corpora (`data/{baseline,native}_guards_summary.tsv`, `n = 11`)
- **Exactness:** `100%` byte- and CRC-exact across all 4 guard corpora (`guard_text` 7 blks / 0 open, `guard_runs` 1 blk / 1 open, `guard_random` 5 blks / 0 open, `guard_records` 10 blks / 10 open) on both `baseline` and `native`.
- **Non-Open bypass (`guard_text`, `guard_random`):** `v5a`/`v5b` bypass contraction cleanly (`0.997x–1.005x` vs `ctrl_prod_open` native; `guard_runs` `0.993x–1.007x`). On Open-admitted `guard_records`, `v5a`/`v5b` show the same post-wire contraction tax (`1.28x–1.39x`). (Individual tiny `< 36 ms` guard cells hit Linux's `4 ms` `schedstat` tick quantum -> `sp > 1.25` except `native guard_random` `VALID 1.005x`.)

---

## Frozen Q2 Verdict — SCOPED OBSTRUCTION (2.3:1 Post-Wire Load-Conservation Law)

Every tested post-wire edge-level selective contractor (`V1`–`V5c`) fails the frozen `<= 0.95x ctrl_prod_open` paid gate across all `6/6` `{baseline, jcc, native} × {WARM, COLD_64M}` cells (best: `v5b_compact_hot` at `1.289x–1.384x` `DISJOINT_SLOWER`, `1.209x–1.266x` vs `ctrl_mirror_open`), while meeting the `<= +64 KiB/blk` memory bound (`+28.6 KiB` / `+37.1 KiB` for `v5b`/`v5a`).

**Root cause (exact cost conservation):**
1. **`ctrl_mirror_open` 4-lane emission costs only `~11–12 ns/visit`** (`~150 ms / 13.53 M` visits), and even prebuilt `pi_open_v2c_16b` (`-35.7%` visits) saves only **`~18–24 ms`** (`0.869x–0.901x`) because `inline16` growth + fixed chunk-permute/tail-splice overhead attenuate the visit cut.
2. **Any post-wire edge contractor that reads `edges[v]` per retained row `u` pays `~1.8–2.3` `edges[v]` L2/L3 loads per actually-saved walk step** (e.g., `v2_1pass_16b` contracts `7.47 M` edges to save `5.15 M` walk steps because `~31%` of contracted edges are skipped over by contracted predecessors), costing `K = 68.6–211.6 ms` to save `15–55 ms` in `E`.
3. **Scope boundary & next legitimate lever:** This obstruction applies specifically to **(a)** `top_3gram` selective contraction with `OpenCells` fallback (correlated-repetition `2.05 B/visit` singleton tail) and **(b)** post-wire per-row edge contraction on `OpenCells::edges[0..m]`. It does **NOT** rule out **(i)** *pre-wire* `O(bands)` interval-exchange elimination (`3,701` bands vs `116,599` rows) that merges high-reuse short bands *before* materialising `edges` (avoiding per-row `edges[v]` loads), or **(ii)** dense-corpus (`Segmented`) online constructors (`unified-tag16-4k-4lane` from `#2257` Q2) where `4n` `T`-walk has `~10x` larger prebuilt headroom (`1.8x–2.4x`) than `OpenCells`.
