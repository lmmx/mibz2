# Scratch-Materialization Ledger (`compact-plan-materialization`)

Base: `master` at `d870a2a507eedc3171ce3de4f20aa15831b74179`.
References: `claude/loving-goodall-dg1hv3@54b17ed5` (2 KiB shared frame pool, `LEDGER.md`, `TRAFFIC.md`, `BOUNDS.md`), PR `#4114` (`daae1146a249690f725be8097e7dd93dae6b7bb3`, A2 i9 readback), PR `#4111` (`e332590763d5760baada98188a9f3f83b0f0150c`, `b2v9`).

Data source: `data/census.tsv` (instrumented copy of `d870a2a5` with `mat_census.rs`; `check_ok = 1` and `visits == m` on all **233/233** Wikidata Open blocks and **342/342** distinct Open blocks).

## 1. Corpus Overview (Mean per Block)

| Corpus | Route | Blocks | `out_len` | `m` | `ns` | `pre_len` | `pre_cap` | `mtf_ll_cap` | `rle_len` | `rle_tape_off` | `edges_len` (`u32`) | `edges_cap` (`u32`) | `strips_len` (`u32`) | `strips_cap` (`u32`) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | `prog` | 233 | 878.9 KiB | 114,024 | 3,240.4 | 277.8 KiB | 865.6 KiB | 0.0 KiB | 1,385.0 KiB | 343.8 KiB | 215.2K (860.8 KiB) | 334.1K (1,336.4 KiB) | 9.5K (38.0 KiB) | 154.4K (617.6 KiB) |
| `wikidata` | `non_prog` | 198 | med 22 B (max 1,183 B) | 0 | 0 | 0 | 0 | **859.5 KiB** | 0 | 0 | 0 | 0 | 0 | 0 |
| `distinct` | `prog` | 342 | 878.9 KiB | 209,121 | 3,209.8 | 545.3 KiB | 877.5 KiB | 0.0 KiB | 1,378.7 KiB | 544.3 KiB | 235.9K (943.6 KiB) | 364.2K (1,456.8 KiB) | 9.3K (37.2 KiB) | 153.8K (615.2 KiB) |
| `distinct` | `non_prog` | 94 | med 28 B (p95 900K) | 0 | 0 | 0 | 0 | **864.1 KiB** | 162.8 KiB | 0 | 0 | 0 | 1.1K | 18.2K |
| `text` | `non_prog` | 8 | 969.0 KiB | 0 | 0 | 0 | 0 | 0 | 173.9 KiB | 0 | 0 | 0 | 0.8K | 19.4K |
| `random` | `non_prog` | 3 | 651.0 KiB | 0 | 0 | 0 | 0 | 585.9 KiB | 0 | 0 | 0 | 0 | 0 | 0 |
| `records` | `non_prog` | 3 | 781.2 KiB | 0 | 0 | 0 | 0 | 585.9 KiB | 0 | 0 | 0 | 0 | 0 | 0 |
| `runs` | `non_prog` | 1 | 2,441.8 KiB | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `pattern` | `non_prog` | 1 | 878.9 KiB | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| `onebyte` | `non_prog` | 1 | 4,882.8 KiB | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

Notes:
- All 6 guard corpora (`text`, `random`, `records`, `runs`, `pattern`, `onebyte`) take **0 `prog` blocks**; `tag128-biased` and `inline8` do not execute on them.
- `edges_len` / `edges_cap` and `strips_len` / `strips_cap` are stored in `census.tsv` as `u32` element counts (multiply by 4 for bytes). `rle_len`, `rle_cap`, `rle_tape_off`, `pre_len`, `pre_cap`, and `mtf_ll_cap` are bytes.

## 2. Live Bytes vs Allocation Capacity vs Active Working Set

Key distinction: **capacity** (`Vec::capacity()`) consumes virtual address space / peak RSS only when touched; **live bytes** written and re-read across the `Plan`/`Finish` boundary drive the ten-worker L3 cliff and DRAM traffic.

