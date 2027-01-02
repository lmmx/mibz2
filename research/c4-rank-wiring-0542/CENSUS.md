# C4 Fresh Whole-Output Rank-Construction & Wiring Operation Census (`v0.5.42`)

- **Baseline:** exact published `mibz2 v0.5.42` (`139e39d32f452fc86df4fcc0b93f2b9b2301da32`).
- **Preserved STOP snapshot:** `research/c4-rank-wiring-0542@7e4bb089d541ece62638f52d36c8358015aa152a`.
- **Machine-readable companion:** [`census.json`](census.json).
- **Intended consumer:** the new inverse-BWT dependency investigation (and any future C4 candidate composing with `A0`, `B`, or `C2`).

> **Scope & epistemic boundary:** This census quantifies exact operation counts, branch mispredictions, L2 cache-line traffic, and buffer lifetimes in shipped `v0.5.42`, and documents why three specific attempted transformations (`G_ONLY` strip-splitting, full `G ∩ I` gap-splitting, and `FnMut` `wire_with` slow-path outlining) failed to pay their construction costs. **Those failed transformations do not prove larger safe algorithmic gains impossible.**

---

## 1. Physical Core-ms Decomposition (i9-10900K, Wikidata ×4, 10T)

From `research/cost-map/calibrations/v0.5.42/{calibration,ledger}.json`:
- Wall: **103.97 ms**; total CPU: **1,002.01 core-ms** (`776.08` user + `225.93` kernel; parallelism `9.64`).
- Rank-construction + wiring user CPU: **254.11 core-ms** (`25.4%` of total CPU, `32.7%` of user CPU, **`48.0%` of all branch mispredictions**).

| Sub-stage | Source | i9 user core-ms (×4, 10T) | `wiki-w00` Ir (22 Open blks) | `wiki-w00` Bcm | `wiki-w00` L2m (256 KiB) |
|---|---|---:|---:|---:|---:|
| Elimination (`eliminate_narrow_bm8_avx2` + `put_cold_bm8`) | `src/open/endpoint/out_scratch_flat.rs` | ~88.0 | 20,978,475 | 173,645 | 51,230 |
| Gap projection (`project_gaps`) | `src/open/endpoint/out_scratch_flat/retained.rs` | ~52.0 | ~13,530,000 | ~89,000 | ~66,600 |
| Forward edge wiring (`wire_fwd_edges_plain_avx2` + `wire_fwd_slow` + `cursor_refill`) | `src/open.rs`, `src/open/outq.rs` | ~45.0 | 5,281,340 | 69,112 | 190,041 |
| Dense literal front (`rank_front`: `structure`, `append`, `strips`) | `src/joined/dense.rs` | 33.15 | ~5,500,000 | ~1,500 | ~14,000 |
| Sealing + bottom assignment (`assign_bottom` + `seal` + `begin_inline_reset`) | `src/open/endpoint/out_scratch_flat.rs` | ~27.0 | ~6,627,000 | ~42,900 | ~27,650 |
| Pass-1 glue (`seat_strips` / setup) | `src/open.rs` | 5.56 | ~500,000 | ~1,000 | ~1,000 |
| Positioned RLE1 projection (`Project::{gather,inverse}`) | `src/open/endpoint/out_scratch_flat/retained.rs` | ~3.0 | 788,783 | 18,547 | 248 |
| **Total rank + wiring** | | **254.11** | **~53.2M** | **~396k** | **~351k** |

---

## 2. Exact Operation Census (Wikidata x1, 232 C4 Open Blocks)

Measured via exact atomic instrumentation on `v0.5.42` (`wikidata.bz2`: 431 total blocks, 232 C4 Open blocks, `209,700,196 B` decoded; Open blocks cover `n = 208.80M` total rows and `m = 26,374,974` retained rows):

### 2.1 Strip / Gap Partition & `project_gaps`
- Thick strips: **`ns = 754,453`** (`3,252 / block`), mean width **`~242` rows** (vs mean domain gap width **`~35` rows**).
- `project_gaps` output classes:
  - `COMMON` (`G ∩ I` endpoint-aligned): `382,530` fragments (`215,703` coalesced via `na + 1 == nb`), removing **`18,063,135` rows (`68.5%` of `m`)** before elimination.
  - `G_ONLY`: `213,608` fragments (active mass `8,311,839` rows).
  - `I_ONLY`: `243,402` fragments (active mass `8,311,839` rows).
  - Positioned RLE1 (`Project::gather` / `inverse`): `POS_OK = 231 / 232` blocks, `POS_HITS = 959` (`4.1 / block`), `POS_QUERIES = 15,040` (`65 / block`).
