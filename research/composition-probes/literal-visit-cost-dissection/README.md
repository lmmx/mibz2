# Why 81.6% of Open's Inverse-BWT Visits Produce Only 10.3% of Output Bytes

**Investigation:** `decoder-composition--literal-visit-cost-dissection`
**Branch:** `research/literal-visit-cost-dissection`
**Base pins:** `origin/master` `8e2cd5509706`, `b95d013c8803` (`research/uc-intermediate/`), `e1a43808` (`research/explorations/compressed-front-end/`)
**Evidence classes:** E0 (exact SHA-256-verified capture counts on `x1` 233 Open blocks & `distinct` 119 full blocks; 13,473 exhaustive primitive small inputs), E1 (calibrated Coffee Lake instruction/slot/port table at `e1a43808` and 0.5.38 Cachegrind traffic ledger `twm-LEDGER.md`), E3 (pinned i9-10900K `MODEL.md` 0.5.38 `10t_direct` stage table: 125.77 ms wall, ~300–306 ms x1). Zero cloud wall timings used as evidence.
**Exclusions honoured:** live W1 angles (`interval-maps`, `return-word-quotients`, `text-order-reconstruction`, `compressed-permutations-residency`, `alternate-factorizations`, `front-fused-construction`, `literal-regime`, `short-context-blocks`) and prior STOPs (`P4` LIMIT knee, `P5` locality duality, `P7` Twins v2, `P8` forward band sim, `P10` row-order prefix reuse, `R8` link-decoder-residency & PK/EF layouts, `R9` CER, `#3878` pull-form literal-pair patch, plain wiring, coalescing literal bands, `rank-gap-streams` B1/B2, `wired-link-encoding`, `radix-inline-wire`, chain fold, `spell-literal-prefix`).

## Executive Answer

1. **Structural cause (exact E0):** A visit `x ∈ R` is literal (`len = 1`) **if and only if `ψ(x) ∈ R`** (Lemma L1). On `x1`, marginal density is `m/n = 0.1239` (train) / `0.1296` (held), yet `P(lit) = 81.99%` / `81.18%` — a **6.62× / 6.27× clustering factor** (`2.25×` above the F/L-bucket density null of `36.40%`). On `distinct`, `m/n = 0.2250` / `0.2235` and `P(lit) = 76.75%` / `77.02%` (**3.41× / 3.45×** clustering; `1.75×` above F/L null `43.81%`).
   - **What those bytes actually are:** **54–56% of ALL literal visits are ASCII digits `'0'..'9'`** (`97.5%` of all digits in `x1` and `98.3%` in `distinct` are literal visits!), and the next top bytes are hex digits (`a-f`, `A-F`, `-`). Sample long literal streaks are **40-byte SHA-1 hashes** (`"hash":"cbff8d4b..."`), **38-byte UUIDs** (`9$0EF8A40C-...`), numeric QIDs/timestamps, and rare multilingual descriptions (`distinct`).
   - **Two distinct sub-populations:**
     - `max_lcp <= 3` (**27.8% `x1`, 25.2% `distinct`**): genuinely unique / high-entropy local contexts where `98.3%` transition `lit -> lit`.
     - `max_lcp >= 16` (**43.1% `x1`, 43.1% `distinct`**): **long repeated substrings occurring 2–16×** (e.g. `lcp = 136..631`, 40 B SHA-1 hashes) whose `L`-run width is `<= 16`, so Open's `LIMIT = 16` rule leaves every byte retained. Crucially, **97.1% (`x1` train) / 98.4% (`x1` held) / 98.6% (`distinct` train) / 98.5% (`distinct` held)** of `K >= 16` greedy pure-literal repeats share the **exact same predecessor byte `L`** across copies!

2. **Visit count vs elapsed time vs output bytes (`0.5.38`, `10t_direct`, `x1` 233 Open blocks):**

