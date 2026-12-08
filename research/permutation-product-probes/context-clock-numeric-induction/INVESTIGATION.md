# Investigation: Context-Readable Equivariant Clocks & Numeric Rank-Chart Induction

- **Investigation ID:** `permutation-product-discovery--context-clock-numeric-induction`
- **Mechanisms:** `context-clock-exact-transport`, `numeric-rank-chart-induction`
- **Pre-data protocol freeze:** commit `3526d7af6b4a9275980dde0936b3334ae3d6fe77`, [`PROTOCOL.md`](PROTOCOL.md) (SHA-256 `21458435652fcc62f2e80adc7804a23c489c7a36d7fc31233e6e4087e3e1afd9`)
- **Frozen probe implementation:** commit `eaedc1af460322872a28c03f55ebf9fdf5a5c621` (`#![forbid(unsafe_code)]`, `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` PASS), binary SHA-256 `42348fc00b9cdb91a99eb644ac885f3812ab4ed426654448c2c29a3a38b16463`
- **Corpus:** `wikidata.bz2` rebuilt via `bench/wikidata.py` from `origin/bench-data`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` total blocks, `233` Open-admitted blocks: `117` train `0..117` [`105,298,817` B], `116` held-out `117..233` [`104,398,845` B], identical to `research/composition-probes/open-selective-contraction/RESULTS.md`)
- **Environment:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM, `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, raw artifacts and SHA-256 manifest in [`data/SHA256SUMS`](data/SHA256SUMS)
- **Disposition:** **DECISIVE SCOPED OBSTRUCTION (STOP BEFORE PAID CONSTRUCTION)** — `0 / 6` fixed-format context-clock grammars (`§12.1`) and `0 / 60` numeric rank-chart / induction cells (`§7.2`) pass the frozen Stage 2 held-out gates; Stage 0 synthetic positive witnesses pass `100%`, proving the probe cleanly detects genuine arithmetic/clock structure where it exists.

## 1. Stage 0 Exactness & Positive Synthetic Witnesses (`PASS`)

All Stage 0 checks passed (`data/stage0.log`):
- **Positive Witness 1 (`synthetic_iso_ts`, `n = 4,400`, 200 non-periodic ISO timestamps):** `E_Open = 3,539` (`3,539` non-repeat), `F_4` certifies **`92.0%`** of field rows (`3,862 / 4,200`) and **`90.4%`** of non-repeat Open visits (`3,200 / 3,539`), with `3,338` net non-repeat Open edges (`2,939` split-adjusted).
- **Positive Witness 2 (`debruijn_B10_2`, `n = 100`, cyclic $B(10, 2)$):** exact $k = 2, q = 1$ complete numeric chart with `present = 100 / 100`, `intervening = 0`, `eps_domain = 0.0000`, `eps_grid = 0.0000`, `fl_exit = 0`, and `100%` byte-exact first-return induction to `B_00` (`0` exits).
- **Positive Witness 3 (`pisano_affine_mod10`, `n = 60`, $d_{t+2} = (d_t + d_{t+1} + 1) \bmod 10$):** `fl_exit = 0`, exact mod-10 linear-in-digits feedback `lin2_acc = 60 / 60 (100.0%)`, and `100%` byte-exact first-return induction to `B_00` (`0` exits).
- **Exhaustive small binary & periodic/multi-cycle checks:** `3,584 / 3,584` binary columns ($n = 2..8$, all `orig_ptr`) exact PASS; periodic (`abc123` × 6, 6 cycles) caught `100%` by repeat-exclusion (`open_visits_nonrep = 0`) and exact PASS; arbitrary non-BWT multi-cycle (`0101`, 3 cycles) exact PASS.
- **Real Wikidata exactness:** `233 / 233` Open-admitted blocks (`0` multi-cycle) verified exact against `mibz2::bwt::walk`, production `OpenCells`, `RLE1`, and `CRC32`; `2,796 / 2,796` (`233 × 12`) actual first-return inductions verified `100%` byte-exact.

## 2. Stage 2 Held-Out Results — Experiment 1: Context-Readable Clocks (`§12.1`)

Baseline held-out `wikidata[117..233]` (`116` blocks, `104,398,845` B):
- `E_Open_raw = 13,525,480` retained visits (`7.72 B/vis`), `E_Open_nonrep = 13,483,948` (`99.69%` of raw; `periodic_B = 4.39%`, `affine_rep_open = 0.06%`).

