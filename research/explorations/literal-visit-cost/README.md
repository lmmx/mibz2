# Empirical Anatomy of Literal Visits in Open's Inverse-BWT Decoder

**Scope:** Branch-only empirical investigation (`research/literal-visit-cost`). No i9 dispatch, no heavy CI, no production merge, no re-running of closed copy schemes under new names.

**Pins & Inputs:**
- Baseline decoder source: `origin/master` `8e2cd5509` (0.5.38 + `#4027`).
- Campaign captures/cost model: `b95d013c8803a65014a7b84bb305a2fd3fc3c377` (`research/uc-intermediate/`). Frozen materiality bar: **9.80 ms x1 net** (3% of 125.77 ms wall at 0.385 ms wall / x1 ms).
- Calibrated Coffee Lake instruction model: `e1a43808c12b5fd9e3b2947037d727cb35fcbc10` (`research/explorations/compressed-front-end/sim/tables/cfl.tsv`).
- Corpora (all SHA-256 verified against `research/uc-intermediate/captures/*.sha256` before analysis):
  - `x1` (`wikidata.bz2`, `11,854,933 B`, 233 Open blocks): train `ord < 117` (117 blocks), held `ord >= 117` (116 blocks).
  - `distinct` (`wikidata-distinct.bz2`, 119 full blocks): dev `ord % 50 == 0` (60 blocks), held `ord % 50 == 25` (59 blocks).
  - `repo_text` (non-Wikidata control: repo `src/**/*.rs`, `docs/**/*.md`, `frontier/*.md` compressed with `bzip2 -9`): 33 Open-admitted blocks.
  - `synth_uuid` (synthetic random-UUIDv4 + random SHA-1 + JSON boilerplate control): 13 Open-admitted blocks.
- Held-out discipline: all exploratory dissection, entropy checks, and mechanism bounds were run on `x1` train + `distinct` dev only; `x1` held and `distinct` held were evaluated once at the end in `scripts/wave3_cfl_and_freeze.py`.

## Exclusions (live W1 angles & prior STOPs — not re-run)

Checked against `b95d013c8803:research/uc-intermediate/waves/W1/workflow.js`, `model/MODEL.md` §6, `frontier/dead-ends.tsv`, and `e1a43808:CLOSED.md`:
- Live W1 angles (`interval-maps`, `return-word-quotients`, `text-order-reconstruction`, `compressed-permutations-residency`, `alternate-factorizations`, `front-fused-construction`, `literal-regime`, `short-context-blocks`) and concurrent sibling holds (`decoder-composition--literal-visit-cost-dissection`, `explore--literal-visit-lower-bounds`).
- Closed literal/copy/encoding mechanisms: literal-pair contraction / monotone plain wiring (`dead-ends.tsv:250-251`), coalescing literal bands (`:252`), chain fold, `LIMIT < 16` (`LIMIT 1 -> 0` / `2 -> 1`, 8.26x construction), `residual-visit-contraction` (`F2` / `V1` / `V3`), `OutQ32`, `direct-literal-4lane-emit` / `spell-literal-prefix` (`:35`), `CSP` class-split page spelling (`pic-DECISION.md`), `wired-link-encoding` (`:278`), `chase-lane-drain` (`:272`), `packed-pair-walk-l3` (`:135`), `iterated-open-contraction` (`:104`), `implicit-first-link` (`:137`), `rank-gap-streams` (`:240`), `fenced-prefix-links`, `#4010` twin copies, `LZ77` / `F2` copy parse, backward LF wire + reverse chase, `literal-gap-packets` (`#3980`), `suffix-quota-links` (`#4017`).

---

## 1. Why 81.6% of visits account for only 10.3% of output bytes

It is **two compounding effects** — one in the numerator (Wikidata's unique cryptographic/UUID literals) and one in the denominator (Open's `LIMIT=16` collapsing repeated JSON boilerplate into large `LONG` words):