| Visit class | Visits (`m = 26.57M`) | Output bytes (`n = 209.7M`) | Attributed lane-pool time (`x1 ms`) | Share of lane pool (`137.1 ms`) | Share of whole call (`308.4 ms`) | Attributed cost (`ns/visit` = `ns/B` for lit) |
|---|---:|---:|---:|---:|---:|---:|
| Literal (1 B) | **81.58%** (21.67M) | **10.34%** | **67.25 ms** | **49.0%** | **21.8%** | **3.10 ns/v (3.10 ns/B)** |
| Short (2–16 B, mean 5.51) | 11.99% (3.19M) | 8.38% | 14.07 ms | 10.3% | 4.6% | 4.41 ns/v (0.80 ns/B) |
| Long (>16 B, mean 99.79) | 6.43% (1.71M) | 81.29% | 24.60 ms | 17.9% | 8.0% | 14.40 ns/v (0.14 ns/B) |
| Arena + eliminate (thick only) | — | — | 31.20 ms | 22.8% | 10.1% | — |
| Non-lane (Huffman, MTF core, FT, CRC/RLE1/stores, magic, fallback) | — | — | — | — | 65.7% (202.5 ms) | — |

   - Literal visits cost **22× more per output byte** than long words (`3.10` vs `0.14 ns/B`), yet account for **49.0%** (not 81.6%) of the lane pool and **21.8%** of the whole call. Directly deleting one literal visit from `chase + short spell` saves **`1.71 ns`** (`1.10 + 0.61`, `37.0 ms x1` total; `2.17 ns` realistic w/ wire+queue share).
   - **Traffic cliff (`twm-LEDGER.md`, 2 MiB L3 share):** literal visits drive **~376 MB ×4 (39.0%)** of the `+963.5 MB ×4` write-miss cliff (`OutQ16` ~157 MB + `edges` ~114 MB + `tape memset` ~105 MB).

3. **Exact per-instruction Coffee Lake footprint (`e1a43808` `sim/tables/cfl.tsv`):**
   - `front (ranks.rs)`: ~2–3 slots/lit inside an issue-bound loop (35 slots/lit).
   - `seal`: **0 dictionary slots, 0 tape bytes**; only `1/88.5` of a maximal literal `Band(u64)` (`1/47` Open band).
   - `wire_fwd_edges_aa`: `fill_fwd_8` = **0.50 slot/row** (`VPMOVZXWD` 2 slots + `VPOR` 1 + `VMOVDQU` 1 per 8 rows) + `1/47` band dispatch/stall (`~0.58 ns/lit`).
   - `chase` (`run_out_u16_v2_fast`): `MOV r32,[m32]` + `SHR` + `AND` + `MOV [m16],r16` = **4–5 slots/hop** (MLP/latency-bound at **1.10 ns/hop = 5.4 cyc** over ~442 KiB `links` > 256 KiB L2).
   - `spell_inline_long_avx2`: `MOVZX` (`u16` code) + `MOVZX` (`widths[w]`) + `CMP/JE` + `MOVDQU` load (16 B) + `MOVDQU` overlapping store (**16 B written for 1 output byte!**) + 2 `ADD`s + branch = **~8–9 slots, 2.98 cyc (0.61 ns)**.
   - Total per literal byte: **~19–22 dynamic insns, 8 B intermediate written (`OutQ16` 2B + `links` 4B + `tape` 2B), 16 B overlapping output store**.