| Buffer / Structure | Wikidata Open (mean/blk) | Distinct Open (mean/blk) | Touched vs Capacity Finding | Disposition |
|---|---:|---:|---|---|
| **Paged `u16` tape** (in `out`, 512 B pages) | 222.7 KiB live, **247.6 KiB paged** (495.2 pages, 24.9 KiB = 10.1% 96-seg tail waste) | 408.4 KiB live, **432.9 KiB paged** (865.8 pages, 24.5 KiB = 5.6% tail waste) | **Active & written/read every block.** `rep stosb` keeps it warm in ship (`#4114`), yet 248–433 KiB/worker still pressures the 20 MiB L3. | **SURVIVOR (`M1`: `tag128-biased`, 256 B pages)** |
| **`Program` dictionary** (`slots[16] + widths + long`) | **63.4 KiB live** (26.7 + 1.7 + 35.1); cap 217.5 KiB | **71.4 KiB live** (47.9 + 3.0 + 20.5); cap 248.5 KiB | **Active & randomly read on every word visit.** Constant `0..256` identity slots waste 4.25 KiB/blk; 16 B slots waste 8 B on every short word. | **SURVIVOR (`M2+M3`: `D1+D2` `inline8`, elide `0..256`)** |
| `Program` dead codes (`>= 256`) & dead `long` | 1.6 / 1,449.7 codes (0.11%); 0.26 KiB dead `long` (0.74%) | 1.3 / 2,810.9 codes (0.05%); 0.11 KiB dead `long` (0.56%) | Negligible dead bytes. | **STOP (`D3`)** |
| `Program` flat slab + `u32(off, len)` | 46.6 KiB live (11.5 + 35.1) | 44.1 KiB live (23.6 + 20.5) | Only 3.8 / 6.3 KiB smaller than `D2` (`inline8`), adds dependent pointer load on 18–24% of visits. | **STOP (`D4`)** |
| `next_page` links | 0.97 KiB live (1.99 KiB cap) | 1.69 KiB live (2.00 KiB cap) | Already tiny; 2-bit `pad` packed in top bits of `u16` (`TAG_PAGE_MASK = 0x3FFF`, max 16,383 pages = 4 MiB >> 900 KiB). | Absorbed into `M1` |
| `open.edges` | 860.8 KiB live vs 1,336.4 KiB cap (`475.6 KiB` unused cap) | 943.6 KiB live vs 1,456.8 KiB cap (`513.2 KiB` unused cap) | `17*ns+12 <= m` holds on **0/233 and 0/342 blocks**. Unused cap comes from `resize` without `reserve_exact` (`open.rs:765`); 0 L3 lines. Dropping `r.strips` copy (`M5`) saves 0 B of `edges.len()` and regresses CPU. | **STOP (`M5`)** |
| `ranks.strips` (`3 x u32` = 12 B) | 38.0 KiB live vs 617.6 KiB cap | 37.2 KiB live vs 615.2 KiB cap | Width distribution: `<=127` 77.14% / 80.71%, `128..255` 7.47% / 5.43%, `256..4095` 14.76% / 13.34%, `4096..65535` 0.64% / 0.52% (`max_w = 28,122 / 32,050`, `max_tb = 13,578 / 15,171`). Cannot shrink to 8 B without escape/overflow. | **STOP (12 B → 8 B packing)** |
| `s.rle` (`Vec<u8>`) | 1,385.0 KiB `len` vs 343.8 KiB `rle_tape_off` (171.9 chunks of 2 KiB) | 1,378.7 KiB `len` vs 544.3 KiB `rle_tape_off` (272.1 chunks) | Large untouched tail gap (demand-zero belongs to parked `#3987`); chunk shrinking already stopped (`dead-ends.tsv:73`); active footprint addressed by the 2 KiB shared frame pool (`54b17ed5`). | **Out of scope / prior STOP** |
| `mtf.ll` on non-Open blocks (`mtf.rs:934`) | 198 blocks: `out_len` min 1, **med 22 B**, p95 146 B, **max 1,183 B**, `mtf_ll_cap` **859.5 KiB mean (900,000 B med)** | 94 blocks: `out_len` min 1, med 28 B, p95 900K, `mtf_ll_cap` 864.1 KiB mean | Explains `LEDGER.md` attribution (1,616 pages in 15 buffers to `mtf.rs:934`) via `placed/contiguous.rs:225` swapping `s.ll` into `buf.pre`. Untouched capacity on Wikidata non-Open blocks, not hot active lines. | **Capacity-only note (no active-set fix here)** |
| `lit_cap` / `one_cap` / `bands_cap` / `rm_cap` | 5.2 / 5.2 / 7.9 / 51.1 KiB | 5.1 / 5.1 / 8.0 / 21.4 KiB | Small, already bounded. | No action |