| Grammar | Occs | Field `% B` | Open NR visits | Oracle net NR (`% Open`) | Split-adj NR (`% Open`) | `M1_tot` bands | `M1_multi_sa` (`% Open`) | `rule+exc/edge` (`<= 0.50`) | `M1` dict B | `(L,F_4)` phase `% field` (`sigs`) | `(L,F_8)` phase `% field` (`sigs`) | `M2` raw pcs | `Open` adapt breaks | Frozen Gate |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `F1_iso_ts_full` | `66,243` | `1.33%` | `108,845` | `73,620` (`0.54%`) | `45,540` (`0.34%`) | `20,215` | `12,108` (`0.09%`) | `1.670` | `137,214` | `74.5%` (`26,626`) | `95.9%` (`44,100`) | `13,557` | `0` | **FAIL** |
| `F2_iso_ts_tail` | `73,526` | `0.70%` | `96,809` | `59,177` (`0.44%`) | `49,698` (`0.37%`) | `7,286` | `1,073` (`0.01%`) | `6.790` | `2,270` | `81.9%` (`44,007`) | `100.0%` (`58,517`) | `3,350` | `590` | **FAIL** |
| `F3_entity_id_qp` | `1,257,989` | `6.38%` | `836,620` | `577,395` (`4.27%`) | `398,136` (`2.94%`) | `257,200` | `45,306` (`0.33%`) | `5.677` | `257,064` | `74.5%` (`344,158`) | `93.2%` (`1,019,141`) | `154,966` | `121` | **FAIL** |
| `F4_interior_digit_run` | `1,681,054` | `8.86%` | `3,439,343` | `2,641,061` (`19.53%`) | `2,492,389` (`18.43%`) | `617,078` | `826,791` (`6.11%`) | **`0.746`** | `546,506` | `89.2%` (`1,764,460`) | `94.4%` (`2,662,506`) | `406,454` | `44,463` | **FAIL** (`0.746 > 0.50`) |
| `F5_guid_hex_36` | `106,440` | `3.67%` | **`3,828,068`** | **`3,721,628` (`27.52%`)** | **`3,721,626` (`27.52%`)** | `106,426` | **`465` (`0.003%`)** | **`228.873`** | `36` | **`96.1%`** (`3,557,673`) | **`100.0%`** (`3,744,291`) | `95,600` | `26,453` | **FAIL** |
| `F6_decimal_frac` | `47,963` | `0.34%` | `145,602` | `117,493` (`0.87%`) | `109,046` (`0.81%`) | `19,806` | `21,604` (`0.16%`) | `0.917` | `13,869` | `89.9%` (`87,842`) | `96.1%` (`118,946`) | `12,341` | `2,938` | **FAIL** |

*(Train `0..117`, `13,042,101` Open visits, replicates every result closely: `F1` `0.08%`/`1.444`, `F2` `0.01%`/`7.873`, `F3` `0.31%`/`7.014`, `F4` `5.44%`/`0.911`, `F5` `0.004%`/`228.641` with `30.71%` oracle net Open visits, `F6` `0.18%`/`1.861`.)*

### Three Causal Findings from Experiment 1
1. **Dot's clock-vs-transport separation holds *in vivo* at massive scale (`F5_guid_hex_36`):** Fixed-width 36-byte RFC-4122 Wikidata claim GUIDs occupy only `3.67%` of held-out bytes (`3.83 MB`), yet consume **`28.3%`** of all non-repeat `OpenCells` visits (`3,828,068` visits; `35.96` Open visits per 36-byte GUID; `0` entry splits, `2` exit splits; `27.52%` oracle net Open edges!). Their fixed `8-4-4-4-12` dash layout yields **`96.1%` phase certification at `(L, F_4)`** and **`100.0%` at `(L, F_8)`** — yet `106,426 / 106,440` (`99.99%`) entry rows are singletons (`M1_multi_sa = 465` visits = `0.003%`), `M2` needs `95,600` affine pieces, and even phase certification requires `2.23M` `F_4` intervals / `3.56M` `(L, F_4)` signatures (nearly 1 interval per row).
2. **`OpenCells` already absorbed timestamps (`F1`, `F2`) and common entity IDs (`F3`):** `F1_iso_ts_full` retains only `1.64` Open visits per 21-byte timestamp (`19.4 / 21` bytes already eliminated as thick `L`-runs), leaving only `0.34%` split-adjusted oracle net Open edges (`0.09%` via `M1`, with `66,237 / 66,243` entries splitting an Open word!). `F3_entity_id_qp` retains `0.67` Open visits per ID (`99.9%` entry splits), leaving `0.33%` via `M1`.
3. **`F4_interior_digit_run`'s `6.11%` `M1_multi_sa` fails the complexity gate (`rule+exc/edge = 0.746 > 0.50`) and collapses to already-falsified constant-word reuse contraction:** `F4` requires `617,078` total M1 rule+exception records (`107,353` multi-row bands storing `546.5 KB` of literal constant digit words + `509,725` singleton exceptions), `1,046,125` `F_4` phase intervals (`1.27` intervals per replaced Open edge), `406,454` M2 raw affine pieces, `44,463` Open-rank coordinate-adaptation breaks, and `2,652,084` near-miss 2–3 digit exits. Moreover, `M1` is a constant-word table of reused width `2..16` digit substrings (not an arithmetic generator), strictly contained in reuse-gated (`tau >= 2`) contraction over `OpenCells` already shown `1.21x–1.44x` slower (Q1) and `2.02x–2.28x` slower (Q2) in `open-selective-contraction/RESULTS.md`.