4. **Necessary vs representational vs amortisable work:**
   - **Algorithmically necessary (given `L, p`):** **0 extra bits** beyond `(L, p)`. Given Open's retained set `R` and the `lit` mask, `ψ` is strictly monotone on every literal `F`-bucket (Lemma L2), so its **exact combinatorial self-information is only `0.578 b/lit` (`x1` train) / `0.621` (`x1` held) / `0.681` (`distinct` dev) / `0.670` (`distinct` held)** — versus Open's **`32.00 b/lit`** in `links` (`17.3` ptr + `14.7` code, a **>50× bloat** on the map alone, **18.8×–22.8×** even including `0.83–1.02 b/lit` for the `lit` mask!).
   - **Pure representation overhead:**
     - `code` field in `links` (`14.7` bits) and `page_bytes` (`u16`, 2 B) and `widths[w]`/`slots[w]` lookups: for literal visits the emitted byte **is literally `F[x]`** (preserved by `edited_length`).
     - `OutQ16` chunking (`344 KiB` alloc vs `211 KiB` payload) and `16 B` overlapping `spell` stores.
     - Note `R8` (`link-decoder-residency`) already closed `Links -> Output` via `m` probes (`17.80 ms > 15.27 ms` room at zero misses), and `wired-link-encoding` closed 3B/18-bit links (`+0.37–0.82 ns/hop` rebuild cost).
   - **Amortisable / spatial structure (verified E0):**
     - **Thin `L`-run purity:** **99.81% (`x1` train) / 99.78% (`x1` held) / 99.72% (`distinct` dev/held)** of literal visits lie in thin `L`-runs where **every row** of the run is literal!
     - **Row-order `R` purity:** `335` (`x1`) / `538` (`distinct`) contiguous literal runs per block (mean **272–289** literal visits/run); **`links` 64 B lines** are **78.0% / 76.8% all-literal** (`73.4% / 73.7%` `distinct`) vs only **9.3%** of tour-order page-tape 64 B lines (**90.7% mixed**).
     - **Band widths:** **85.3% (`x1`) / 86.0% (`distinct`)** of literal visits lie in maximal literal bands of width `>= 64` (mean `92.2–93.6` visits/band).
     - **Monotone `q_c` contiguity:** **99.36% (`x1`) / 99.33% (`distinct`)** of adjacent literal pairs in the same `F`-bucket have `dq == 1` (`H(dq) = 0.089–0.095 b/pair`); `dr == 1` holds for **39.3% / 37.0%**, and `dr > 1` gaps skip mostly other-`F` literal rows (**84.4% / 80.0%**).
     - **12-segment chase imbalance:** equal hop counts, but output bytes vary **56.9× (p50) / 68.7× (p90)** on `x1` (**18.7×** on `distinct`) because segment literal fractions span `20.6%–99.5%`!

## Oracle Repetition Ceilings & Evaluated Candidate: Rigid `dr==1` Contraction (`STOP`, sub-bar)

Oracle greedy pure-literal repeats (`L >= K` inside literal streaks, scaled to 26.57M `x1` / 24.02M `distinct` visits):

| Threshold | `x1` train (`g1.71` / `g2.17` ms) | `x1` held (`g1.71` / `g2.17` ms) | `distinct` held (`g1.71` / `g2.17` ms) |
|---|---:|---:|---:|
| `K >= 16` | 13.95% `m` (`6.34` / `8.04`) | 15.23% `m` (`6.92` / `8.78`) | 9.68% `m` (`3.98` / `5.04`) |
| `K >= 12` | 16.50% `m` (`7.50` / `9.51`) | 17.93% `m` (`8.15` / `10.34`) | 10.82% `m` (`4.45` / `5.64`) |
| `K >= 8` | 22.67% `m` (`10.30` / `13.07`) | 24.78% `m` (`11.26` / `14.28`) | 15.38% `m` (`6.32` / `8.02`) |

**Candidate tested (non-oracle, no `sa`/`lcp`):** *rigid `(all-lit, same-F, dr==1)` interval contraction* (`W_min = 3, max_len = 16` inline16 with restart, avoiding `9.6 ns` `LONG` exits and hash interning), exploiting Lemma L5 (`q_c[a+w-1] - q_c[a] == w-1 ⇔ dr==1`). Forecast frozen in [FROZEN_FORECAST.md](FROZEN_FORECAST.md) before reading `HELD`.

- **Independent exactness check:** passed **byte-for-byte `T` and exact visit delta** on `x1` blk 0, `distinct` blk 0 (`W = 2, 3, 4`), plus independent re-implementation on **5/5 `x1 HELD`** and **5/5 `distinct HELD`** blocks.
- **Result vs frozen `9.80 ms x1` bar (all-in constructor-first):**