| Corpus | Blocks | `n/m` | `lit` % of `m` | `lit` % of `n` | `long` % of `m` | `long` % of `n` | `len 33-64` % of `lit` | Mean lit streak | Rows / lit band | `links` KiB/blk | Lit-only 64B lines |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `x1` train | 117 | 8.07 | **81.99%** | **10.15%** | 6.41% | **81.83%** | **53.23%** | 9.12 | 92.2 | 435.4 | 77.97% |
| `distinct` dev | 60 | 4.44 | **76.75%** | **17.27%** | 5.20% | **61.64%** | **47.94%** | 6.11 | 93.6 | 790.9 | 73.36% |
| `repo_text` | 33 | 1.52 | **77.87%** | **51.18%** | 0.27% | 5.66% | **1.57%** | 4.52 | 72.7 | 2,284.4 | 71.36% |
| `synth_uuid` | 13 | 3.05 | **97.61%** | **32.05%** | 2.38% | 67.94% | **99.93%** | 40.98 | 3,121.0 | 1,136.6 | 97.58% |

On real prose/code (`repo_text`), Open also has 77.9% literal visits, **but** they produce 51.2% of output bytes because Open cannot collapse prose into 100-byte `LONG` words (`long` is 0.27% of visits, 5.66% of bytes). On Wikidata, `LIMIT=16` collapses repeated JSON structure into `LONG` words averaging **103.1 B/visit** (`x1` train) / **52.7 B/visit** (`distinct` dev), leaving 1-byte literal visits — dominated by **unique UUIDs and SHA-1 hashes** — as 82% / 77% of `m` while accounting for only 10.2% / 17.3% of bytes.

### Exact literal streak composition (`x1` train vs `distinct` dev)

| Category | `x1` train streaks (uniq) | `x1` train % of `lit` (`% of m`) | `x1` uniq % | `distinct` dev % of `lit` (`% of m`) | `distinct` uniq % |
|---|---:|---:|---:|---:|---:|
| `stmt_uuid` (`[0-9]*$UUIDv4`) | 111,256 (111,256) | **41.06%** (**33.66%**) | **100.0%** | **25.84%** (**19.83%**) | **100.0%** |
| `other_lt33` | 453,278 (146,553) | 21.92% (17.97%) | 50.6% | 24.61% (18.89%) | 49.0% |
| `hex_lt33` | 199,411 (38,887) | 12.42% (10.18%) | 26.4% | 9.84% (7.56%) | 32.9% |
| `digits_all` | 375,048 (84,768) | 12.28% (10.07%) | 37.8% | 17.43% (13.38%) | 30.8% |
| `sha1_40` (40 hex chars) | 21,974 (8,580) | **8.22%** (**6.74%**) | 39.0% | **18.27%** (**14.02%**) | 65.2% |
| `other_hex_33+` | 6,496 (2,132) | 2.17% (1.78%) | 32.4% | 0.81% (0.62%) | 51.6% |
| `prose_33+` | 4,824 (2,627) | 1.91% (1.57%) | 54.8% | 2.32% (1.78%) | 80.5% |
| `uuid36` | 38 (34) | 0.01% (0.01%) | 89.5% | 0.87% (0.67%) | 89.9% |

**Compressed-stream entropy proof (`wikidata.bz2`, all 233 Open blocks):**
- Unique `stmt_uuid` (212,410 streaks × **127.6 bits** empirical per-position entropy; 4.2 bits/char on random hex nibbles, 0.0 on the 4 dashes, 0.6 on version `'4'`, 2.5 on variant `[89AB]`): **`27,103,516` bits = `28.6%`** of the ENTIRE `11,854,933 B` (`94,839,464`-bit) compressed file (even including the 198 small non-Open blocks in the denominator).
- Unique `sha1_40` (~21,474 unique streaks × **159.8 / 160 bits**): **`3,431,545` bits = `3.6%`** of the entire compressed file.
- **Combined: `32.2%` of all compressed bits in `wikidata.bz2` are pure random UUID/SHA-1 entropy inside literal visits.**

---

## 2. Distribution of work by repetition, width, physical layout, and dependency depth

