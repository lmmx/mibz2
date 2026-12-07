# Context-Readable Equivariant Clocks & Numeric Rank-Chart Induction on Real Wikidata Columns

**Target / mechanisms:** `context-clock-exact-transport`, `numeric-rank-chart-induction` (programme `permutation-product-discovery`, investigation `permutation-product-discovery--context-clock-numeric-induction`).

**Verdict (frozen pre-data protocol [`PROTOCOL.md`](../../../research/permutation-product-probes/context-clock-numeric-induction/PROTOCOL.md), commit `3526d7af`, SHA-256 `21458435...`):** **DECISIVE SCOPED OBSTRUCTION — REJECT BOTH FAMILIES ON HELD-OUT WIKIDATA AND STOP BEFORE PREBUILT CONSUMER TIMING / PAID CONSTRUCTION.**
- **Experiment 1 (`compatible-cuts-and-equivariant-clocks-synthesis.md` §12.1 — fixed-format context-readable clocks with exact transport & emission):** **`0 / 6` grammars pass** the frozen Stage 2 gate on held-out `wikidata[117..233]` (`116` blocks, `104,398,845` B, `E_Open_raw = 13,525,480`, `E_Open_nonrep = 13,483,948`). Five grammars (`F1` ISO timestamps, `F2` timestamp tails, `F3` Q/P entity IDs, `F5` 36-byte RFC-4122 hex GUIDs, `F6` decimals) replace only **`0.003%–0.33%`** of baseline Open edges via non-singleton constant-word affine bands (`M1`), far below the `5.0%` floor. The sole grammar exceeding `5.0%` (`F4_interior_digit_run`, `6.11%` split-adjusted `M1`) fails the complexity gate (`rule+exc/edge = 0.746 > 0.50`, `617,078` bands, `1,046,125` `F_4` phase intervals, `546.5 KB` literal word dict, `44,463` Open-rank adaptation breaks) and is merely constant-word reuse contraction (`width = 2..16`), already falsified over `OpenCells` in `open-selective-contraction/RESULTS.md` (`1.21x–1.44x` Q1, `2.02x–2.28x` Q2).
- **Experiment 2 (`standardisation-and-first-return-induction-synthesis.md` §7.2 — numeric rank-chart `i = b + qv + l`, mod-10 affine feedback, and actual first-return induction to `B_00`):** **`0 / 60` `(k, domain, q)` cells pass** on held-out (`0 / 116` blocks pass chart fit, `eps_dom >= 0.9978`, `3.48M–14.87M` intervening non-numeric rows); unbiased all-staying-rows mod-10 affine accuracy is only **`11.6%–20.4%`** on `D_all`/`D_interior`/`D_open` (gate `>= 95%`); and across `1,392 / 1,392` byte-exact held-out first-return inductions to `"00"`, **`98.65%–99.23%`** of excursions exit the numeric domain before ever hitting `"00"` (gate `<= 50%`).
- **Scope note:** This is a **scoped structural obstruction with synthetic positive witnesses**, not a measured prebuilt consumer target, constructor, Atlas catalogue entry, or production claim. No `src/`, root `Cargo.*`, `bench/`, or `frontier/atlas/catalog.json` edits were made.

## Exact Operation, Coordinates, Labels, and Cycle Semantics