## 3. Stage 2 Held-Out Results — Experiment 2: Numeric Rank-Chart & Real Induction (`§7.2`)

### 3.1 Rank-Chart (`i = b + qv + l`) & Unbiased Mod-10 Affine Feedback (`data/heldout_exp2_chart.tsv`)

| $k$ | Domain | $q$ | Val cov `%` | Mean mult (`CV`) | Intervening non-dom | `eps_dom` | `eps_span` | Pass blks | `FL` stay `%` | `aff10` `%` | `lin2` `%` | `lane_det` `%` |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `2` | `D_all` | `1` / `4` | `100.0%` | `990.9` (`0.78`) | `5,082,814` | `1.0000` | `1.0000` | `0/116` | `62.3%` | `19.0%` | `19.6%` | `100%` / `28.1%` |
| `2` | `D_interior` | `1` / `4` | `100.0%` | `617.3` (`0.87`) | `9,415,754` | `0.9999` | `1.0000` | `0/116` | `58.7%` | `17.5%` | `19.8%` | `100%` / `28.9%` |
| `2` | `D_leading` | `1` / `4` | `100.0%` | `373.5` (`1.52`) | `12,238,043` | `0.9999` | `1.0000` | `0/116` | `68.2%` | `27.6%` | `29.3%` | `0.0%` |
| `2` | `D_open_int` | `1` / `4` | `100.0%` | `207.4` (`0.21`) | `3,482,549` | `0.9998` | `0.9999` | `0/116` | `60.5%` | `11.6%` | `12.2%` | `97.9%` / `25.6%` |
| `3` | `D_all` | `1` / `4` | `100.0%` | `61.7` (`2.75`) | `9,391,193` | `0.9999` | `0.9999` | `0/116` | `58.7%` | `17.5%` | — | `100%` / `29.4%` |
| `3` | `D_interior` | `1` / `4` | `99.6%` | `36.3` (`2.64`) | `12,346,161` | `0.9998` | `0.9999` | `0/116` | `60.0%` | `19.8%` | — | `100%` / `30.1%` |
| `3` | `D_open_int` | `1` / `4` | `99.4%` | `12.6` (`0.71`) | `4,405,672` | `0.9993` | `0.9998` | `0/116` | `59.3%` | `12.0%` | — | `98.3%` / `27.8%` |
| `4` | `D_all` | `1` / `4` | `45.0%` | `3.6` (`8.34`) | `12,342,357` | `0.9995` | `0.9999` | `0/116` | `60.0%` | `19.9%` | — | `100%` / `54.6%` |
| `4` | `D_interior` | `1` / `4` | `31.0%` | `2.2` (`10.45`) | `14,021,552` | `0.9994` | `0.9999` | `0/116` | `69.0%` | `20.4%` | — | `100%` / `64.3%` |
| `4` | `D_open_int` | `1` / `4` | `29.3%` | `0.7` (`2.60`) | `5,009,135` | `0.9978` | `0.9997` | `0/116` | `62.4%` | `13.0%` | — | `98.6%` / `71.5%` |

*(Across all `60` `(k, domain, q)` cells on held-out and `60` on train: **`0 / 116` held-out** and **`0 / 117` train** blocks pass the rank-chart gate.)*