### 2.1 Repetition / LCP anatomy (oracle `max(lcp[r], lcp[r+1])`)
Literal visits are sharply **bimodal** (`x1` train; `distinct` dev in parentheses):
- **`lcp < 8` (unique/random core):** **53.0%** of `lit` (`49.9%` `distinct`) — `74.3%` have `L`-run width `w = 1`.
  - `stmt_uuid`: `50.7%` at `lcp == 3`, `42.8%` at `lcp 4..7`.
  - `sha1_uniq`: `63.9%` at `lcp == 3`, `22.6%` at `lcp 4..7` (`9.8%` at `lcp == 2`).
- **`lcp 8..15`:** `3.9%` (`7.0%`).
- **`lcp >= 16` (sub-LIMIT repeated context):** **43.1%** of `lit` = **35.3% of ALL `m`** (`43.1%` lit / `33.1%` `m` `distinct`).
  - `lcp >= 64`: **33.0%** of `lit` (`27.0%` `distinct`), of which **`92.1%`** have `L`-run width `w >= 2` (`w = 9..16`: **46.6%** on `x1` train!).
  - **`sha1_rep`**: **100.0%** have `lcp >= 64` (`99.9%` `distinct`) — repeated 40-byte SHA-1 hashes occurring `2..16` times inside repeated JSON reference blocks (e.g. `lcp=647, rw=10, mult16=10`). Because `LIMIT = 16`, Open keeps every copy at every byte.
  - Inside `lit` with `lcp >= 16` (`4,606,693` rows on `x1` train), **88.6%** (`4,082,110` rows, `31.3%` of all `m`) have forward multiplicity `2..16` (only `7.8%` have `rw == 1`).

### 2.2 Band & queue width
- **Thin-run width `L[x]`** (`x1` train): `lit` is `45.9% w=1`, `12.0% w=2`, `10.9% w=3-4`, `11.6% w=5-8`, `19.7% w=9-16` (vs `short`: `17.9% w=1`, `38.8% w=9-16`).
- **Maximal literal bands (row order, queue-rank contiguous):**
  - `x1` train: `990.7` bands/blk, mean width **`92.24` rows**; bands of width `>= 65` hold **`84.97%`** of all literal visits!
  - `distinct` dev: `1,659.7` bands/blk, mean width **`93.63` rows**; bands of width `>= 65` hold **`85.81%`** of all literal visits!
  - **Queue monotonicity verified exact:** `10,644,905 / 10,644,905` (`x1` train) and `9,286,110 / 9,286,110` (`distinct` dev) adjacent literal pairs inside the same `F`-bucket satisfy strict monotonicity.
  - Inside maximal literal bands, **`39.55%`** (`x1`) / **`37.21%`** (`distinct`) of adjacent pairs map to contiguous `R`-ranks (`nxt_rank[i+1] == nxt_rank[i] + 1`), and **`34.08%`** / **`29.95%`** map to the same literal band (2-step closure).
- **Info-theoretic queue-index bits:** `sum_a thin[a]*log2(thin[a])` = **`11.64 bits/visit`** (`x1` train) / **`12.35 bits/visit`** (`distinct` dev), vs `m*log2(m)` = `16.83` / `17.64` and Open's `32.00`-bit link.
- **`OutQ16` chunk overhead:** `x1` train allocates **`340.8 KiB/blk`** for **`217.7 KiB/blk`** payload (`1.565x`, `123.1 KiB/blk` waste across `85.5` active bytes); `distinct` dev allocates **`537.1 KiB/blk`** for **`395.5 KiB/blk`** (`1.358x`, `141.6 KiB/blk` waste across `96.1` active bytes).

### 2.3 Physical layout & cache-line residency (`L2 = 256 KiB`)
- `links` (`4m` B):
  - `x1` train: mean **`435.4 KiB/blk`** (`p90 = 677.2`, `max = 904.7`; **`1/117 <= 256 KiB` L2**). **77.97%** of 64B cache lines are **literal-only**, `6.44%` mixed, `15.59%` non-literal-only.
  - `distinct` dev: mean **`790.9 KiB/blk`** (`p90 = 882.8`, `max = 941.4`; **`0/60 <= 256 KiB` L2**). **73.36%** literal-only.
  - **`links` for non-literal rows alone (`4*m_nl` B)**: **`78.4 KiB/blk`** (`117/117 <= 256 KiB` L2 on `x1` train) and **`183.9 KiB/blk`** (`60/60 <= 256 KiB` L2 on `distinct` dev)!