- **Base permutation & baseline:** Exact BWT `FL` (and inverse `LF`) on column $L[0..n)$ with primary index `orig_ptr`, emitting $F[\mathrm{FL}^t(\mathrm{orig\_ptr})]$ for $t = 0..n-1$, verified byte-identical to `mibz2::bwt::walk` on every primitive, periodic, and multi-cycle column. Baseline retained set $R_{\mathrm{Open}} \subseteq [0, n)$ matches production `mibz2::open::OpenCells` (`LIMIT = 16`, including exact `orig_ptr` thick-run splitting). Credit excludes both short-period repeats ($p \in [1, 64]$, span $\ge \max(2p, 8)$) and affine-repeat-absorbable Open edges ($W = U^r$, $r \ge 2$, $|U| \le 16$).
- **Pins & reproducible artifacts:**
  - Base `origin/master`: `b151185a7494a935f59d5e22703fdc827b0db120`
  - Pre-data protocol freeze: commit `3526d7af6b4a9275980dde0936b3334ae3d6fe77` (`PROTOCOL.md` SHA-256 `21458435652fcc62f2e80adc7804a23c489c7a36d7fc31233e6e4087e3e1afd9`)
  - Frozen probe crate: commit `eaedc1af460322872a28c03f55ebf9fdf5a5c621`, standalone [`research/permutation-product-probes/context-clock-numeric-induction/`](../../../research/permutation-product-probes/context-clock-numeric-induction/) (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` PASS), binary SHA-256 `42348fc00b9cdb91a99eb644ac885f3812ab4ed426654448c2c29a3a38b16463`
  - Corpus: `wikidata.bz2` rebuilt from `origin/bench-data` via `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks, `233` Open-admitted: `117` train `0..117` [`105,298,817` B], `116` held-out `117..233` [`104,398,845` B]; `0` multi-cycle blocks)
  - Raw logs, TSV tables, and manifest: [`data/SHA256SUMS`](../../../research/permutation-product-probes/context-clock-numeric-induction/data/SHA256SUMS), [`INVESTIGATION.md`](../../../research/permutation-product-probes/context-clock-numeric-induction/INVESTIGATION.md)

## Exactness & Stage 0 Positive Synthetic Witnesses (`PASS`)

- **Witness 1 (`synthetic_iso_ts`, `n = 4,400`, 200 non-periodic ISO timestamps):** `F_4` certifies `92.0%` of field rows (`90.4%` of non-repeat Open visits) and exposes `3,338` net non-repeat Open edges (`2,939` split-adjusted).
- **Witness 2 (`debruijn_B10_2`, `n = 100`):** exact $k = 2, q = 1$ complete numeric chart (`present = 100/100`, `intervening = 0`, `eps_domain = 0.0000`, `eps_grid = 0.0000`, `fl_exit = 0`, exact induction to `B_00` with `0` exits).
- **Witness 3 (`pisano_affine_mod10`, `n = 60`):** `lin2_acc = 60/60 (100.0%)`, `fl_exit = 0`, exact induction to `B_00` with `0` exits.
- **Exhaustive & multi-cycle checks:** `3,584 / 3,584` binary columns ($n = 2..8$, all `orig_ptr`), periodic (`abc123` × 6 -> 6 cycles, repeat filter zeroes `open_visits_nonrep`), and arbitrary non-BWT multi-cycle (`0101` -> 3 cycles) all exact PASS.
- **Wikidata exactness:** `233 / 233` blocks verified against `mibz2::bwt::walk`, production `OpenCells`, `RLE1`, and `CRC32`; `2,796 / 2,796` (`233 × 12`) first-return inductions verified `100%` byte-exact.

## Held-Out Evidence Summary (`wikidata[117..233]`, `116` Blocks, `104,398,845` B)

### Experiment 1: Phase Coverage vs Executable Transport & Emission (`§12.1`)

Baseline `E_Open_raw = 13,525,480` (`7.72 B/vis`), `E_Open_nonrep = 13,483,948` (`99.69%`; `periodic_B = 4.39%`, `affine_rep_open = 0.06%`):