- `NO_COMMON=1` (`recover_positions`) ablation on `wiki-w00.bz2`: removing `common!` regresses whole-decoder Callgrind by **`+4.28M Ir`, `+29.6k Bcm`, `+20.4k L2m`** (confirming `common!` is strongly net positive).

### 2.2 Doubly-Linked Ring Elimination (`eliminate_narrow_bm8_avx2` + `put_cold_bm8`)
- Arena nodes: **`1,378,290` initial** (`5,941 / block`) → **`600,399` surviving** (`2,588 / block`).
- Total elimination steps: **`2,286,440`**:
  - `ELIM_SELF` (`x == y`): **`0`**
  - `ELIM_WX0` (`wx == 0`, domain gap meets active node): **`344,562` (`15.1%`)**
  - `ELIM_WY0` (`wy == 0`, active node meets image gap): **`294,132` (`12.9%`)**
  - `ELIM_PUT_FAST` (non-empty fast AVX2 32B tape concat): **`1,478,409` (`64.7%`)**
  - `ELIM_PUT_COLD` (`put_cold_bm8`, word length `> 32B` or tape guard): **`169,337` (`7.4%`)**
- Exact branch-misprediction breakdown in `eliminate_narrow_bm8_avx2` (`wiki-w00.bz2`, `160,410` total Bcm):
  - `if aw < bw`: `37,104` Bcm (`23.1%`)
  - `else if aw > bw`: `54,521` Bcm (`34.0%`) → width comparison alone is **`57.1%` of all elimination branch misses**
  - `if wx == 0`: `27,926` Bcm (`17.4%`)
  - `else if wy == 0`: `30,395` Bcm (`18.9%`) → zero-word checks are **`36.4%` of all elimination branch misses**
  - `if m <= 32 && n <= 32 && end <= limit`: `9,502` Bcm (`5.9%`)
- Flat tape (`syms.bytes` 512 KiB overlay): **`32.97 MB`** total (**`139 KiB / block` mean**, **`306 KiB` max**).

### 2.3 Sealing (`assign_bottom` + `seal`)
- Sealed bands: **`613,942`** total (`2,646 / block`):
  - Literal (`wlen == 0`): `245,075` (`39.9%`)
  - Short (`1 <= wlen < 16`): `262,001` (`42.7%`)
  - Long (`wlen >= 16`): `106,866` (`17.4%`) — of which **`42,550` (`39.8%` of long bands)** were duplicates copied into `spelling` and immediately truncated in `v0.5.42`.
- Dictionary footprint: `SPELLING_BYTES = 6.85 MB` (`~29.5 KiB / block`), `INLINE_WORDS = 326,317` (`~1,406 / block`, `~22.5 KiB / block`).

### 2.4 Forward Edge Wiring (`wire_fwd_edges_plain_avx2` + `wire_fwd_slow`)
- Wikidata x1 (`m = 26,374,974` rows):
  - Fast within-chunk AVX2 path: `16,851,166` rows (`63.9%`).
  - Boundary-crossing `wire_fwd_slow` path: **`9,517,226` rows (`36.1%`)** — including `2,313` wide bands (`span > 1008`) carrying `3,966,903` rows (`15.0%`), all forced into `wire_fwd_slow`.
- `distinct-40blk.bz2` (`4.54M` wired rows):
  - `wire_fwd_slow` path carries **`2.00M` rows (`44.1%`)** and **`45.5%` of wiring L2 misses**.
- Cache-line accounting (`wiki-w00.bz2`, 22 Open blocks):
  - Unique `edges[0..m]` 64B cache lines written: `~156,000` (`~450 KiB / block` > 256 KiB L2).
  - Unique `OutQ16` 64B cache lines read: `~78,000` (`~225 KiB / block`).
  - Actual `WIRE ALL` L2 misses (`256 KiB` simulated L2): **`190,041`** across `234,000` compulsory lines (near-zero repeat L2 misses; cost is dominated by random-`dst` RFO latency into `edges` when wiring in F-order).

---

## 3. Storage-Lifetime & Dependency Map (Per Open Block)

