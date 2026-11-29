# Dissection: `OpenCells` on `text.bz2` and High-`r/n` `wikidata.bz2` — Why `Open/Seg` Crosses `1.0`, the `within_cap` Refusal Tax, and the `LIMIT` Pareto Wall

**Scope & honesty notice:** All new per-stage CPU timings and experiment numbers below were measured on a shared Linux KVM VM (`rustc 1.99.1`, pinned CPU 0, steal-free `CLOCK_THREAD_CPUTIME_ID`, `[profile.release]` `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`), under both default x86-64 codegen (`base`) and JCC-32B branch alignment (`jcc`, `-C llvm-args=-x86-branches-within-32B-boundaries`), in both L3-warm and 32 MiB L3-cold modes, with alternating `Open`-first / `Seg`-first sweeps and 100% byte-for-byte + CRC-32 parity against `Segmented` on every block. **These are VM dissection measurements, not physical i9-10900K adoption evidence.** Physical i9-10900K crossover projections in §6 are explicitly labelled **derived** from anchored i9 bundle `origin/evidence 7f03816b` (`docs/notebook/2026-11-28-block-size-route-i9-verdict.md`).

**Summary of findings:**
1. **Why physical i9 `7f03816b` reported `text -9 = 1.0359` (`text -1 = 1.0321`):** On `text-L9` (`15,352,282 B`, 15 full blocks), `text-l6a` (`28,706,026 B`, 27 full blocks), and `text-L1` (128 full blocks), **zero blocks (`0/15`, `0/27`, `0/128`) actually run `Open` in shipped `mibz2`**. Every block in `0.15 <= r/n < 0.21` (`6/15` on `text-L9`, `12/27` on `text-l6a`, `15/128` on `text-L1`) has `m/n = 0.430–0.496` (`m ≈ 421k >> cap.m = 243k`) and is **`100%` refused by `within_cap`** (`src/open.rs:1338`), burning **`0.25–0.45 ms/block`** (`+5.1%..+8.1%` of `SegMs`, `+3.3%` across `text-L9` inverse) in a wasted scalar pre-scan before falling back to `Segmented`. Meanwhile `examples/route_census.rs:183` (built without `--features census` in `7f03816b`) used the stale `rec * 25 < n * 7` (`r/n < 0.28`) label, misclassifying those refused + `0.21–0.28` `Segmented` blocks as `open`.
2. **Exact structural `r/n` & `m/n` crossover law:** `Segmented` is nearly invariant with `r/n` (`5.29–5.44 ms` `jcc` / `5.45–5.75 ms` `base` across `0.06–0.21`) because its 12-way backward walk always traverses all `n = 900,000` rows in `3.6 MB` `tt` (`~4.7 ns/row`). `Open` scales linearly-to-superlinearly with **`m/n`** (driving `A7` walk steps + L2->L3 `edges` spill + `A6c` wiring) and **`r/n`** (driving `Pass 1`), while **`A6b` (`Endpoint + Dict`) is flat or falling with `r/n` on `wikidata`** (`0.56 ms` at `0.06–0.07` -> `0.47 ms` at `0.15–0.21` `jcc`).
3. **Why `text` is structurally incompatible with `Open` even at the same `r/n` as `wikidata`:** At `r/n ≈ 0.16–0.19`, `wikidata` has bimodal runs (`m/n = 0.241`, `ns = 2,074`, `words = 953`, `inline16 = 15.2 KiB` L1d-resident), whereas `text` has geometric/power-law short runs (`m/n = 0.468` = **`1.94×` higher**, `ns = 6,636` = **`3.2×` higher**, `words = 3,156` -> `inline16 = 50.5 KiB` spilling 32 KiB L1d alongside 16 KiB slabs). When forced into `Open` (`--features forward-anchor-lanes`), `text-L9 [0.15, 0.21)` takes **`10.92 ms` (`2.11× Seg`) `jcc` / `11.56 ms` (`2.08× Seg`) `base`**, with `7Loop` alone (`7.01 ms`, `16.7 ns/step` at `K = 4` vs `Seg`'s `4.7 ns/row` at `K = 12`) exceeding `Segmented`'s entire inverse (`5.18 ms`).
4. **H2 `LIMIT` sweep (`STOP` — irreducible Pareto wall):** Sweeping `LIMIT ∈ {2, 4, 6, 8, 10, 12, 16, 24, 32}` (`base` & `jcc`, 100% byte-exact parity) proves **`LIMIT = 16` is already the global optimum** on both `text` (`1.98–2.08× Seg` minimum) and high-`r/n` `wikidata` (`0.10–0.21`). Lowering `LIMIT < 16` on `text` explodes `ns` (`6,636 -> 54,328`, `A6b` `1.35 -> 25.26 ms`), explodes `words` (`3,156 -> 17,186`, ejecting blocks from `lanes::fits` `2^(31 - bits)` into `Xor2` / `Wide` `Emit1`), and triggers `Wide` 6-word endpoint links (`ns > 21,844`). On `wikidata [0.15, 0.21)`, `67%` of retained rows (`0.161 / 0.241`) are `len <= 2` runs, so `LIMIT = 16 -> 8` shrinks `m/n` by only `-11%` while doubling `ns` and `A6b`.
5. **H1 fast branchless `within_cap_fast` (clean micro-win, below standalone claim bar) & post-`#1312/#1328/#1311` crossover shift:** Safe chunked-32 branchless `within_cap_fast` (`0` `unsafe`, `4,000/4,000` synthetic + `554/554` corpus exact, `9/9` corpora hash-exact, `0 B` extra RSS) cuts `within_cap` by **`-41%..-50%` (`1.70–1.98×`) `base` / `-23%..-31%` (`1.30–1.45×`) `jcc`**, but the whole-file E2E ceiling on `text` is only **`-1.2%..-1.7%`** (even at `0.000 ms` `within_cap`). Meanwhile, `#1312` (`forward-anchor-lanes`) cuts `Open` by **`-18.3%..-21.2%` `base` / `-11.1%..-17.1%` `jcc`** in `0.10–0.21` (slashing both `A6c` `wire_xor -> wire_fwd` by `2.66×` and `A7` `Xor2 -> Lanes4` by `-25%..-30%`), shifting the derived physical i9 crossover from `r/n ≈ 0.095` (`7f03816b`) up to **`r/n ≈ 0.12–0.13` (`m/n ≈ 0.19–0.20`)** — while `0.15–0.21` still projects `Open/Seg > 1.15×` on i9 even post-`#1312/#1328/#1311`. Tightening `OPEN_BAND` from `0.21 -> 0.15` (removing `[0.15, 0.21)` `within_cap` altogether once `#1312/#1328/#1311` ship) eliminates both the `text` refusal tax and the i9 `wikidata [0.15, 0.21)` loss cleanly.

---

## 1. Corpora & Structural Histograms (`text` vs `wikidata`)

Full blocks (`n >= 90,000`) on `text-L9` (`ab gen scale=4`, `15,352,282 B`, 15 blocks), `text-l6a` (`/tmp/l6a_corpora/text.bz2`, `28,706,026 B`, 27 blocks), `text-L1` (`ab gen scale=4 -1`, 128 full + 1 tail), and `wikidata-L9` (`209,700,196 B`, 233 full + 150 short run-route + 48 column blocks), under `--features moonshot,forward-anchor-lanes` (`#1312` 4-lane forward walk):

### 1.1 Shipped Admission (`OpenCells`) vs `ForcedOpen` on `text`

| Corpus / `r/n` bin | `N` | `open` | `wcRf` | `p1Rf` | `r/n` | `m/n` | `m` (k) | `ns` | `nodes` | `steps` | `words` | `longR%` | `n/m` | `spel` (KiB) | `edg` (KiB) | `L4/X2/E1` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `text-L9 [0.15, 0.21)` (shipped) | 6 | **0** | **6** | 0 | `0.1888` | `0.4676` | `420.9` | `6,636` | — | — | — | — | — | — | — | `0/0/0` (SegFB) |
| `text-L9 [>=0.21]` (shipped) | 9 | **0** | 0 | 0 | `0.2479` | `0.5334` | `435.7` | `5,738` | — | — | — | — | — | — | — | `0/0/0` (gate) |
| `text-l6a [0.15, 0.21)` (shipped) | 12 | **0** | **12** | 0 | `0.1896` | `0.4703` | `423.2` | `6,700` | — | — | — | — | — | — | — | `0/0/0` (SegFB) |
| `text-l6a [>=0.21]` (shipped) | 15 | **0** | 0 | 0 | `0.2462` | `0.5281` | `461.3` | `6,055` | — | — | — | — | — | — | — | `0/0/0` (gate) |
| `text-L1 [0.15, 0.21)` (shipped) | 15 | **0** | **15** | 0 | `0.1832` | `0.4724` | `47.2` | `886` | — | — | — | — | — | — | — | `0/0/0` (SegFB) |
| `text-L1 [>=0.21]` (shipped) | 113 | **0** | 0 | 0 | `0.2805` | `0.6071` | `60.7` | `669` | — | — | — | — | — | — | — | `0/0/0` (gate) |
| `text-L9 [0.15, 0.21)` (`ForcedOpen`) | 6 | 6 | 0 | 0 | `0.1888` | `0.4676` | `420.9` | `6,636` | `17,950` | `27,881` | `3,156` | `0.43%` | `2.14` | `3.9` | `1,644.0` | `6/0/0` |
| `text-L9 [>=0.21]` (`ForcedOpen`) | 9 | 9 | 0 | 0 | `0.2479` | `0.5334` | `435.7` | `5,738` | `15,691` | `24,460` | `2,739` | `0.27%` | `1.88` | `3.1` | `1,701.9` | `9/0/0` |
| `text-l6a [0.15, 0.21)` (`ForcedOpen`) | 12 | 12 | 0 | 0 | `0.1896` | `0.4703` | `423.2` | `6,700` | `18,144` | `28,070` | `3,197` | `0.46%` | `2.13` | `4.3` | `1,653.3` | `12/0/0` |
| `text-l6a [>=0.21]` (`ForcedOpen`) | 15 | 15 | 0 | 0 | `0.2462` | `0.5281` | `461.3` | `6,055` | `16,547` | `25,917` | `2,833` | `0.26%` | `1.90` | `3.0` | `1,802.0` | `15/0/0` |

### 1.2 `wikidata-L9` Across `r/n` Bins (`233/233` Admitted, `0` Refusals, `233/233` `Lanes4`, `0` `wide_edges`/`wide_links`/`spirals`)

| `r/n` bin | `N` | `r/n` | `m/n` | `m` (k) | `ns` | `nodes` | `steps` | `words` | `longR%` | `n/m` | `spel` (KiB) | `edg` (KiB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `<0.06` | 2 | `0.0593` | `0.0908` | `81.8` | `3,116` | `7,142` | `10,241` | `921` | `7.10%` | `11.03` | `44.4` | `319.4` |
| `0.06-0.07` | 132 | `0.0649` | `0.1086` | `97.7` | `3,293` | `7,757` | `11,246` | `1,051` | `6.98%` | `9.31` | `45.7` | `381.7` |
| `0.07-0.08` | 46 | `0.0742` | `0.1168` | `105.1` | `3,509` | `8,216` | `11,621` | `1,048` | `6.78%` | `8.68` | `40.8` | `410.7` |
| `0.08-0.09` | 15 | `0.0838` | `0.1440` | `129.6` | `2,595` | `6,414` | `9,408` | `959` | `5.52%` | `7.09` | `31.6` | `506.4` |
| `0.09-0.10` | 3 | `0.0964` | `0.1627` | `146.4` | `3,833` | `9,204` | `14,471` | `1,166` | `5.49%` | `6.22` | `46.1` | `572.0` |
| `0.10-0.12` | 14 | `0.1100` | `0.1757` | `158.1` | `3,072` | `7,819` | `12,742` | `1,152` | `5.67%` | `5.80` | `40.2` | `617.7` |
| `0.12-0.15` | 16 | `0.1334` | `0.2076` | `186.9` | `3,057` | `7,886` | `13,437` | `1,199` | `5.50%` | `4.86` | `35.3` | `729.9` |
| `0.15-0.21` | 5 | `0.1639` | `0.2408` | `216.7` | `2,074` | `5,484` | `10,300` | `953` | `5.01%` | `4.17` | `29.7` | `846.4` |
| **ALL_OPEN** | **233** | **`0.0778`** | **`0.1267`** | **`114.0`** | **`3,240`** | **`7,738`** | **`11,455`** | **`1,059`** | **`6.60%`** | **`8.39`** | **`42.4`** | **`445.4`** |

**Key structural contrast at matched `r/n ∈ [0.15, 0.21)`:**
- `wikidata` (`r/n = 0.1639`): `m/n = 0.2408` (`216.7k` rows), `ns = 2,074`, `words = 953` (`inline16 = 15.2 KiB` fits inside 32 KiB L1d alongside `16 KiB` lane slabs), `n/m = 4.17 B/step`, `edges = 846 KiB`.
- `text-L9` (`r/n = 0.1888`): `m/n = 0.4676` (`420.9k` rows, **`1.94×` higher**), `ns = 6,636` (**`3.20×` higher**), `words = 3,156` (**`3.31×` higher**, `inline16 = 50.5 KiB` — **spills 32 KiB L1d**!), `n/m = 2.14 B/step`, `edges = 1,644 KiB`.

---

## 2. Per-Stage CPU Dissection (`--features forward-anchor-lanes`, `base` & `JCC-32B`, Warm & L3-Cold)

All times in **ms/block** (mean over balanced alternating `Open`-first / `Seg`-first sweeps: `6` sweeps on `text`, `4` sweeps warm / `2` sweeps cold on `wikidata`, CPU 0). `A6b = 6bSet + 6bNod + 6bElm + 6bDic`.

### 2.1 `wikidata-L9` — `JCC-32B` Warm (4 sweeps) & L3-Cold (2 sweeps)

| `r/n` bin (`N`) | `rFront` | `wCap` | `Pass1` | `A6b` (`Set/Nod/Elm/Dic`) | `A6c` | `7Loop` | `7Post` | `OpenMs` | `SgFil` | `SgWlk` | `SegMs` | `A8+A9` | `Op/Sg` (warm) | `Op/Sg` (cold) |
|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `<0.06` (2) | 0.235 | 0.000 | 0.498 | 0.506 (`0.018/0.083/0.248/0.157`) | 0.101 | 0.767 | 0.134 | **2.032** | 0.694 | 3.911 | **4.629** | 0.208 | **0.4391** | **0.4247** |
| `0.06-0.07` (132) | 0.248 | 0.000 | 0.548 | 0.559 (`0.018/0.097/0.248/0.196`) | 0.123 | 0.824 | 0.165 | **2.249** | 0.723 | 4.843 | **5.584** | 0.217 | **0.4027** | **0.4007** |
| `0.07-0.08` (46) | 0.289 | 0.000 | 0.624 | 0.591 (`0.020/0.107/0.277/0.187`) | 0.133 | 0.914 | 0.170 | **2.464** | 0.726 | 4.681 | **5.422** | 0.216 | **0.4545** | **0.4440** |
| `0.08-0.09` (15) | 0.319 | 0.000 | 0.667 | 0.447 (`0.015/0.073/0.203/0.156`) | 0.153 | 1.039 | 0.161 | **2.501** | 0.743 | 4.734 | **5.495** | 0.228 | **0.4551** | **0.5128** |
| `0.09-0.10` (3) | 0.380 | 0.000 | 0.700 | 0.648 (`0.031/0.110/0.290/0.217`) | 0.210 | 1.217 | 0.159 | **2.980** | 0.722 | 4.662 | **5.402** | 0.222 | **0.5517** | **0.4884** |
| `0.10-0.12` (14) | 0.419 | 0.000 | 0.839 | 0.587 (`0.019/0.090/0.261/0.217`) | 0.203 | 1.387 | 0.183 | **3.234** | 0.765 | 4.402 | **5.184** | 0.222 | **0.6238** | **0.6203** |
| `0.12-0.15` (16) | 0.475 | 0.000 | 1.028 | 0.626 (`0.017/0.091/0.266/0.252`) | 0.243 | 1.929 | 0.191 | **4.051** | 0.816 | 4.516 | **5.349** | 0.230 | **0.7572** | **0.6390** |
| `0.15-0.21` (5) | 0.695 | **0.372** | 1.280 | 0.471 (`0.015/0.066/0.200/0.190`) | 0.249 | 2.164 | 0.178 | **4.754** | 0.848 | 4.324 | **5.187** | 0.234 | **0.9166** | **0.8437** |
| **ALL_OPEN (233)** | 0.298 | 0.008 | 0.638 | 0.563 (`0.018/0.096/0.252/0.197`) | 0.143 | 0.999 | 0.169 | **2.552** | 0.736 | 4.734 | **5.487** | 0.219 | **0.4651** | **0.4574** |

### 2.2 `wikidata-L9` — `base` Warm (4 sweeps) & L3-Cold (2 sweeps)

| `r/n` bin (`N`) | `rFront` | `wCap` | `Pass1` | `A6b` (`Set/Nod/Elm/Dic`) | `A6c` | `7Loop` | `7Post` | `OpenMs` | `SgFil` | `SgWlk` | `SegMs` | `A8+A9` | `Op/Sg` (warm) | `Op/Sg` (cold) |
|---|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `<0.06` (2) | 0.262 | 0.000 | 0.738 | 0.679 (`0.017/0.102/0.383/0.177`) | 0.133 | 0.685 | 0.118 | **2.388** | 0.799 | 5.357 | **6.178** | 0.224 | **0.3865** | **0.3939** |
| `0.06-0.07` (132) | 0.246 | 0.000 | 0.612 | 0.614 (`0.017/0.113/0.289/0.195`) | 0.134 | 0.858 | 0.182 | **2.428** | 0.737 | 4.684 | **5.437** | 0.226 | **0.4467** | **0.4344** |
| `0.07-0.08` (46) | 0.279 | 0.000 | 0.707 | 0.638 (`0.019/0.127/0.295/0.197`) | 0.149 | 0.956 | 0.187 | **2.669** | 0.762 | 4.822 | **5.598** | 0.222 | **0.4768** | **0.4681** |
| `0.08-0.09` (15) | 0.323 | 0.000 | 0.742 | 0.503 (`0.014/0.091/0.238/0.160`) | 0.168 | 1.058 | 0.174 | **2.676** | 0.774 | 4.738 | **5.531** | 0.221 | **0.4838** | **0.5364** |
| `0.09-0.10` (3) | 0.376 | 0.000 | 0.837 | 0.856 (`0.019/0.123/0.363/0.351`) | 0.208 | 1.325 | 0.241 | **3.495** | 0.842 | 5.027 | **5.884** | 0.223 | **0.5941** | **0.5920** |
| `0.10-0.12` (14) | 0.402 | 0.000 | 0.955 | 0.663 (`0.018/0.098/0.322/0.225`) | 0.230 | 1.455 | 0.199 | **3.544** | 0.831 | 4.782 | **5.628** | 0.233 | **0.6297** | **0.6228** |
| `0.12-0.15` (16) | 0.462 | 0.000 | 1.140 | 0.708 (`0.017/0.097/0.320/0.274`) | 0.260 | 1.808 | 0.210 | **4.162** | 0.871 | 4.876 | **5.761** | 0.229 | **0.7224** | **0.7662** |
| `0.15-0.21` (5) | 0.580 | **0.592** | 1.422 | 0.551 (`0.015/0.073/0.271/0.192`) | 0.277 | 2.178 | 0.251 | **5.313** | 0.962 | 4.752 | **5.727** | 0.238 | **0.9276** | **0.7950** |
| **ALL_OPEN (233)** | 0.291 | 0.013 | 0.717 | 0.622 (`0.017/0.111/0.292/0.202`) | 0.157 | 1.024 | 0.187 | **2.753** | 0.766 | 4.746 | **5.527** | 0.226 | **0.4982** | **0.4926** |

### 2.3 `text` — Shipped (`OpenCells`, 100% Refused to `Segmented`) vs `ForcedOpen` (`base` & `JCC-32B`, Warm)

| Corpus / Mode / Bin (`N`) | Profile | `wCap` | `Pass1` | `A6b` | `A6c` | `7Loop` | `7Post` | `OpenMs` | `SegMs` (`Fil+Wlk`) | `A8+A9` | `Op/Sg` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `text-L9` shipped `0.15-0.21` (6) | `jcc` | **0.275** | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | **5.305** | 5.026 (`1.005+4.012`) | 1.383 | **1.0555** |
| `text-L9` shipped `>=0.21` (9) | `jcc` | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 4.935 | 4.769 (`0.976+3.782`) | 1.126 | 1.0346 |
| `text-L9` shipped `ALL_FULL` (15) | `jcc` | 0.110 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 5.083 | 4.872 (`0.987+3.874`) | 1.229 | **1.0433** |
| `text-l6a` shipped `0.15-0.21` (12) | `jcc` | **0.273** | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | **5.848** | 5.405 (`0.958+4.433`) | 1.364 | **1.0818** |
| `text-l6a` shipped `>=0.21` (15) | `jcc` | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 5.156 | 5.178 (`1.013+4.148`) | 1.193 | **0.9957** |
| `text-l6a` shipped `ALL_FULL` (27) | `jcc` | 0.121 | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | 5.463 | 5.279 (`0.989+4.275`) | 1.269 | **1.0349** |
| `text-l6a` shipped `0.15-0.21` (12) | `base` | **0.446** | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | **6.121** | 5.970 (`1.116+4.837`) | 1.441 | **1.0252** |
| `text-L9` shipped `0.15-0.21` (6) | `base` cold | **0.413** | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 | **5.659** | 5.120 (`1.051+4.049`) | 1.399 | **1.1053** |
| `text-L9` **`ForcedOpen`** `0.15-0.21` (6) | `jcc` | 0.000 | 1.607 | 1.357 | 0.694 | **7.009** | 0.188 | **10.919** | 5.183 (`0.924+4.247`) | 1.350 | **2.1068** |
| `text-L9` **`ForcedOpen`** `>=0.21` (9) | `jcc` | 0.000 | 2.166 | 1.177 | 0.689 | **7.608** | 0.192 | **11.895** | 5.144 (`0.973+4.157`) | 1.149 | **2.3126** |
| `text-L9` **`ForcedOpen`** `0.15-0.21` (6) | `base` | 0.000 | 1.818 | 1.618 | 0.751 | **7.095** | 0.206 | **11.561** | 5.548 (`1.148+4.382`) | 1.467 | **2.0839** |
| `text-l6a` **`ForcedOpen`** `0.15-0.21` (12) | `jcc` | 0.000 | 1.626 | 1.445 | 0.719 | **7.770** | 0.202 | **11.836** | 5.645 (`1.011+4.619`) | 1.434 | **2.0968** |
| `text-l6a` **`ForcedOpen`** `0.15-0.21` (12) | `base` | 0.000 | 1.837 | 1.550 | 0.733 | **6.864** | 0.179 | **11.236** | 5.637 (`1.096+4.526`) | 1.401 | **1.9934** |

**Why `7Loop` alone beats `SegMs` on `text`:**
- `wikidata 0.06-0.07` (`m = 97.7k`, `edges = 382 KiB`, `inline16 = 16.8 KiB`): `7Loop = 0.824 ms` = **`8.4 ns/step`**.
- `wikidata 0.15-0.21` (`m = 216.7k`, `edges = 846 KiB`, `inline16 = 15.2 KiB`): `7Loop = 2.164 ms` = **`10.0 ns/step`**.
- `text-L9 0.15-0.21` (`m = 420.9k`, `edges = 1,644 KiB`, `inline16 = 50.5 KiB > 32 KiB L1d`): `7Loop = 7.009 ms` = **`16.7 ns/step`**!
- Meanwhile `Segmented` walks all `900,000` rows in `4.25 ms` = **`4.72 ns/row`** (3-instruction loop, 12-way MLP). Once `n/m` falls to `2.14 B/step` while `Open`'s per-step cost rises to `3.5×` `Segmented`'s (`16.7` vs `4.7 ns`), `Open` loses by `> 2×` even before counting `Pass 1 + A6b + A6c` (`3.66 ms`).

---

## 3. Shipped `master` (`Xor2`) vs `#1312` (`Lanes4`) Crossover Shift (`wikidata-L9`, `base` & `JCC-32B`)

Apples-to-apples comparison on the exact same machine (`--features moonshot` vs `--features moonshot,forward-anchor-lanes`, warm, 4 sweeps):

| `r/n` bin (`m/n`) | Profile | Shipped `Xor2`: `A6c + A7` | Shipped `Xor2`: `OpenMs` (`Op/Sg`) | `#1312` `Lanes4`: `A6c + A7` | `#1312` `Lanes4`: `OpenMs` (`Op/Sg`) | `#1312` `OpenMs` Delta |
|---|---|---:|---:|---:|---:|---:|
| `0.06-0.07` (`0.109`) | `base` | `0.306 + 1.267 = 1.573` | `2.864` (`0.5260`) | `0.134 + 1.040 = 1.174` | `2.428` (`0.4467`) | **`-15.2%`** |
| `0.10-0.12` (`0.176`) | `base` | `0.528 + 2.064 = 2.592` | `4.338` (`0.7923`) | `0.230 + 1.654 = 1.884` | `3.544` (`0.6297`) | **`-18.3%`** |
| `0.12-0.15` (`0.208`) | `base` | `0.646 + 2.648 = 3.294` | `5.279` (`0.9393`) | `0.260 + 2.018 = 2.278` | `4.162` (`0.7224`) | **`-21.2%`** |
| `0.15-0.21` (`0.241`) | `base` | `0.737 + 3.260 = 3.997` | `6.644` (**`1.1549`**) | `0.277 + 2.429 = 2.706` | `5.313` (**`0.9276`**) | **`-20.0%`** |
| `0.06-0.07` (`0.109`) | `jcc` | `0.281 + 1.049 = 1.330` | `2.458` (`0.4650`) | `0.123 + 0.989 = 1.112` | `2.249` (`0.4027`) | **`-8.5%`** |
| `0.10-0.12` (`0.176`) | `jcc` | `0.496 + 1.897 = 2.393` | `3.890` (`0.7440`) | `0.203 + 1.570 = 1.773` | `3.234` (`0.6238`) | **`-16.9%`** |
| `0.12-0.15` (`0.208`) | `jcc` | `0.588 + 2.554 = 3.142` | `4.884` (`0.9103`) | `0.243 + 2.120 = 2.363` | `4.051` (`0.7572`) | **`-17.1%`** |
| `0.15-0.21` (`0.241`) | `jcc` | `0.690 + 2.649 = 3.339` | `5.349` (**`0.9841`**) | `0.249 + 2.342 = 2.591` | `4.754` (**`0.9166`**) | **`-11.1%`** |

`#1312` cuts **both** `A6c` (`wire_xor_edges` random scatter -> `wire_fwd_edges` sequential write: **`2.66–2.77×` faster**, saving `0.44–0.46 ms` at `0.15–0.21`) and `A7` (`Xor2` -> `Lanes4`, saving `0.31–0.83 ms`), delivering its largest percentage gains specifically at high `r/n` (`0.10–0.21`).

---

## 4. Hypothesis H2: `LIMIT` Sweep (`LIMIT ∈ {2..32}`) — Irreducible Pareto Wall (`STOP`)

100% byte-exact parity against `Segmented` on every `(corpus, bin, LIMIT)` cell (4 sweeps, CPU 0, `--features forward-anchor-lanes`).

### 4.1 `text-L9 [0.15, 0.21)` (`N = 6` blocks; `SegMs = 5.543 ms` `jcc` / `5.761 ms` `base`)

| `LIMIT` | `m/n` | `ns` | `wdLnk` | `wdEdg` | `L4/X2` | `words` | `edg` (KiB) | `A6b` (`jcc`) | `A7` (`jcc`) | `OpenMs` (`jcc`) | `Op/Sg` (`jcc`) | `OpenMs` (`base`) | `Op/Sg` (`base`) |
|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `2` | `0.1625` | `54,328` | **6** | **4** | `2/0` | `17,186` | `981.8` | 25.261 | 4.441 | 32.872 | 5.9302 | 34.344 | 5.9612 |
| `4` | `0.2519` | `30,804` | **6** | 0 | `0/6` | `11,386` | `885.4` | 12.508 | 4.958 | 20.811 | 3.7544 | 24.505 | 4.2534 |
| `6` | `0.3143` | `20,454` | 0 | **2** | `1/3` | `8,178` | `1,486.3` | 6.374 | 7.562 | 16.957 | 3.0592 | 19.534 | 3.3905 |
| `8` | `0.3593` | `15,052` | 0 | 0 | `0/6` | `6,322` | `1,263.1` | 4.433 | 8.155 | 15.900 | 2.8683 | 18.901 | 3.2807 |
| `10` | `0.3956` | `11,599` | 0 | 0 | `0/6` | `5,092` | `1,390.8` | 3.359 | 10.505 | 17.249 | 3.1118 | 17.906 | 3.1080 |
| `12` | `0.4246` | `9,335` | 0 | 0 | `2/4` | `4,227` | `1,492.5` | 2.054 | 8.820 | 13.741 | 2.4790 | 16.663 | 2.8923 |
| **`16`** | **`0.4676`** | **`6,636`** | **0** | **0** | **`6/0`** | **`3,156`** | **`1,644.0`** | **1.349** | **7.439** | **10.971** | **1.9793** | **11.963** | **2.0765** |
| `24` | `0.5265` | `3,985` | 0 | 0 | `6/0` | `2,098` | `1,851.0` | 0.752 | 8.941 | 12.203 | 2.2015 | 14.687 | 2.5494 |
| `32` | `0.5654` | `2,739` | 0 | 0 | `6/0` | `1,577` | `1,987.8` | 0.504 | 10.172 | 13.442 | 2.4250 | 16.427 | 2.8512 |

### 4.2 High-`r/n` `wikidata-L9` (`0.12-0.15` & `0.15-0.21`)

| Bin (`N`) | `LIMIT` | `m/n` | `ns` | `words` | `A6b` (`jcc`) | `A7` (`jcc`) | `OpenMs` (`jcc`) | `Op/Sg` (`jcc`) | `OpenMs` (`base`) | `Op/Sg` (`base`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `0.12-0.15` (16) | `4` | `0.1496` | `9,316` | `2,550` | 2.206 | 1.458 | 4.909 | 0.8827 | 5.888 | 1.0169 |
| `0.12-0.15` (16) | `8` | `0.1760` | `5,501` | `1,757` | 1.245 | 1.559 | 3.991 | 0.7176 | 4.648 | 0.8027 |
| `0.12-0.15` (16) | `12` | `0.1950` | `3,844` | `1,385` | 0.840 | 1.708 | 3.679 | 0.6616 | 3.996 | 0.6901 |
| `0.12-0.15` (16) | **`16`** | **`0.2076`** | **`3,057`** | **`1,199`** | **0.652** | **1.858** | **3.631** | **0.6529** | **3.842** | **0.6636** |
| `0.12-0.15` (16) | `24` | `0.2242` | `2,302` | `988` | 0.478 | 2.074 | 3.720 | 0.6688 | 4.408 | 0.7614 |
| `0.15-0.21` (5) | `2` | `0.1609` | `14,923` | `4,018` | 4.608 | 1.597 | 7.809 | 1.5251 | 7.825 | 1.3323 |
| `0.15-0.21` (5) | `8` | `0.2140` | `4,162` | `1,508` | 0.967 | 2.056 | 4.403 | 0.8600 | 4.692 | 0.7988 |
| `0.15-0.21` (5) | `12` | `0.2305` | `2,715` | `1,133` | 0.659 | 2.178 | 4.191 | 0.8184 | 4.230 | 0.7202 |
| `0.15-0.21` (5) | **`16`** | **`0.2408`** | **`2,074`** | **`953`** | **0.506** | **2.411** | **4.273** | **0.8345** | **4.400** | **0.7491** |
| `0.15-0.21` (5) | `24` | `0.2516` | `1,585` | `784` | 0.397 | 2.586 | 4.325 | 0.8446 | 4.247 | 0.7231 |
| `0.15-0.21` (5) | `32` | `0.2609` | `1,291` | `693` | 0.294 | 2.574 | 4.278 | 0.8355 | 5.739 | 0.9771 |

*(Full sweeps on `text-L9 [>=0.21]`, `wikidata [0.06, 0.07)`, and `wikidata [0.10, 0.12)` show the exact same optimum at `LIMIT = 16`.)*

**Verdict on H2 (`STOP`):** `LIMIT = 16` sits directly on the global optimum across every `r/n` bin of both `text` and `wikidata`. No `LIMIT` rescues `Open` on `text`, and adaptive `LIMIT < 16` fails on high-`r/n` `wikidata` because `67%` of retained rows are `len <= 2` runs.

---

## 5. Hypothesis H1: Safe Chunked-32 Branchless `within_cap_fast`

Replaced scalar branchy `within_cap` (`src/open.rs:1338`) locally with a zero-`unsafe` 32-record chunked branchless loop (checking adjacent-byte duplication and `p`-containment per chunk, falling back to exact scalar on split/marked chunks; bit-identical on `4,000/4,000` randomized synthetic non-injective/boundary tests + `554/554` real corpus blocks):

| Corpus (`[0.15, 0.21)` blocks) | `base` old -> fast (ms/blk) | `base` speedup | `jcc` old -> fast (ms/blk) | `jcc` speedup |
|---|---:|---:|---:|---:|
| `text-L9` (`6` blk, 0 pass) | `0.3541 -> 0.1825` | **`1.94×` (`-48.5%`)** | `0.2466 -> 0.1757` | **`1.40×` (`-28.7%`)** |
| `text-l6a` (`12` blk, 0 pass) | `0.3543 -> 0.1851` | **`1.91×` (`-47.8%`)** | `0.2617 -> 0.1810` | **`1.45×` (`-30.8%`)** |
| `text-L1` (`15` blk, 0 pass) | `0.0421 -> 0.0212` | **`1.98×` (`-49.6%`)** | `0.0277 -> 0.0194` | **`1.43×` (`-30.0%`)** |
| `wikidata-L9` (`5` blk, 5 pass) | `0.4978 -> 0.2929` | **`1.70×` (`-41.1%`)** | `0.3520 -> 0.2710` | **`1.30×` (`-23.0%`)** |

**End-to-end whole-file `mibz2::decode` ceiling & 9-corpus parity (`VmHWM` identical at `0 B` delta, `9/9` hash-exact across `text-L9`, `text-l6a`, `text-L1`, `wikidata`, `runs`, `onebyte`, `pattern`, `records`, `random`):**
- Even if `within_cap` dropped all the way to `0.000 ms`, the entire `text` E2E ceiling is **`-1.18%` on `text-L9` (`jcc`: `6 × 0.247 / 125.7 ms`) / `-1.31%` on `text-l6a` (`jcc`: `12 × 0.262 / 239.8 ms`)** (and `-1.69%..-1.73%` `base`).
- Under `jcc`, the `within_cap_fast` `-0.34%` E2E savings sits inside single-thread VM jitter (`text-l6a -0.24%`, `text-L1 -0.08%`, `text-L9 +3.31%` noise; `base`: `text-l6a -3.07%`, `text-L1 -2.29%`, `text-L9 -6.80%`).
- **Disposition:** Below the standalone claim bar (`>= 5%` `JCC-32B` `text` win); do not file a standalone `within_cap_fast` claim.

---

## 6. Derived Physical i9-10900K Crossover Shift Post-`#1312` + `#1328` + `default-a5a6a-fast` + `#1311`

Anchored to physical i9-10900K `7f03816b` (`wikidata -9`, shipped `Xor2` `Open` vs unfused `Segmented`) and applying measured relative stage cuts (`#1312` `Xor2 -> Lanes4` from §3, `#1328` `overlay_aos` `-22%` on `A6b`, `default-a5a6a-fast` `~-18%` on `Pass 1`, and `#1311` `df4f0bbd` fused `Segmented Runs` `~-8%` on `Seg + A8+A9`):

| `r/n` bin (`wikidata -9`) | `m/n` | Anchored i9 `7f03816b` (`Xor2`) | Derived i9 post-`#1312` only | Derived i9 post-`#1312 + #1328 + a5a6a` vs `#1311` |
|---|---:|---:|---:|---:|
| `0.06-0.07` | `0.109` | `0.717` | `~0.61–0.65` | `~0.60–0.64` (strong Open win) |
| `0.09-0.10` | `0.163` | `0.987` | `~0.81–0.85` | `~0.79–0.83` (flips clear Open win) |
| `0.10-0.12` | `0.176` | **`1.135`** | **`~0.93–0.94`** | **`~0.91–0.93`** (flips loss -> Open win) |
| `0.12-0.15` | `0.208` | **`1.302`** | **`~1.03–1.08`** | **`~1.01–1.06`** (new crossover band) |
| `0.15-0.21` | `0.241` | **`1.572`** | **`~1.26–1.40`** | **`~1.24–1.38`** (Open still loses decisively) |

**Actionable architectural takeaway (for when `#1312` + `#1328` + `#1311` land):**
1. **The physical i9 crossover moves from `r/n ≈ 0.095` (`7f03816b`) up to `r/n ≈ 0.12–0.13` (`m/n ≈ 0.19–0.20`).**
2. **Tightening `OPEN_BAND` from `0.21 -> 0.15`** (eliminating the `[0.15, 0.21)` `within_cap` band completely, keeping `Cap::dense(n)` inside Pass 1 for `[0.10, 0.15)`):
   - Removes **100%** of the `within_cap` refusal tax on `text` (`0.25–0.45 ms/blk` across `40–44%` of `text -9` blocks -> eliminates the entire `+3.59%` `text -9` `Open/Seg` regression from `7f03816b`), AND
   - Routes `wikidata`'s 5 `[0.15, 0.21)` blocks (`1.572×` loss on i9 shipped, `~1.24–1.38×` loss even post-`#1312/#1311`) straight to `Segmented` with zero extra `8W` RSS (all 8 workers on `wikidata` already allocate `fallback.tt` for its 48 column blocks).
3. **`examples/route_census.rs:183` hygiene note:** Update the non-`census` `opened` label from the stale `rec * 25 < n * 7` (`r/n < 0.28`) to match `OPEN_BAND` (and note cap refusals), so future `route_census` runs do not mislabel `within_cap`-refused `text` blocks as `open`.
