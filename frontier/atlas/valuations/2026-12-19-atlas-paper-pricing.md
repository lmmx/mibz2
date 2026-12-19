# Atlas Valuation Note: Paper Pricing of Existing Products, Constructors, and Rank-3 Candidates on i9-10900K

- **Date:** 2026-12-19
- **Owner direction:** `docs/journal/2026-12-19-stage-docs-and-paper-priced-atlas.md` + Rank-3 amendment (`#3759` planner/price table, `-25%..-40% m` at `C_add / S_m <= 0.35–0.50×`, ranked by `10t_par_fused` wall time)
- **Default baseline:** `origin/master` `7d1b5da3a` (includes merged cost planner `#3759`: `research/cost-map/plan.py` & `research/cost-map/results/i9-prices.json`)
- **Performance-input fingerprint:** `6f3ff39d2f3e68c10dcf957a921405e42d3821eab685c2537af0b5b056c05c21` (`6f3ff39d2f3e68c1`)
- **Cell (paper-model target, NOT a measured matched-cell catalogue price):** i9-10900K (`louis-3xs`, Comet Lake, 10C/20T, 32 KiB L1d / 256 KiB L2 / 20 MiB L3, `5.294 GHz` 1T / `4.881 GHz` 10T), canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), 233 Open blocks (`209,697,662 B`, ×4 = `838.80 MB`) and 116 held-out blocks (`wikidata[117..233]`, `104,398,845 B`).
- **Source report & artifacts:** [`docs/journal/2026-12-19-atlas-paper-pricing.md`](../../../docs/journal/2026-12-19-atlas-paper-pricing.md), `research/cost-map/{calibrate_i9.py,plan.py,results/i9-prices.json}`, `research/atlas-pricing/{calibrate.py,retrospective.py,rank_all_10t_par_fused.py,retrospective-summary.json,results/}`.

## Catalogue Disposition: `frontier/atlas/catalog.json` UNCHANGED (No Catalogue Import)

Under the atlas's existing valuation rules (`frontier/atlas/README.md`, `frontier/atlas/valuations/README.md`, `frontier/tools/permutation_atlas.py`):
- A catalogue `price` row requires an independently reviewed, measured matched-cell timing of control `(C0, E0)` and target `E` on one exact baseline and fingerprint, never a paper estimate or cross-host scaling.
- A catalogue `record` row requires a reviewed, guard-passing online implementation matched to a verified `price` id.

Accordingly, **`frontier/atlas/catalog.json` is not modified**: all 12 targets retain `prices = []` and `records = []`. Paper prices are diagnostic pre-screens, not catalogue prices or adoption certificates.

## Calibrated Paper Baseline (Current Production Open on i9-10900K via `#3759` `plan.py`)

- **Wikidata ×4 (`10t_par_fused`, primary ranking roofline):** `1,058.1 ms` active CPU → **`110.04 ms` wall (`7.62 GB/s`)**; `m`-driven stages (`wiring + chase_or_walk + spell_settle`) = `427.5 ms` CPU (`40.4%`).
- **233 Open blocks (1× Wikidata, 1T direct):** `C0 = 83.73 ms`, `E0 = 72.58 ms`, **`C0 + E0 = 156.31 ms`** (measured `#3759` `1t` / 4 = `153.25 ms`, `1.020×`; full 9-stage `273.27 vs 270.23 ms`, `1.011×`; `10t_stream` 7-stage core-ms `252.58 vs 251.59 ms`, `1.004×`).
- **116 held-out blocks (`wikidata[117..233]`, 1T direct):** `C0 = 42.48 ms`, `E0 = 37.17 ms`, **`C0 + E0 = 79.65 ms`** (vs November research `ctrl_open_fwd_4lane` `112.06 ms` measured on i9 — production Open is `1.41×` faster, tightening `Cmax` by `32.4 ms`).

## Paper-Priced Dispositions Ranked on `10t_par_fused` (Wikidata ×4) and 116-Block 1T Budget

| Target / Candidate Family | `Δm%` | 116-blk 1T Paper `E` / `Cmax` | Best Online `C` (116b 1T) | `10t_par_fused` Wall (GB/s) | `C_add / S_m` | Paper Disposition |
|---|---:|---:|---:|---:|---:|---|
| `BASE: Open (LIMIT=16, shipped)` | `0.0%` | `37.17` / `39.78` | `42.48 ms` | **`110.04 ms` (`7.62`)** | — | **baseline** |
| `WordIET` row subsets (36 policies: `LIMIT`, per-byte `L`/`F`, `(L,F)` pairs, `L==F`, `thick_adj`, adaptive) | `-2.4%`..`-40.6%` | varies | dominated by global `LIMIT` | `111.7–236.9 ms` (`7.51–3.54`) | `1.46–16.1×` | **unpriced; fails Rank 3 (`WordIET` Pareto Law)** |
| Non-`WordIET` direct literal contractions (`MaxCut`, `hotK`, `FBucket1Hop K=1..24`) | `-0.1%`..`-21.8%` | varies | micro-kernel measured | `122.3–169.3 ms` (`6.86–4.95`) | `4.83–665×` | **unpriced; fails Rank 3 (Vector-Break / L2 gather wall)** |
| `InlineWidth:INLINE=32/64` (AVX2/SSE2) | `0.0%` | varies | micro-kernel killed | `110.5–111.4 ms` (`7.59–7.53`) | `1.24–1.30×` | **unpriced; killed by small-kernel check** |
| Row relabelling (`R1`–`R6`; `R8` oracle `100.89 ms`) | `0.0%` | `37.17` | `+648 ms` (×4 conj) | `177.5 ms` (`4.73`) | `7.4×` oracle | **unpriced; Single-Use Conjugation Obstruction** |
| `f1a` (`943abeb5`, `BandBipartite v2/v9`) | `-16.6%` (`v9`) | `19.15` / `57.39` | `104.33 ms` (`v9` nat) | `170.74 ms` (`4.91`) | — | **unpriced; fails paper budget (`1.82× Cmax`)** |
| `top-3gram-flat-c32-1lane` (`da562928`, `v2`/`v4d`/`v5h`/`v5e`) | `-78.6%` | `12.10` (`11.14` i9) / **`64.44`** | `162.0` (`v5e`) / `236.2` (`v4d` i9) | `201.3–270.8 ms` (`4.17–3.10`) | `4.97–8.00×` | **unpriced; fails paper budget (`2.51–3.66× Cmax`)** |
| `derived_select_rle_u8` (`v4e`/`wf0`/`wf1`, i9 `47804f7d`) | `-78.6%` | `13.30` (`13.04` i9) / **`63.24`** | `221.45 ms` (`wf1` i9 nat) | `258.76 ms` (`3.24`) | `8.03×` | **unpriced; fails paper budget (`3.50× Cmax`)** |

## Minimal Next Acquisition

No matched-cell i9 acquisition or prototype is justified until a new mechanism cuts `m` by `25–40%` at **`<= 1.0–1.9 ns` per eliminated row** (`C_add / S_m <= 0.35–0.50×`, clearing `10t_par_fused` `< 104 ms` / `> 8.0 GB/s`) — operating in SIMD/run-space *before* `edges` exists and *without* `WordIET`'s `~60 ns/strip` cost — or cuts sparse-anchor construction into `<= 64 ms` on 116 blocks (`<= 5.4 ns/BWT run`). Any candidate introducing a new primitive must measure it in a small kernel first (`plan.py atlas-rank --mode 10t_par_fused`).