- **Hop spatial locality:** `lit -> next` lands in the **same 64B line** **`0.02%`** of the time on `x1` (`0.01%` `distinct`, `0.00%` `synth_uuid`) and in the same 4 KiB page **`1.90%`** (`1.03%` `distinct`).

### 2.4 Chase dependency depth & lane drain (96 row-order anchors, 12 lanes, quantum 32)
- `x1` train: `16,513,152` lane-steps vs `m = 13,042,101` (**`1.2661x`**, **`21.02%`** waste); segment len mean `1,161.2`, mean max `5,733.5` (critical-path ratio **`4.98x`**).
- `distinct` dev: **`1.2631x`** (**`20.83%`** waste); mean max `10,955.8` (ratio **`5.19x`**).

---

## 3. Visit count vs elapsed time (`e1a43808` Coffee Lake `cfl.tsv` + `MODEL.md`)

Compiled inner loops inspected via `objdump` on the release `mibz2` v0.5.38 binary (`uc-intermediate-harness`):

1. **`run_out_u16_const_bits::<17, 12>`** (`chase`, `0x2a900..0x2a919`): **5 instructions / 5 fused issue slots per lane-step** (`mov`, `shr`, `mov [rsp+r12], bp`, `and`, `mov ebx, [r13+rbx*4]`; 1 `p23` dependent load + 1 `p4` store).
   - 4-wide slot floor: `1.25 cyc/lane-step`. With `1.266x` drain: `6.33 slots/visit`.
   - Measured i9 (10T): **`1.10 ns/hop`** (~5.4 cyc/hop) — **latency/MLP-bound** across 435–791 KiB `links`, NOT slot-bound.
2. **`spell_inline_long_avx2`** (`spelling`, `0x5a930..0x5a95d`): **10 instructions / 9 fused issue slots per literal/short visit** (`movzx [rcx]`, `movzx widths[w]`, `cmp+jne`, `shl`, `vmovups slots[w]`, `vmovups [rax]`, `add rax, r10`, `add rcx, 2`, `cmp+jae`; 3 `p23` loads + 1 `p4` 16B store).
   - 4-wide slot floor: `2.25 cyc/visit`. Measured i9: **`2.98 cyc/visit` (`0.61 ns`)**.
   - Every 1-byte literal copies 16 bytes from `slots[w]` to `dst` (15 garbage bytes overwritten next iter) and loads `widths[w]` (always `1` for `w < 256`).
