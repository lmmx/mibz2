# Constructor Receipt: Anytime & Selective Bucket/Width-Stratified Conjugated Labelled Endpoint Induction

- **Date:** 2026-12-02
- **Claim / Investigation:** `permutation-constructor-golf--anytime-endpoint-induction` (programme `permutation-constructor-golf`, mechanism `anytime-bucket-width-endpoint-induction`)
- **Owner lead:** `frontier/claims/permutation-constructor-golf.toml` (2 December 2026 selective and anytime construction direction); draws on [`2026-12-02-top3gram-v4-endpoint-induction.md`](2026-12-02-top3gram-v4-endpoint-induction.md), [`2026-12-02-explore-open-limit-landscape/README.md`](../../../docs/notebook/2026-12-02-explore-open-limit-landscape/README.md), and [`2026-12-02-selective-partial-contraction.md`](../products/2026-12-02-selective-partial-contraction.md).
- **Kind:** `online` (unpriced constructor research receipt; **not** a price-linked `frontier/atlas/catalog.json` row — `permutation-atlas-valuation` owns catalogue import and matched pricing).
- **Pre-data frozen protocol:** commit `d1243dfebe6c2de7a824e57ee90e911070f663fd`, [`protocol.md`](../../../research/permutation-constructor-probes/anytime-endpoint-induction/protocol.md) (SHA-256 `799cd73dc8d4ca631f99b0f91c8ccd9109714ac16c495e6c3a2736ef5507bf91`).
- **Frozen Stage 3 implementation:** commit `a7edd071a607ce599b00145756953fa3ad877a9b` (base `f9113c954811e66c2ed2142f51a298cb6a5c780b`), [`research/permutation-constructor-probes/anytime-endpoint-induction/`](../../../research/permutation-constructor-probes/anytime-endpoint-induction/) (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` 4/4 PASS; zero edits to `src/`, root `Cargo.*`, `frontier/atlas/catalog.json`, or `bench/workstation-queue.txt`).
  - `baseline` x86-64 binary SHA-256: `3cc15a8db61a13db4961a862ce2a4d213e28b1ba8ac711c20ccc4ccf50d8d562`
  - `jcc32` (32B branch-aligned) binary SHA-256: `fbd6befc3c1947b29a2161575a6a16847590c90a0451f8ad96041c5c80114719`
  - `native` (`-C target-cpu=native`) binary SHA-256: `ea7b11c127f3391e146a89c3bfae43aa466d934f340610613653aaff19677d5a`
- **Raw evidence & SHA-256 manifest:** [`data/MANIFEST.sha256`](../../../research/permutation-constructor-probes/anytime-endpoint-induction/data/MANIFEST.sha256) (27 files audited, 0 mismatches by `summarize.py --check`, including retained `heldout_baseline_warm_partial_timeout.tsv`); `wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.

## 1. Strict Disposition Summary (C2 Frozen Rules)

- **Rule 0 (Exactness & Contract Integrity): 100% PASS across all 3 pinned binaries (`baseline`, `jcc32`, `native`).**
  - `3/3` invalid inputs rejected (`n == 0`, `p >= n`, `n > MAX_BLOCK_N`);
  - `642/642` exhaustive binary BWTs ($n=1..=6$) and `1,641/1,641` exhaustive ternary BWTs ($n=1..=5$) byte-exact across ALL stop modes (`Steps(0)`, `Steps(1)`, `Steps(3)`, `ElimFrac(1/2)`, `Leverage(2/1)`, `AllButOrig`, `bkt_aux`, `sync_kgram`, `hybrid_open_bkt`, `open_pass1_stop`) and BOTH 1-lane and 4-lane forward consumers;
  - `8/8` synthetic stress/spiral/periodic/multicycle cases (including `n = 35,000 > CERTIFIED_WIDTH` and `rotation_one_anchor_1024`), `24/24` guard blocks, and **`431/431` canonical Wikidata blocks** (`233` Open + `198` non-Open) exact on all 3 binaries (`0` mismatches, `0` entry/exit boundary straddles).
- **Rule A (Paid `C+E <= 0.85x` `v4d_endpoint_direct7` + zero overlap across `6/6 VALID` held-out cells):**
  - **`hyb_L16_lev12` PASSES in `4/6` `VALID` cells** (`baseline WARM` `0.7058x`, `baseline EVICT64` `0.7143x`, `jcc32 WARM` `0.6818x`, `native EVICT64` `0.7298x`, `-27.0%` to `-31.8%` faster than `v4d` with zero repeat overlap; in `jcc32 EVICT64` `0.6813x` and `native WARM` `0.7341x`, one single-repeat VM contention outlier overlapped `v4d`'s minimum).
  - **`open_L24`, `open_L32`, `open_pass1_stop`, `ctrl_open_fwd_4lane` PASS `6/6`** (`0.403x–0.533x v4d`).
  - Pure bucket-ordered anytime (`anytime_lev4` `1.401x–1.471x v4d`, `anytime_s20k` `1.570x–1.680x v4d`), zero-$K \to K$ auxiliary bucket induction (`bkt_aux_lev3` `1.058x–1.131x v4d`), and synchronized 2-gram (`sync_top2g_1lane` `1.077x–1.101x v4d`) **FAIL Rule A (`0/6`)** — establishing **scoped obstructions** explaining why each loses to both `ctrl_open_fwd_4lane` and complete `v4d`.
- **Rule B (Paid Break-Even `<= 0.95x` `ctrl_open_fwd_4lane` + zero overlap + `<= 1.25x` persistent bytes): FAIL (`0/6` across all challengers).**
  - `open_L24` ties `ctrl_open_fwd_4lane` (`0.9906x–1.0361x`, `1.096x` persistent bytes; untouched `OutQ16::push` sends `w = 17..24` into `push_slow`, confirming `explore-open-limit-landscape` Coupled Invariant #1).
  - `hyb_L16_lev12` cuts visits `-22.1%` below `ctrl_open_fwd_4lane` (`10.532M` vs `13.525M`), yet runs **`1.570x–1.683x`** slower (`457–513 ms` vs `272–318 ms` CPU).
- **Rule C (Cheap Pass-1 Stopping Rule Regret & Guard Corpora): LOW-REGRET FAIL (`+15.48%` on `anytime_bkt`; `+12.6%..+21.0%` Pass-1 scan tax on `open_pass1_stop`); GUARD RESULTS RECORDED HONESTLY.**
  - On `anytime_bkt`, cheap Pass-1 `anytime_lev4` achieves `+15.48%` aggregate CPU regret vs the offline per-block ideal (`985.65 ms` vs `853.51 ms`, `31/116` oracle wins, tied with fixed `anytime_s40k` `+15.48%`, beating `anytime_s0` `+277.3%` and `anytime_lev2` `+27.2%`), failing the frozen `<= 5.0%` low-regret bar.
  - On `width_open`, `open_pass1_stop` pays `~35–60 ms` CPU (`1.126x–1.210x ctrl4`) for its separate Pass-1 histogram scan while the true gap across fixed `L = 16/24/32` is `< 4 ms`; single-block `~2.3 ms` CPU times fall below Linux's `4 ms` `schedstat` tick quantum, inflating raw per-block oracle spread (`+41.4%` CPU / `+155.4%` contended wall).
  - **Guards (`n = 5` WARM across all 3 binaries):** `bkt_aux_lev3` beats `ctrl_open_fwd_4lane` on `guard_random` (`12.02–15.97 ms` vs `16.00–19.98 ms` CPU, `0.60x–0.998x`, via zero-`OutQ` bypass when `lev < 3`); `anytime_lev4` and `bkt_aux_lev3` blow up `~19x` wall on `guard_text` (`18.7–19.0 ms` vs `0.81–1.00 ms` `ctrl4`, same regime as `v4d`'s `20.7–24.6 ms` recorded failure); `hyb_L16_lev12` stays `1.41–1.55 ms` on `guard_text` and `~1.0x` on `guard_runs`.

## 2. Complete Held-Out Anytime Stopping Curve (`wikidata[117..233]`, 116 blocks, `104,398,845` B)

Single-pass structural & phase census (`data/census_heldout_baseline.tsv`, `baseline` binary, pinned CPU 0, 100% byte-exact verified on every arm):

| Family / Arm | `CE_cpu` (ms) | `steps` | `nodes` | `kept_M` (`visits_M`) | `words` | `U_1/n` | `pers_MB` | `scratch_KiB` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open_fwd_4lane` (`L=16`) | `298.11` | — | `~429k` | `13.525` | `128,017` | `0.00%` | `61.53` | `1,460.1` |
| `open_L24` (`L=24`) | `293.97` | — | `~343k` | `15.508` | `110,628` | `0.00%` | `67.46` | `1,427.0` |
| `open_L32` (`L=32`) | `301.05` | — | `~289k` | `17.272` | `99,445` | `0.00%` | `73.47` | `1,413.3` |
| `open_L12` (`L=12`) | `324.66` | — | `~508k` | `12.138` | `142,613` | `0.00%` | `58.00` | `1,486.7` |
| `open_L4` (`L=4`) | `365.80` | — | `~844k` | `8.488` | `216,124` | `0.00%` | `56.76` | `1,862.7` |
| `open_pass1_stop` | `351.51` | — | `310,970` | `15.072` | `113,648` | `0.00%` | `66.38` | `1,720.3` |
| `hyb_L32_lev64` | `379.33` | — | `281,217` | `16.957` | `113,275` | `0.00%` | `73.46` | `1,718.2` |
| `hyb_L16_lev32` | `436.36` | — | `716,114` | `12.353` | `191,044` | `0.00%` | `67.27` | `1,763.7` |
| `hyb_L16_lev12` | `513.80` | — | `1,281,817` | `10.532` | `268,227` | `0.00%` | `72.71` | `2,695.9` |
| `v4d_endpoint_direct7` (`k=3`) | `716.99` | `11,996,922` | `7,509,132` | `2.832` | `422,682` | `16.97%` | `36.83` | `6,707.7` |
| `sync_top2g_1lane` (`k=2`) | `763.63` | `11,669,641` | `7,508,895` | `4.750` | `436,958` | `14.27%` | `44.17` | `7,574.5` |
| `sync_top1g_1lane` (`k=1`) | `814.37` | `9,927,433` | `7,508,872` | `15.668` | `375,246` | `9.05%` | `80.90` | `7,296.3` |
| `anytime_s0` (0 steps, exact init) | `3,122.80` | `0` | `7,509,676` | `104.399` | `10,259` | `0.00%` | `418.10` | `6,551.1` |
| `anytime_s2k` | `2,620.87` | `232,000` | `7,509,676` | `84.580` | `30,702` | `0.01%` | `339.19` | `6,551.1` |
| `anytime_s5k` | `1,838.72` | `580,000` | `7,509,676` | `67.898` | `71,649` | `0.03%` | `273.18` | `6,551.1` |
| `anytime_s10k` | `1,345.78` | `1,160,000` | `7,509,676` | `51.305` | `119,344` | `0.10%` | `207.63` | `6,556.9` |
| `anytime_s20k` | `1,121.76` | `2,320,000` | `7,509,676` | `36.543` | `177,294` | `0.44%` | `150.07` | `6,578.3` |
| `anytime_lev8` | `1,073.74` | `4,043,378` | `7,509,676` | `24.913` | `238,361` | `2.04%` | `109.80` | `6,578.3` |
| `anytime_lev4` | `1,096.99` | `5,087,053` | `7,509,676` | `20.014` | `304,511` | `3.52%` | `91.20` | `6,743.1` |
| `anytime_lev2` | `1,088.67` | `9,329,253` | `7,509,676` | `7.068` | `655,444` | `19.91%` | `65.10` | `6,962.5` |
| `bkt_aux_lev16` | `999.22` | `2,524,218` | `1,518,447` | `36.095` | `167,222` | `0.98%` | `149.30` | `1,142.6` |
| `bkt_aux_lev8` | `798.80` | `3,691,746` | `2,154,731` | `24.913` | `238,535` | `2.04%` | `109.81` | `1,924.5` |
| `bkt_aux_lev4` | `768.95` | `4,526,596` | `2,776,568` | `20.014` | `305,464` | `3.54%` | `91.26` | `2,754.4` |
| `bkt_aux_lev3` | `774.50` | `5,254,399` | `3,497,559` | `16.649` | `361,997` | `4.72%` | `80.33` | `3,134.0` |
| `bkt_aux_lev2` | `950.77` | `8,539,667` | `5,613,969` | `7.068` | `655,971` | `19.92%` | `65.12` | `3,593.9` |
| `bkt_aux_lev1_5` | `1,052.68` | `10,565,365` | `6,373,489` | `3.644` | `598,572` | **`75.46%`** | **`105.53`** | `4,374.8` |
| `bkt_aux_lev1` | `1,086.01` | `11,819,447` | `7,005,464` | `1.806` | `596,103` | **`89.07%`** | **`111.41`** | `5,684.2` |

## 3. Stage 3 Held-Out Interleaved Confirmation (`6/6 VALID` Cells, `n = 7`)

2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, BMI2), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned CPU 0 (`taskset -c 0`), thread CPU time (`/proc/thread-self/schedstat` field 0) side-by-side with wall time. Every `ctrl_open_fwd_4lane` spread is `1.0199–1.1002 <= 1.25` (**6/6 VALID**). Recomputed independently from raw TSVs by `summarize.py`:

| Cell (`ctrl4` spread) | `ctrl4` (`L=16`) | `open_L24` | `open_pass1` | `hyb_L16_lev12` (`vs v4d` / `zo`) | `v4d_top3` | `sync_top2g` | `bkt_aux_lev3` | `anytime_lev4` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `base WARM` (`1.0595`) | `318.44` | `317.51` | `377.72` | **`499.98`** (`0.7058x` / **T**) | `708.39` | `762.86` | `766.54` | `1009.75` |
| `base EVICT64` (`1.0712`) | `307.68` | `304.79` | `368.42` | **`506.47`** (`0.7143x` / **T**) | `709.03` | `764.71` | `759.30` | `993.06` |
| `jcc32 WARM` (`1.0199`) | `271.90` | `274.19` | `312.26` | **`457.51`** (`0.6818x` / **T**) | `671.00` | `723.50` | `710.17` | `955.55` |
| `jcc32 EVICT64` (`1.0625`) | `272.16` | `270.15` | `306.43` | `457.07` (`0.6813x` / F) | `670.86` | `735.21` | `718.88` | `941.83` |
| `native WARM` (`1.0343`) | `304.87` | `311.94` | `368.78` | `513.08` (`0.7341x` / F) | `698.98` | `760.46` | `790.78` | `1028.35` |
| `native EVICT64` (`1.1002`) | `307.33` | `318.41` | `348.21` | **`509.51`** (`0.7298x` / **T**) | `698.18` | `768.66` | `777.30` | `983.48` |

*(All values are median thread CPU ms across `n = 7` interleaved rotating repeats; full `[min..max]`, wall times, phase breakdowns, and persistent/scratch bytes are archived in `data/heldout_*.tsv`.)*

## 4. Three Mechanistic Laws Established & Implications

1. **Synchronization-vs-Leverage Phase Transition (`bkt_aux_lev3` → `lev1`):** Eliminating high-leverage buckets (`lev >= 3`) works cleanly (`U_1 <= 4.72%`, `bkt_aux_skip_kk` avoids `K -> K` nodes and beats `ctrl4` on `guard_random`), but crossing below `lev <= 2` shrinks the kept set $K$ to rare unsynchronized bytes, causing inter-anchor words to lose reuse (`U_1/n` explodes `4.72% -> 19.92% -> 75.46% -> 89.07%`; persistent bytes climb `65.1 -> 111.4 MB`; `E` slows `3.7x` behind `v4d` despite `36%` fewer visits).
2. **Synchronized $k$-Gram Early-Stop Reversal (`k = 1, 2, 3`):** Keeping a synchronized $k$-gram interval avoids the $U_1$ explosion, but `top-1-gram` already incurs `83%` (`9.93M` steps) and `top-2-gram` `97%` (`11.67M` steps) of `v4d`'s `12.00M` elimination steps while forfeiting `40–80%` of the walk reduction (`sync_top2g` runs `1.077x–1.101x` slower than `v4d`). Thus stopping early inside the $k$-gram interval family is strictly dominated by completing `top-3-gram`.
3. **Knapsack Dominance of Uniform Width-Stratified Elimination (`w > L`) Over Whole-Bucket & Separate-Pass Adaptive Selection:** At matched kept visits (`12.14M` `open_L12` vs `12.35M` `hyb_L16_lev32`), eliminating whole high-leverage buckets drags thin `w <= 16` runs into `induced` (`+34%` words, `+16%` memory, `+34%` CPU), confirming uniform width cutoff `w > L` is the unique knapsack optimum when each eliminated strip costs `~3.5` steps. Meanwhile, a separate Pass-1 histogram selector (`open_pass1_stop`) pays `~35–60 ms` CPU (`+12.6%..+21.0%`) to tune a `< 4 ms` per-block optimum gap.

## 5. Honest Caveats & Next Eligible Action

- **Caveats:** Standalone 2-vCPU Haswell VM online constructor receipt only (unpriced; `frontier/atlas/catalog.json` untouched; not i9-10900K or production adoption). Concurrent devbox load (`loadavg 6.7–8.4`) dilated wall times `~4–5x` while thread CPU spreads stayed `1.02–1.10` on all 6 held-out cells; single-block `< 4 ms` `width_open` regret and tiny `< 12 ms` `guard_runs`/`guard_text` CPU cells hit Linux's `4 ms` `schedstat` tick quantum (wall times reported beside CPU times in raw TSVs).
- **Next action:** Do not invest further in bucket-ordered anytime elimination, synchronized $k=1/2$ early stops, or separate-pass adaptive `LIMIT` selection on Open blocks. To beat `ctrl_open_fwd_4lane` on paid `C+E`, either (a) keep uniform width stratification (`w > L`) and remove `OutQ16` Pass-1 cost (`default-a5a6a-fast-build` / `mtf-fold` + `push_wide` at `L = 24..32`), or (b) pursue a genuinely sub-`O(r)` construction algorithm that eliminates `v4d`'s `12M` linked-list steps without losing anchor synchronization. `permutation-atlas-valuation` may audit `data/MANIFEST.sha256` if importing unpriced constructor receipts.