**Claude's Benford hypothesis confirmed qualitatively, yet insufficient:** At $k = 2$, restricting to interior digits (`L[i]` digit) lowers multiplicity CV from `1.52` (`D_leading`) to `0.87` (`D_interior`) and `0.21` (`D_open_int`). Yet `eps_dom >= 0.9978` everywhere because: (a) mean multiplicity at $k = 2, 3$ is `12.6..990.9` with `±21%..±275%` bucket-width jitter causing cumulative linear offset drift; (b) `3.5M–14.9M` intervening non-numeric rows (`"12\"" < "120"`, `"12:" > "129"`) fracture the numeric span; (c) at $k = 4$, `55%–79%` of the $10^4$ decimal contexts are missing; and (d) unbiased mod-10 affine feedback reaches only `11.6%–20.4%` on `D_all`/`D_interior`/`D_open` (essentially uniform decimal noise on Open-retained digits!).

### 3.2 Actual First-Return Induction (`data/heldout_exp2_induction.tsv`, `1,392 / 1,392` exact)

| $k$ | Domain | Subsection | Excursions | Exit rate (`<= 50%`) | Net Open NR (`% Open`) | Split-adj (`% Open`) | Open splits | Distinct words | Total bands | Multi-band net (`% Open`) |
|---:|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `2` | `D_all` | `B_00` | `4,091,697` | **`98.74%`** | `3,228,368` (`23.87%`) | `21.30%` | `5,460,788` | `421,337` | `1,087,426` | `8.48%` |
| `2` | `D_interior` | `B_00` | `2,962,962` | **`99.23%`** | `2,210,277` (`16.34%`) | `15.48%` | `4,003,349` | `234,672` | `710,307` | `5.96%` |
| `3` | `D_all` | `B_00` | `2,965,443` | **`98.65%`** | `1,900,374` (`14.05%`) | `12.34%` | `4,365,121` | `264,946` | `605,406` | `5.41%` |
| `3` | `D_interior` | `B_00` | `1,670,464` | **`99.10%`** | `1,328,007` (`9.82%`) | `9.30%` | `2,129,289` | `145,240` | `396,786` | `4.02%` |
| `4` | `D_all` | `B_00` | `1,683,706` | **`98.99%`** | `1,125,428` (`8.32%`) | `7.35%` | `2,399,984` | `185,851` | `364,892` | `3.35%` |
| `4` | `D_interior` | `B_00` | `783,916` | **`98.69%`** | `789,588` (`5.84%`) | `5.64%` | `884,114` | `102,623` | `183,391` | `3.51%` |
| `2` | `D_all` | `B_end0` | `4,157,736` | **`87.46%`** | `2,906,846` (`21.49%`) | `19.44%` | `5,482,337` | `377,477` | `1,101,758` | `7.81%` |
| `4` | `D_interior` | `B_end0` | `855,841` | **`82.83%`** | `710,618` (`5.25%`) | `5.08%` | `991,916` | `98,269` | `191,546` | `3.23%` |

Because one-step numeric continuation is only `58.7%–69.0%` (mean remaining digit span `2.4–3.2` bytes), **`98.7%–99.2%`** of all excursions exit the numeric region before ever hitting `"00"` (and `82.8%–87.6%` exit before hitting even the 10%-dense `"*0"`), while fragmenting into `183K–1.09M` induced bands and `0.88M–5.48M` interior Open-word splits.

## 4. Stage 3 Disposition & Next Direction

- **Stage 3 (`§12.3` / `§7.3`):** **STOPPED BEFORE PAID CONSTRUCTION.** Neither fixed-format context-readable clocks nor complete-context numeric rank-charts/transducers survive Stage 2 on held-out Wikidata.
- **Concrete architectural insight for 10 GB/s:** Our census exposes where the **`8.49M` unique (`U_1`) thin-run `OpenCells` visits** (identified in `open-selective-contraction/RESULTS.md`) actually live: **36-byte RFC-4122 claim GUIDs alone (`3.67%` of bytes) account for `28.3%` of all non-repeat `OpenCells` visits (`3.83M / 13.48M`) at `1.00 B/visit`**, and interior digit runs (`8.86%` of bytes) account for another **`25.5%`** (`3.44M`). Because GUIDs are 128-bit random hex strings, no compact arithmetic or dictionary law can generate their bytes without reading them from the BWT column; accelerating those `28.3%` visits requires reducing per-visit memory/dispatch/MLP cost on the retained graph itself (or multi-step superalphabet / k-step bulk emission over high-entropy hex/digit sectors), not context-clock or numeric-transducer shortcuts.