3. **Marginal removable-lane cost (literal visit vs `LONG` visit):**
   - **One literal visit** (if cleanly deleted): `~0.40 ns` (`OutQ16` front push) + `0.31 ns` (wire: `0.214 + 8.65/92.2`) + `1.10 ns` (chase) + `0.14 ns` (tape `memset`) + `0.61 ns` (spell) ≈ **`2.56 ns/lit-visit`** (`2.17 ns` in `MODEL.md` chase+spell realistic).
   - Across `21.67M` literal visits (`x1`), that is **`~47.0–55.5 ms x1` (`~18.1–21.4 ms wall`)** of lane-pool CPU — **2.5–3x MORE removable visit CPU than ALL `1.71M` `LONG` visits combined** (`~18.3 ms x1`, since `LONG`'s 81.3% of bytes are byte-proportional DRAM write/CRC/first-touch!).

---

## 4. Three-way classification of literal visits

1. **Information-theoretically / algorithmically necessary (~53% of `lit` on `x1`, ~50% on `distinct`):**
   - Unique random `stmt_uuid` (41.1% lit `x1`, 25.8% `distinct`, 100.0% unique, `127.6–132.8 bits` pure randomness), unique `sha1_40` (`159.8/160 bits`), and unique `lcp < 8` singletons.
   - Emitting their bytes (10.3% of `n` `x1`, 17.3% `distinct`) is byte-proportional (~12.4 ms x1) and non-removable.
   - Determining their cycle order from `L` / `OutQ16` requires evaluating an unstructured random permutation across `~16–22` hot hex/dash buckets — **no dictionary, copy, or interval collapse can compress unique UUIDs**. Radix/bucket scatter passes (`2.1–2.85 ns/elem` 10T in `pic-vocab_prices.md`) cost **~2x more** than 12-lane pointer chasing (`1.10 ns/hop`).
2. **Sub-threshold repeated context (~43% of `lit`, ~35% of `m` on `x1` / ~33% on `distinct`):**
   - Visits with `lcp >= 16` (`mult 2..16`), e.g. repeated JSON reference blocks and `sha1_rep` (100% `lcp >= 64`).
   - Retained **because of Open's `LIMIT=16`**, not because they lack repetition — **yet** exploiting them requires either paying strip/elimination blowup (`LIMIT < 16`: `8.26x` construction cost, `F2`: `14.9x` `ns`) or per-visit copy bookkeeping (`#4010` twin copies: `71.7 ms` vs `17.6 ms` allowed).
3. **Representation-induced overhead on every literal visit (including unique ones):**
   - `OutQ16` 1.565x chunk bloat (`123 KiB/blk` `x1`, `142 KiB/blk` `distinct`, cliff `+192 MB x4`).
   - `4 B` link in `links` vs `11.64` (`x1`) / `12.35` (`distinct`) queue-index bits; spills 256 KiB L2 on `232/233` `x1` and `119/119` `distinct` blocks.
   - `2 B` code on `Buffer::pre` (top byte always `0x00` for literals) + `memset` (`153.6 MB x4`).
   - `spell_inline_long_avx2` loading `widths[w]` + `16 B` from `slots[w]` + storing `16 B` to `dst` just to write 1 byte (total literal spelling work across `x1`: `~13.2 ms x1` at `0.61 ns/lit`).

---

## 5. Exhaustive small-input verification & Pigeonhole Literal-Sandwich ceiling

We tested the **Retained Pigeonhole Literal-Sandwich Theorem** (if `[l, h]` lies inside the *same maximal literal band* and `nxt_rank[h] - nxt_rank[l] == h - l`, then every strictly interior row `j` in `(l, h)` satisfies `wlen[j] == 1`, `F[R[j]] == F[R[l]]`, and `nxt_rank[j] == nxt_rank[l] + (j - l)`).

- **Counterexample caught by exhaustive small-input check:** omitting the `same_literal_band` precondition fails on `n=16` `T=(2,0,1,0,2,0,0,1,0,1,3,0,0,1,0,2)` (`l=0, h=7, j=1`: interior rows hit eliminated thick strips with `wlen=2` while endpoints stayed `wlen=1` and `L[R[nxt[l]]] == L[R[nxt[h]]]`).
- **Corrected theorem verified:** **3,064 small blocks** (exhaustive binary `n = 2..10`, random quaternary `n = 6..20`, synthetic UUID BWTs), **16,945 interior steps, 0 counterexamples** (`scripts/wave2_sandwich_and_bounds.py`).
- **Static deduplicated ceiling (`w >= 3`, strictly interior rows `w - 2`):**
  - `x1` train: `2,827,551` interior rows (`21.68%` of `m`, `5,912.9` intervals/blk).
  - `x1` held: `3,157,328` interior rows (`23.34%` of `m`).
  - **Full `x1` (233 blocks): `5,984,879 / 26,567,581` (`22.53%` of `m`) → oracle free ceiling at `2.17 ns/visit` = `12.99 ms x1`** (`0.00 ms` constructor, `0.00 ms` endpoint check, `0.00 ms` bookkeeping). At `5,913` intervals/blk (`~1.38M` intervals on `x1`), any `>= 2.3 ns`/interval cost pushes net savings below the frozen **`9.80 ms x1`** bar — and skipping interior rows at tour time still requires copying from an earlier tour row (`#4010` twin-copy class, already closed at `71.7 ms`).
  - `distinct` dev/held: `16.83%` / `16.41%` of `m`.

---

## 6. Held-out replication (`TRAIN/DEV` → `HELD`, evaluated once)

| Metric | `x1` train (117) | `x1` held (116) | `distinct` dev (60) | `distinct` held (59) |
|---|---:|---:|---:|---:|
| `lit` % of `m` (`% of n`) | 81.99% (10.15%) | 81.18% (10.52%) | 76.75% (17.27%) | 77.02% (17.22%) |
| `stmt_uuid` % of `lit` (`% of m`) | 41.06% (33.66%) | 36.34% (29.50%) | 25.84% (19.83%) | 26.83% (20.67%) |
| `stmt_uuid` unique % | 100.0% | 100.0% | 100.0% | 100.0% |
| `sha1_40` % of `lit` (uniq %) | 8.22% (39.0%) | 9.83% (47.8%) | 18.27% (65.2%) | 18.46% (65.3%) |
| `lcp <= 3` % of `lit` | 27.78% | 26.28% | 25.16% | 25.43% |
| `lcp >= 16` % of `lit` (`% of m`) | 43.08% (35.32%) | 46.39% (37.66%) | 43.12% (33.10%) | 42.79% (32.95%) |
| `sandwich w>=3` interior % of `m` | 21.68% | 23.34% | 16.83% | 16.41% |
| `OutQ16` mean KiB (`<= 256 KiB`) | 217.7 (94/117) | 227.7 (93/116) | 395.5 (1/60) | 392.9 (1/59) |
| `links` mean KiB (`<= 256 KiB`) | 435.4 (1/117) | 455.5 (0/116) | 790.9 (0/60) | 785.8 (0/59) |
| `nonlit_links` mean KiB (`<= 256 KiB`) | 78.4 (117/117) | 85.7 (116/116) | 183.9 (60/60) | 180.6 (59/59) |

## 7. Verdict & next questions

**Verdict: `STOP` on advancing any new literal-visit deletion candidate from this investigation.** None of the non-excluded mechanisms clears the frozen **9.80 ms x1** bar once construction, traversal, bookkeeping, and output costs are charged:
- ~53% of `lit` (`x1`; ~50% `distinct`) are incompressible singletons dominated by 100%-unique v4 UUIDs + unique SHA-1 hashes (`32.2%` of ALL compressed bits in `wikidata.bz2`).
- ~43% of `lit` (`35–38%` of `m`) are sub-`LIMIT` repeated contexts (`mult 2..16`), but even the exact Pigeonhole Literal-Sandwich ceiling (`w >= 3`, strict interior) is only `12.99 ms x1` at zero cost and collapses below `9.80 ms` at `>= 2.3 ns` per interval — while duplicating `#4010` / `LIMIT < 16` cost barriers.
- Representation-induced costs (`spell_inline_long_avx2` ~13.2 ms total across all literals, `OutQ16` 123–142 KiB chunk waste, 2B tape vs 1B literal) are either below the bar or already closed (`#35`, `CSP`, `#278`).

**Open engineering takeaway (distinct from deleting literal visits):**
- `nonlit_links` fits **100% inside 256 KiB L2** on every single `x1` (233/233) and `distinct` (119/119) block, whereas full `links` spills L2 on 232/233 `x1` and 119/119 `distinct` blocks. Only a representation that separates `nonlit` without adding per-hop dispatch/class-table cost (escaping `CSP` and `#278`) can exploit that.
- `OutQ16` chunk slack (`123 KiB/blk` `x1`, `142 KiB/blk` `distinct`) is part of the 2 MiB L3 cliff (`+192 MB x4` write misses in `twm-LEDGER.md`), relevant only as a traffic-reduction element composed under the 2 MiB working-set rule.

## Replay

All scripts and exact outputs live in `scripts/` and `results/` (captures regenerated via `b95d013c8803:research/uc-intermediate/README.md` with `UC_DATA` set).