| Buffer | Typical Size / Block | Live Range | Access Pattern | Unavoidable Format Dependency vs Representation Overhead |
|---|---:|---|---|---|
| `strips_raw` | ~39 KiB (`3 * ns` u32s) | `rank_front` → `Project::gather` | Seq read (Pass 1); ~65 random reads (`Project`) | Format-minimal representation of thick runs (`w > 16`). |
| `image` | 52 KiB (`v0.5.42`) → **26 KiB (`A0`)** | `project_gaps` Pass 1 → `Project::gather` | 256-way random scatter (Pass 1), seq scan (Pass 2), binary search (`Project`) | Representation overhead: 16B entries spilled 32 KiB L1d; 8B packing (`A0`) halves scatter L2mw. |
| `pairs` | ~26 KiB (`2 * (ns+1)` u32s) | `project_gaps` Pass 1 → Pass 2 | Seq write (Pass 1), seq read (Pass 2) | Representation overhead: `v0.5.42` placed `pairs` at cold arena tail; `A0` packs it in `hdr[2*ns..]`. |
| `arena` | ~95–200 KiB (`4 * slots` u32s) | `project_gaps` → `seal` | Doubly-linked ring updates (`elim`), `bot` walk (`assign_bottom`), `top` walk (`seal`) | **Key dependency surface for inverse-BWT work:** encodes the dynamic L-order / F-order interval permutation during elimination. Aliases `edges[0..m]`. |
| `tape` (`syms.bytes`) | 139 KiB mean / 306 KiB max | `elim` → `seal` | Append-only concat (`elim`), random read (`seal`) | Holds materialized run-word strings created by elimination dependencies. |
| `bands` | ~32 KiB (`12 B × ~2,646`) | `seal` → `wire_fwd_edges` | Seq write (`seal`), seq read (`wire`) | Representation bridge forced by `arena`/`edges` aliasing (disjoint arena previously regressed `+1.75%/+2.09%` in `atlas-fused-seal-wire`). |
| `inline16` + `lens` + `spelling` | ~52 KiB | `seal` → `walk` | Seq append (`seal`), random read (`walk`) | Static `0..256` literal prefix was re-zeroed every block in `v0.5.42` (trimmed by `B`). |
| `OutQ16` (in `out`) | ~225 KiB (`m * 2 B`) | `rank_front` → `wire_fwd_edges` | 256-stream chunked write (`rank_front`), seq per-byte read (`wire`) | Linked 1008-rank chunks (`Spill::next`) cause 36–44% of wired rows to cross chunk/epoch boundaries. |
| `edges` | ~450 KiB (`m * 4 B`) | `wire_fwd_edges` → `walk` | Random L-order `dst` writes per F-order band (`wire`), random cycle chase (`walk`) | Compulsory `4 * m` table; F-order → L-order transpose creates random RFO traffic during wiring. |

---

## 4. Key Dependencies & Open Leads for the Inverse-BWT Dependency Investigation

1. **Why naive pre-elimination fails (strip-coalescing hazard):** Wide thick strips (`mean ~242` rows) carry most of the compression ratio; narrow domain/image gaps (`mean ~35` rows) partially overlap them. Splitting a strip *before* elimination breaks wide coalesced word concatenations into multiple narrower concatenations (`+13.8%` tape concats in our Mechanism A ablation). Any dependency transformation that reorders or pre-resolves elimination steps **must preserve strip width-coalescing** (or avoid materializing intermediate concatenated strings).
2. **Elimination dependency chain (`~88` core-ms, `173.6k` Bcm on `w00`):** `57.1%` of elimination branch misses come from the three-way width comparison (`aw < bw` / `aw > bw` / `aw == bw`) and `36.4%` from `wx == 0` / `wy == 0`, all sitting on a strict serial pointer-chasing dependency chain (`x`, `y` updated each step). Exploring **dependency-graph structure** (e.g., whether independent sub-chains, DAG/tree/batch word representations, or alternative orderings/coordinate systems break the serial `x`/`y` loop or avoid full tape materialization without fragmenting strips) remains genuinely open.
3. **F-order ↔ L-order transpose in wiring (`~45` core-ms, `190k` L2m on `w00`):** Wiring only executes `5.28M Ir` against `190k` L2 misses because each F-order band writes to a random L-order `dst` in a 450 KiB `edges` array. Any representation that changes what `walk` consumes (or tiles/couples `OutQ16` and `edges` across the F↔L transpose without adding a sort pass) directly attacks this 45 core-ms memory-latency wall.
4. **Composable safe baseline trims (`A0`, `B`, `C2`):** Held as three independent single-file commits on `research/c4-rank-wiring-a0-b-c2-handoff` so any stronger future C4 candidate can cleanly ablate and compose with them without repeating this groundwork.