| Split (`W_min = 3, max_len = 16+restart`) | Removed `%m` | New words/blk (`+inline16`) | `g1.71` / `g2.17` | `ns_cost` (no scan) | `net(g1.71)` scan `0.00 / 0.08 / 0.20` | `1.3×(0.08)` | Verdict |
|---|---:|---:|---:|---:|---:|---:|---|
| `x1` TRAIN (117 blk) | 26.46% | 1,798 (`+29.8 KiB`) | 12.02 / 15.26 | 6.06 | `5.96 / 3.83 / 0.65` | `+1.37` | **STOP (sub-bar)** |
| `x1` HELD (116 blk, indep.) | 27.60% | 1,898 (`+31.5 KiB`) | 12.54 / 15.91 | 6.13 | `6.41 / 4.28 / 1.09` | `+1.80` | **STOP (sub-bar)** |
| `distinct` DEV (60 blk) | 20.61% | 3,996 (`+66.3 KiB`) | 8.46 / 10.74 | 5.81 | `2.65 / 0.73 / -2.15` | `-1.57` | **STOP (regresses)** |
| `distinct` HELD (59 blk, indep.) | 20.05% | 3,986 (`+66.2 KiB`) | 8.24 / 10.45 | 5.75 | `2.48 / 0.56 / -2.32` | `-1.74` | **STOP (regresses)** |

Additional uncharged costs reinforce the STOP: `inline16` grows from `26.7 KiB` (L1d-resident) to **`58 KiB` (`x1`) / `93 KiB` (`distinct`)**, `bits + codebits` reaches **31 bits** (1 bit below `u32` overflow), and `edited_length` would require updates for contracted runs of `>= 4` identical bytes.

## Exhaustive Small-Input Validation

[validate_bounds.py](validate_bounds.py) verified Lemmas **L1–L6** with **0 errors** across **13,473 primitive cases** (9,984 binary `n = 1..12`, 3,225 ternary `n = 1..7`, 264 synthetic `n = 20..200` including `0x00` RLE1 runs, 2–17× repeated 40 B hashes, primary-in-thick-strip) and confirmed **332 periodic cases** are cleanly rejected (non-single-cycle).

## Artifacts & Replay

- `dissect_e0.py`, `dissect_deep.py`, `dissect_why_necessary.py`, `dissect_repeats_and_bounds.py` — E0 capture dissection (`TRAIN`/`DEV`).
- `attribute_0538.py` — reconciled `0.5.38` stage & `e1a43808` CFL instruction attribution.
- `check_same_l_contraction.py`, `price_rigid_intervals.py`, `price_rigid_intervals_v2.py` — constructor-first screen (`v2` fixes the `max_len=16` restart bug; `v1` kept append-only).
- `validate_bounds.py` — exhaustive small-input validator for L1–L6.
- `FROZEN_FORECAST.md` — pre-`HELD` frozen forecast.
- `refute_and_heldout.py` — independent re-implementation, exactness check, and `HELD` verification.

Replay (with `UC_DATA` pointing at `x1`/`distinct` captures matching `b95d013c8803:research/uc-intermediate/captures/*.sha256`):
```sh
/usr/bin/python3 research/composition-probes/literal-visit-cost-dissection/validate_bounds.py
/usr/bin/python3 research/composition-probes/literal-visit-cost-dissection/attribute_0538.py
UC_DATA="$W/data" /usr/bin/python3 research/composition-probes/literal-visit-cost-dissection/refute_and_heldout.py
```

## Decision & Next Question

**STOP (no candidate admitted to native build).** Neither `K >= 16` nor `K >= 12` repeated pure-literal stretches reach the `9.80 ms x1` bar even at zero constructor cost (`6.9–8.2 ms x1` at `g1.71`), and non-oracle rigid `dr==1` interval contraction (`W_min = 3, max_len = 16+restart`) yields only `+1.09..+4.28 ms x1` on `x1 HELD` (`+1.80` at `1.3×` bookkeeping) and regresses `distinct HELD` (`-2.32..+0.56 ms`). The binding cost is the combination of (a) `~28%` genuinely high-entropy unique literal contexts (`max_lcp <= 3`) and (b) discovery + `inline16` L1d spill on `W >= 3` intervals. A reopening requires a mechanism outside `R`'s per-visit loop and outside the closed W1/STOP families that lowers the `~3.10 ns/B` cost of unique digit/hex literals **without** adding a per-row lookup or overflowing `32 KiB` L1d.