| Grammar | Field `% B` | Open NR visits | Oracle net NR (`% Open`) | Split-adj NR (`% Open`) | `M1_multi_sa` (`% Open`) | `rule+exc/edge` | `(L,F_4)` phase `%` (`sigs`) | `(L,F_8)` phase `%` (`sigs`) | `M2` raw pcs | Gate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `F1_iso_ts_full` | `1.33%` | `108,845` | `0.54%` | `0.34%` | `0.09%` | `1.670` | `74.5%` (`26,626`) | `95.9%` (`44,100`) | `13,557` | **FAIL** |
| `F2_iso_ts_tail` | `0.70%` | `96,809` | `0.44%` | `0.37%` | `0.01%` | `6.790` | `81.9%` (`44,007`) | `100.0%` (`58,517`) | `3,350` | **FAIL** |
| `F3_entity_id_qp` | `6.38%` | `836,620` | `4.27%` | `2.94%` | `0.33%` | `5.677` | `74.5%` (`344,158`) | `93.2%` (`1,019,141`) | `154,966` | **FAIL** |
| `F4_interior_digit_run` | `8.86%` | `3,439,343` | `19.53%` | `18.43%` | `6.11%` | `0.746` | `89.2%` (`1,764,460`) | `94.4%` (`2,662,506`) | `406,454` | **FAIL** |
| `F5_guid_hex_36` | `3.67%` | `3,828,068` | `27.52%` | `27.52%` | `0.003%` | `228.873` | `96.1%` (`3,557,673`) | `100.0%` (`3,744,291`) | `95,600` | **FAIL** |
| `F6_decimal_frac` | `0.34%` | `145,602` | `0.87%` | `0.81%` | `0.16%` | `0.917` | `89.9%` (`87,842`) | `96.1%` (`118,946`) | `12,341` | **FAIL** |

- **Dot's clock-vs-transport separation verified *in vivo*:** `F5_guid_hex_36` (36-byte RFC-4122 claim GUIDs) is `3.67%` of bytes yet consumes **`28.3%`** of all non-repeat `OpenCells` visits (`3.83M`, `35.96` visits/GUID, `0` entry splits) with **`96.1%–100.0%`** exact context-readable phase certification, yet has **`99.99%`** singleton bands (`0.003%` M1 multi-row, `95,600` M2 affine pieces, `3.56M` `(L, F_4)` phase signatures).
- **Timestamps already absorbed by `OpenCells`:** `F1_iso_ts_full` averages `1.64` Open visits per 21-byte timestamp (`19.4/21` bytes already eliminated as thick `L`-runs), with `66,237 / 66,243` entries splitting an Open word, leaving `0.09%` via `M1`.

### Experiment 2: Numeric Rank-Chart, Affine Feedback & First-Return Induction (`§7.2`)

- **Rank chart (`i = b + qv + l`):** `0 / 116` held-out blocks pass across all `60` `(k, domain, q)` cells (`eps_dom >= 0.9978`, `eps_span >= 0.9996`). Claude's Benford hypothesis holds qualitatively (`k = 2` CV drops from `1.52` in `D_leading` to `0.87` in `D_interior` and `0.21` in `D_open_int`), yet linear alignment still fails due to `±21%` jitter around `mean_mult = 207.4`, `3.48M–14.87M` intervening non-numeric rows, and `55%–79%` missing values at `k = 4`.
- **Affine mod-10 feedback:** Unbiased all-staying-rows accuracy is `11.6%–20.4%` on `D_all`/`D_interior`/`D_open` (uniform noise on Open-retained digits) and `22.1%–32.3%` on `D_leading`, vs the `95%` gate.
- **Actual first-return induction (`1,392 / 1,392` exact):** `98.65%–99.23%` of excursions exit the numeric domain before hitting `B_00` (`82.83%–87.62%` even for `B_end0`), because `FL` continuation is only `58.7%–69.0%` per step (`2.4–3.2` remaining digits), while creating `183K–1.09M` induced bands and `0.88M–5.48M` interior Open-word splits.

## Smallest Distinct Next Question

Because `F5_guid_hex_36` (`28.3%` of held-out `OpenCells` visits at `1.00 B/vis`) and `F4_interior_digit_run` (`25.5%`) together represent **53.8% of all non-repeat `OpenCells` visits** and have high-entropy unique payloads that defeat both reuse-gated dictionaries and arithmetic clocks, the next distinct question under `permutation-product-discovery` is whether **non-periodic fixed-budget $\mathbb{F}_2$-linear sequential generators** (§7.1, excluding short-period and affine-repeat credit) cover any residual non-GUID sector, or (in `decoder-composition`) how to cut **per-visit latency/MLP and working-set footprint on the 1-byte high-entropy thin-run visits** (such as GUID hex streams) directly on the retained Open graph.