## 3. Code-ID Skew and Tape Representation Comparison

| Metric | Wikidata (233 Open, 26,567,581 visits) | Distinct (342 Open, 71,519,382 visits) |
|---|---:|---:|
| Codes `< 128` (7-bit ASCII literals) | **81.56%** | **75.99%** |
| Codes `128..=255` (high literals) | **0.00%** | **0.00%** |
| Codes `256..=511` | 3.41% | 2.34% |
| Codes `512..=1,023` | 6.17% | 4.13% |
| Codes `1,024..=2,047` | 7.98% | 9.41% |
| Codes `2,048..=4,095` | 0.87% | 8.07% |
| Codes `>= 4,096` | **0.00%** (`max = 3,623`) | **0.06%** (`max = 4,761`) |
| Literal runs `>= 8` | **64.06%** of visits | **48.09%** of visits |
| Short words `<= 8 B` / `9..=16 B` / `> 16 B` (all visits) | 91.39% (`<=8` incl. lits) / 2.18% / 6.43% | 92.02% / 3.24% / 4.74% |
| Word visits only (`4,899,510` on Wikidata): `<=8` / `9..=16` / `>16` | **53.33% / 11.81% / 34.86%** (`>8`: 46.67%) | — |

Tape size (mean KiB/blk, live payload without page tails):

| Encoding | Wikidata live | Δ vs `u16` | Distinct live | Δ vs `u16` | Notes |
|---|---:|---:|---:|---:|---|
| `u16` (current, 512 B pages) | 222.7 KiB (247.6 paged) | — | 408.4 KiB (432.9 paged) | — | 2 B/code fixed |
| Fixed `ceil(log2 vocab)` bits | 155.6 KiB (11.11 b) | -30.1% | 306.4 KiB (11.99 b) | -25.0% | Bitstream unpack overhead; loses to byte-aligned tag128 |
| `mask8` (1 B tag per 8 codes) | 145.8 KiB | -34.5% | 278.8 KiB | -31.7% | 12.5% tag overhead on ASCII runs |
| **`tag128-biased` (256 B pages)** | **131.9 KiB (~144 paged)** | **-40.8% (-41.8% paged)** | **253.3 KiB (~266 paged)** | **-38.0% (-38.6% paged)** | **Winner: 1 B for `<128`, 2 B `0x80..=0xFD` for `w-256 < 32,256`, 2 B `0xFE` for `128..=255`, 3 B `0xFF` for `>=32,512`** |

Note on `tag128-biased` orthogonality:
- Keeps `rep stosb` fill intact (does **not** reopen A2 / `#4114`).
- Distinct from `#3980` (`literal-gap-packets`, separate position stream).
- Distinct from `hot-loop-chain-spelling`, `uniform-64`, `width-queue-transfer`, `a6b-overlay-dict`, `ClaimDead`, and `mtf-fold` chunk shrinking (`dead-ends.tsv`).

## 4. `Program` Dictionary Comparison (Mean KiB/blk, Live)

| Variant | Wikidata | Δ vs ship | Distinct | Δ vs ship | Notes |
|---|---:|---:|---:|---:|---|
| Ship (`slots[16] + widths + long`) | 63.4 KiB | — | 71.4 KiB | — | Includes constant `0..256` identity entries (4.25 KiB) |
| `D1+D2(inline4)` (no `0..256`) | 46.4 KiB | -17.0 KiB (-26.8%) | 43.2 KiB | -28.2 KiB (-39.5%) | Pushes 495 / 1,072 words to `long` |
| **`D1+D2(inline8)` (no `0..256`)** | **50.4 KiB** | **-13.0 KiB (-20.6%)** | **50.4 KiB** | **-21.0 KiB (-29.4%)** | **Selected: cuts `slots` 16→8 B, only 2.5 / 5.2 KiB moved to `long`** |
| `D1+D2(inline12)` (no `0..256`) | 54.8 KiB | -8.6 KiB (-13.6%) | 58.6 KiB | -12.8 KiB (-17.9%) | Worse density than `inline8` |
| `D4` (`u32(off,len)` + flat slab) | 46.6 KiB | -16.8 KiB (-26.5%) | 44.1 KiB | -27.3 KiB (-38.2%) | STOP: adds dependent load on 18–24% of visits for 3.8–6.3 KiB |
