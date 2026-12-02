# Synthesis fifty-ninth pass: post-v0.5.23 physical i9 station balance, the blocked 8-worker 10T gain, and the pinned-5T eager cliff

**Date:** 1 December 2026
**Scope:** Cold primary-bundle synthesis across all four physical i9-10900K bundles returned for `v0.5.23` (`58a0dd2d7feee721b19decff44f4606cdb152ecb` / `76f3a3ae8208501a0b73db6a90f485efc3deaea6`), cross-read against `frontier/DECODER.md`, `src/parallel.rs`, and the recent deltas (`2026-12-01-release-0523-recalibration-readback.md`, `2026-12-01-release-0-5-23-published.md`, `2026-12-01-release-0-5-23-complete.md`, `2026-12-01-scanner-post-a3-primary-readback.md`).
**Reproducibility:** Run `python3 docs/notebook/2026-12-01-synthesis-fifty-ninth-pass/verify.py --check` (after fetching `origin/evidence`). It verifies all four archive SHA-256 digests against their sidecars, validates all 3,184 child rows (`termination == "success"`, `err == ""`, single output length and digest per corpus), and reproduces `summary.csv` (276 cell medians, SHA-256 `5d335b66b44d1dbe3627e527e295af6921eb5c3dab39911845e532241e07c2aa`) and `verification.txt` byte for byte.

## 1. Primary evidence checked cold

| Bundle | `origin/evidence` commit | Archive | Verified SHA-256 | Rows checked |
|---|---|---|---|---:|
| §5c recalibration (`recalibrate-0523-r3`) | `9b1d9dc2d2` | `recalibrate-0523-r3/run-20261130T232347Z.tar.gz` | `9aab8b80838849043c43bddd4fbcc9fab746b1efacd6940575d0a6bab975b5f1` | 1,800 (648 pinned, 1,152 unpinned) |
| §3.5 preflight (`release-preflight`) | `3f8664f91f` | `release-preflight/20261201T002940Z.tar.gz` | `e3f5abab9eafe1cb4e24b7d3af57d66ea9514727068abf0f3307a2d27483ce7b` | 744 (7 corpora, v0.5.23 vs v0.5.22) |
| §5 post-release scaling (`release-scaling`) | `395151e930` | `release-scaling/run-20261201T101756Z.tar.gz` | `2205be53c6896081f97118a5b26848c2128c1c27dc63d5e361443703dddd4509` | 240 (Wikidata 1x, 1T..20T) |
| §5a crossover (`crossover`) | `716821bef9` | `crossover/run-20261201T102859Z.tar.gz` | `c83f3fe58c169f3c457414c526b9949f552aaa517e247b31adf973411ab99d52` | 400 (Wikidata 1x, 4T..20T) |

All 3,184 rows terminated cleanly with zero errors and one output byte length and digest per corpus.

## 2. Finding 1: Shipped v0.5.23 Wikidata is still worker-bound at every shipped plan

`frontier/DECODER.md` (30 November promotion bullet) stated that promoting the bounded-slab four-lane forward walk "moves the default build from worker-bound to serial-scanner-bound at zero extra L3/RSS tax so `#1343` (already on master) and pending serial scanner levers (`scanner-adaptive-seam-composed`, `u8-syms-handover-build`) convert near-1:1 on the default build."

Cold readback of `recalibrate-0523-r3` (`9b1d9dc2d2`, `wikidata-x4`, 799.9 MiB output, `n = 12` per cell) shows **that premise no longer holds on shipped v0.5.23**. The pre-`#1343` station-balance readings (`e98948b6` at v0.5.17: `S = 179.4 ms`; `1950f77f` pre-`#1343`: `S ≈ 158.1 ms`) predated `#1117` (`scanner-a2-fast`, `-4.5%` S) and `#1343` (`scanner-a3-k3-pipe-u8`, `-6.2%` S). On actual shipped `v0.5.23` (which includes `#1117`, `#1343`, and `#1775` four-lane forward emission), `mibz2-scan` (`S`) is down to **`140.0 ms`** across `k = 3..8`, leaving `W/k > S` at every shipped plan:

| Plan (`wikidata-x4`, `9b1d9dc2d2`) | Placement | Shipped at | `k` | `wall` (ms) | `S` (ms) | `W` (ms) | `W/k` (ms) | `W/k − S` (ms) | `k* = W/S` | `ovh` (ms) | `RSS` (MiB) |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mibz2-occ-6-24` | pinned `0..7` | 8T pinned | 6 | 207.7 | 140.0 | 1,165.0 | 194.2 | **+54.2 (W)** | 8.32 | +13.5 | 57.0 |
| `mibz2-occ-7-28` | pinned `0..9` | 10T pinned | 7 | 188.2 | 140.0 | 1,190.0 | 170.0 | **+30.0 (W)** | 8.50 | +18.2 | 58.8 |
| `mibz2-occ-8-32` | pinned `0..9` | *(unshipped; §5c blocked by text)* | 8 | **174.9** | 140.0 | 1,175.0 | 146.9 | **+6.9 (W)** | 8.39 | +28.1 | 63.2 |
| `mibz2-occ-8-32` | unpinned `0..19` | 8T unpinned | 8 | 180.8 | 140.0 | 1,260.0 | 157.5 | **+17.5 (W)** | 9.00 | +23.3 | 63.2 |
| `mibz2-occ-8-32` | unpinned `0..19` | 10T unpinned | 8 | 181.5 | 145.0 | 1,260.0 | 157.5 | **+12.5 (W)** | 8.69 | +24.0 | 62.7 |
| `mibz2-occ-8-32` | unpinned `0..19` | 12T unpinned | 8 | 190.7 | 140.0 | 1,315.0 | 164.4 | **+24.4 (W)** | 9.39 | +26.3 | 62.6 |
| `mibz2-occ-8-32` | unpinned `0..19` | 16T unpinned | 8 | 185.8 | 140.0 | 1,265.0 | 158.1 | **+18.1 (W)** | 9.04 | +27.7 | 61.9 |
| `mibz2-occ-8-32` | unpinned `0..19` | 20T unpinned | 8 | 182.7 | 140.0 | 1,245.0 | 155.6 | **+15.6 (W)** | 8.89 | +27.1 | 61.7 |
| `mibz2-occ-9-36` | unpinned `0..19` | *(unshipped)* | 9 | 183.9 | 150.0 | 1,350.0 | 150.0 | +0.0 (TIE) | 9.00 | +33.9 | 66.2 |
| `mibz2-occ-10-40` | unpinned `0..19` | *(unshipped)* | 10 | 187.3 | 150.0 | 1,450.0 | 145.0 | −5.0 (TIE) | 9.67 | +37.3 | 69.5 |

Here `ovh = wall − max(S, W/k)`. `thread_cpu` is recorded at Linux `procfs` `HZ=100` (`10 ms`) tick granularity per thread, so each `S` median carries ±5–10 ms quantization uncertainty and `W/k` carries ±5/k ms. Even allowing for full ±10 ms tick rounding, every shipped Wikidata plan (`6W` pinned `+54 ms`, `7W` pinned `+30 ms`, `8W` unpinned `+12.5..+24.4 ms`) remains worker-bound.

**Independent µs-precision confirmation (`release-preflight` `3f8664f91f` and `release-scaling` `395151e930`, 1x Wikidata 199.9 MiB):**
When `v0.5.23` cut worker CPU (`getrusage` µs precision) across every Open-route count, wall time converted nearly 1:1 even at unpinned 12T–20T (`k = 8`):

| Cell (`wikidata` 1x) | `k` (route) | `preflight` wall `v0.5.23/v0.5.22` | `preflight` CPU ratio | `scaling` wall ratio | `scaling` CPU ratio |
|---|---|---:|---:|---:|---:|
| 4T pinned (`0..3`) | 3 (`EagerCells`) | `0.9974 [0.9788, 1.0164]` | `0.9993` | `0.9955 [0.9722, 1.0193]` | `0.9978` |
| 8T pinned (`0..7`) | 6 (`OpenCells`) | **`0.8795 [0.8696, 0.8895]`** | `0.8924` | **`0.8877 [0.8776, 0.8980]`** | `0.8918` |
| 10T pinned (`0..9`) | 7 (`OpenCells`) | **`0.8947 [0.8887, 0.9007]`** | `0.9017` | **`0.8918 [0.8869, 0.8968]`** | `0.8995` |
| 12T unpinned (`all`) | 8 (`OpenCells`) | **`0.9296 [0.9116, 0.9480]`** | `0.9070` | **`0.9132 [0.8660, 0.9631]`** | `0.9139` |
| 16T unpinned (`all`) | 8 (`OpenCells`) | **`0.9240 [0.8878, 0.9617]`** | `0.8989` | **`0.9238 [0.8762, 0.9741]`** | `0.9119` |
| 20T unpinned (`all`) | 8 (`OpenCells`) | **`0.9113 [0.8666, 0.9584]`** | `0.9045` | `0.9764 [0.9188, 1.0376]` | `0.9588` |

A scanner-bound 8-worker plan would have masked a 10% worker CPU reduction; instead, unpinned 12T–20T converted 70–95% of it directly to wall.

### Why unpinned 8W (`180.8–190.7 ms`) trails pinned 10-core 8W (`174.9 ms`) and why 1x 12T–20T trails 10T pinned (`54.0` vs `52.0 ms`)

Comparing identical `mibz2-occ-8-32` across placements in `9b1d9dc2d2`:
- On 10 pinned physical cores (`0..9`, zero SMT sharing among the 8 workers + scanner + reader), `W = 1,175 ms` (flat vs 6W `1,165 ms` and 7W `1,190 ms`) and `wall = 174.9 ms` (`4.80 GB/s`).
- On unpinned `0..19`, OS SMT placement inflates `W` by **`+6.0%..+11.9%`** (`1,245–1,315 ms`), raising `wall` to `180.8–190.7 ms`. At `k = 9..10` unpinned, `W` inflates `+15%..+31%` (`1,350–1,535 ms`) and `ovh` jumps from `18–24 ms` to `34–46 ms`.
- Across 1x (`199.9 MiB`, `3f8664f91f`/`395151e930`) vs 4x (`799.9 MiB`, `9b1d9dc2d2`), `ovh = wall − max(S, W/k)` stays roughly constant at **`18–24 ms`** (35–42% of 1x wall at 10T–20T vs 10–15% of 4x wall). On 1x Wikidata, that fixed overhead plus unpinned SMT inflation makes pinned 10T (`7W`, `51.9–52.0 ms`) faster than unpinned 12T–20T (`8W`, `53.7–56.5 ms`).

## 3. Finding 2: Two bottlenecks, one cause — `fallback-walk-footprint`'s 8-walk text cliff blocked v0.5.23 from shipping 8W at 10T (`−6.75%` Wikidata wall)

In `recalibrate-0523-r3` (`9b1d9dc2d2`), pinned `10T` (`0..9`) produced an `A FINDING, NOT ADOPTED` verdict on `mibz2-occ-8-32` over shipped `mibz2-occ-7-28`:

| Corpus (`9b1d9dc2d2`, pinned 10T `0..9`, `n = 12`) | `occ-7-28` median | `occ-8-32` median | Paired wall ratio `[95% CI]` | Paired CPU ratio `[95% CI]` | Worker `W` (ms) | Median RSS ratio |
|---|---:|---:|---:|---:|---:|---:|
| `wikidata-x4` (799.9 MiB) | 188.2 ms | **174.9 ms** | **`0.9325 [0.9243, 0.9409]`** (`p = 1.25e-09`) | `1.0308 [1.0218, 1.0399]` | `1,190 -> 1,175` | `1.0758` |
| `text` (52.0 MiB) | 63.8 ms | **75.0 ms** | **`1.1464 [1.1117, 1.1823]`** | **`1.3077 [1.2791, 1.3370]`** | **`245 -> 375` (+53%)** | `1.0941` |
| `random` (30.5 MiB) | 97.1 ms | 97.3 ms | `1.0037 [0.9960, 1.0115]` | `1.0095 [1.0020, 1.0170]` | `240 -> 240` | `1.0671` |

On `text`, `mibz2-occ-8-32` runs at `60.6 ms` (`W = 260 ms`) on 8 pinned cores (`0..7`), then jumps to `75.0 ms` (`W = 375 ms`, `+44%` W) on 10 pinned cores (`0..9`) and `70.9–74.0 ms` (`W = 340–360 ms`) unpinned — the exact 8-concurrent-`Segmented`-walk cliff characterised in `fallback-walk-footprint` (`2026-11-30-text-walk-snoop/verdict.md`).

**System link:** `fallback-walk-footprint` question (4) (capping concurrently active `Segmented` fallback walks at `C ≈ 6` while leaving `OpenCells` uncapped) no longer pays only on high-thread `text` (`−15..−20%` text wall at 10T–20T). By removing the text regression at `k = 8` on 10 cores, it **also unblocks shipping 8 lazy workers at pinned 10T on Wikidata** (`−6.75%` wall, `188.2 -> 174.9 ms`, `4.80 GB/s`, already measured on the i9 in `9b1d9dc2d2`).

## 4. Finding 3: Shipped v0.5.23 has a 1.60x wall / 2.50x RSS pinned-5T `EagerCells` cliff, and `9b1d9dc2d2` surfaces a concrete `+2.25%` text risk for `low-thread-open-unification`

1. **Pinned-5T cliff (`crossover` `716821bef9` + `src/parallel.rs:3603–3615`):**
   `trim_cell` matches pinned thread counts `>= 10`, `9`, `8`, `7`, `6`, and `4`, **omitting `5`**. Because `LAZY_FROM_THREADS = 8`, pinned `T = 5` (`0..4`) falls through to `Plan::Workers(5)` on **`EagerCells`** (which did not receive `v0.5.23`'s four-lane forward walk), whereas pinned `T = 6` (`0..5`) uses `trim_cell`'s `Some((5, true))` (**5 `OpenCells` workers**). On `wikidata` 1x (`716821bef9`, `n = 10`), the exact same `k = 5` worker count therefore hits:
   - `T = 5` pinned (`0..4`, 5 Eager): **`113.2 ms` wall, `500.9 ms` CPU, `102.3 MiB` RSS**
   - `T = 6` pinned (`0..5`, 5 Lazy `OpenCells`): **`70.9 ms` wall (`0.626x`, `−37.4%`), `369.6 ms` CPU (`−26.2%`), `41.0 MiB` RSS (`0.401x`, `−60.0%`)**
   (For comparison, `T = 4` pinned 3 Eager is `132.1 ms` / `68.5 MiB`.)
2. **Pinned-4T `OpenCells` vs `EagerCells` (`9b1d9dc2d2`, `n = 12`):**
   Switching pinned `4T` (`0..3`) from shipped `mibz2-oce-3-12` (3 Eager) to `mibz2-occ-3-12` (3 Lazy `OpenCells`) cuts `wikidata-x4` wall **`0.8760 [0.8636, 0.8885]`** (`p = 1.99e-10`, `470.6 -> 410.6 ms`) and RSS **`0.5575x`** (`78.6 -> 43.8 MiB`), with `random` neutral (`1.0059 [0.9894, 1.0227]`), **but slowed `text` by `1.0225 [1.0063, 1.0389]`** (`62.3 -> 64.1 ms`, CPU `1.0165 [1.0029, 1.0302]`).
3. **Link to `low-thread-open-unification` (PR #1940):**
   Inspecting PR #1940's `src/parallel.rs` diff confirms it sets `LAZY_FROM_THREADS = 1` and flips pinned `4T` to `(TRIMMED_AT_FOUR, true)` — which automatically resolves both the `T = 4` and the `T = 5` pinned `EagerCells` cliffs in one change. However, `9b1d9dc2d2`'s `text` `1.0225 [1.0063, 1.0389]` result at `k = 3` workers (`4T` pinned) is a direct warning for PR #1940's frozen C6 gate (which rejects any `text` cell whose 95% CI lower bound exceeds `1.000` at `k = 1, 2, 3`): if `OpenCells`'s refusal/dispatch overhead onto `Segmented` replicates at `k = 1..3`, it must be measured and addressed rather than treated as an unexpected STOP.

## 5. Implications for pending frontier claims (no duplicate claims opened)

- **`frontier/DECODER.md`:** updated with a concise measured post-`v0.5.23` station-balance bullet (keeping historical dated bullets intact).
- **Worker-side builds (`default-a5a6a-fast-build`, `a6b-overlay-dict-route-scoped-rescue`):** highest immediate shipped Wikidata wall payoff on `v0.5.23`, converting directly at pinned 8T (`+54 ms` W margin), pinned 10T (`+30 ms`), and unpinned 10T–20T (`+12.5..+24.4 ms`). Together they are what is needed to push `W/8` below `S = 140 ms` and unlock the scanner floor.
- **Dual-station build (`u8-syms-handover-build`):** on `v0.5.23`, immediate shipped Wikidata wall gain comes from its worker half (`runs::front_avx2` + `mtf_avx2`) and `−3.5..−5.2 MiB` 8W L3/RSS relief, while its scanner half lowers `S` from `140 ms` toward `~128 ms` ready for post-`A6a`/`A6b` worker speeds.
- **Scanner-only builds (`scanner-post-a3-direct-u8-avx2`, `scanner-adaptive-seam-composed`):** strengthens `2026-12-01-scanner-post-a3-primary-readback.md` with 4x `wikidata-x4` proof. On shipped `v0.5.23`, pure scanner cuts remain masked on Wikidata wall at every shipped plan (`+12.5..+54.2 ms` worker margin) and pay today on `phases/wikidata/1` and scanner-bound corpora (`random`, `records`, where `k* ≈ 3.4–3.9`, `W/k − S = −36..−44 ms`). Do not gate scanner-only PRs on shipped `v0.5.23` Wikidata 8T/10T wall without complementary worker cuts.
- **`fallback-walk-footprint` (open):** its question (4) `Segmented` walk concurrency cap (`C ≈ 6`) now carries dual payoff: high-thread `text` (`−15..−20%`) **plus** unlocking pinned `10T` `k = 8` on Wikidata (`−6.75%`, `174.9 ms` = `4.80 GB/s`).
- **`low-thread-open-unification` (PR #1940):** unlocks the measured `T = 4` (`−12.4%` wall / `−44.3%` RSS) and `T = 5` (`−37.4%` wall / `−60.0%` RSS) Wikidata cliffs, with the `9b1d9dc2d2` `+2.25%` `text` `occ-3-12` reading flagged as a pre-run diagnostic check.
- **`ideal-parts-model-renewal`:** remains necessary to replace `procfs` 10 ms tick estimates with exact paired oracle room (`S/M/R/D` and post-lanes `C`) on `v0.5.23`.

## 6. Caveats and limits

- All four bundles are physical i9-10900K measurements; nothing here changes any frozen verdict, C2 rule, `surface.tsv` room, or workstation queue entry.
- `thread_cpu` has `0.01 s` (`10 ms`) per-thread tick quantization; station balance (`S`, `W`, `W/k`, `k*`) is read from 4x `wikidata-x4` (`9b1d9dc2d2`, `S = 140 ms`, `W = 1,140–1,535 ms`), never from 1x `wikidata` (`S = 20–30 ms`), and corroborated by µs-precision `getrusage` `cpu` ratios in `3f8664f91f` and `395151e930`.
- `9b1d9dc2d2` measured `occ-3-12` vs `oce-3-12` at pinned `T = 4` (`0..3`), not `t = 1..3`; extrapolating the `+2.25%` `text` overhead to `t = 1..3` is a risk hypothesis, not a measured verdict on PR #1940.
- No new code, claim, benchmark run, or production change is made in this synthesis.
