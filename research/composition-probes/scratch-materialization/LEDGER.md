# Scratch-Materialization Ledger (`origin/master` `d870a2a5`, v0.5.38 direct route)

Measured by exact in-process instrumentation (`trace_wikidata.jsonl.gz`, `trace_c06.jsonl.gz`) across:
- **`wikidata.bz2`** (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): 431 blocks, **233 Open `Program` blocks** (`209.70 MB` decoded; `x4` = 932 Programs, `838.80 MB`).
- **`c06.bz2`** (held-out distinct chunk from `origin/bench-data` `prefix/wikidata-20261214/c06.bin`): 400 blocks, **368 Open `Program` blocks** (`331.20 MB` decoded).
- **Guard corpora**: `text-x8.bz2` (64 blocks, **0 Program**), `random.bz2` (3 blocks, **0 Program**), `records.bz2` (3 blocks, **0 Program**), `onebyte.bz2` (1 block, **0 Program**).

---

## 1. Across `Plan` → `Finish` (`Program` + `Buffer.pre`, up to 14–39 alive concurrently)

Every row reports **mean per Open `Program` block** (and sum across the corpus's Open blocks). Active working set counts bytes actually written and read by `Plan` and `Finish`; allocation capacity counts reserved `Vec` capacity (distinction enforced throughout).

| Structure (file:field) | Wikidata 233 Open (mean live / cap) | `c06` 368 Open (mean live / cap) | Necessary / Lower Bound | Unnecessary Materialization / Redundancy |
|---|---|---|---|---|
| **Page tape** (`Buffer.pre`, `program.rs:118`) | **222.7 KiB** / 271.4 KiB (sum 53.14 MB) | **395.7 KiB** / 444.5 KiB (sum 149.11 MB) | `esc-u8`: 152.4 KiB (`wikidata`), 287.6 KiB (`c06`); `1b-tag`: 166.3 / 312.3 KiB; `ceil(log2 D)`: 155.6 / 296.7 KiB | **0.0%** codes `>= 4096`. **81.6%** (`wikidata`) / **77.3%** (`c06`) are 1 B literals `< 256`, yet all are stored as `u16`. `max_pages = m/256 + 98` reserves **~48–50 KiB** slack/blk (98 extra pages for 96 segment tails). `rarest_lit == 0` on **601/601 (100.0%)** Open blocks. |
| **Dictionary slots** (`Program.slots`, `out_scratch_flat.rs:136`) | **26.7 KiB** / 41.5 KiB (sum 6.36 MB) | **46.5 KiB** / 64.0 KiB (sum 17.52 MB) | **5.9 KiB** true short payload (`wikidata`) / **12.0 KiB** (`c06`) | **69.4%** (`wikidata`, 18.5 KiB) / **68.6%** (`c06`, 31.9 KiB) is dead padding, constant literals `0..255` (4 KiB), or 8 unused bytes per `LONG` pointer. `len=2` words (25% of all dict codes on `wikidata`) take 16 B each (**8× bloat**). |
| **Dictionary widths** (`Program.widths`, `program.rs:37`) | **1.7 KiB** / 2.6 KiB | **2.9 KiB** / 4.0 KiB | 0 B with contiguous `offs: Vec<u32>` | Separate array costing **25** (`wikidata`) / **45** (`c06`) 64 B cache-line reads per block. |
| **Dictionary long bytes** (`Program.long`, `open.rs:771`) | **35.1 KiB** / 66.7 KiB (sum 8.37 MB) | **20.5 KiB** / 48.4 KiB (sum 7.73 MB) | Pre-RLE: 28.7 KiB (`wikidata`) / 20.2 KiB (`c06`) | **`open.rs:771` eagerly reserves 48 KiB** (`cap/len` = 1.90× `wikidata`, 2.36× `c06`). RLE1 `LONG` word cloning (`interval_rle.rs:688-691`) adds **6.36 KiB/blk** (sum 1.52 MB, max 109.3 KiB, 72/233 blocks) on `wikidata`, but only **0.34 KiB/blk** (sum 0.13 MB, 30/368 blocks) on `c06`. Unreferenced post-RLE dict bytes are tiny (**265 B** `wikidata`, **22 B** `c06`). |
| **Dictionary TOTAL (`17*D + S`)** | **63.4 KiB** (970 lines read) | **69.9 KiB** (1,078 lines read) | `M1a` (`offs + bytes`, with literals): **47.9 KiB (-24.5%)** / **44.4 KiB (-36.5%)**; no-lit: 46.6 / 43.2 KiB | **`M1a` saves -15.5 KiB/blk on `wikidata` (`-14.5 MB` x4 live) and -25.5 KiB/blk on `c06` (`-9.6 MB` x1)!** |
| **Page links + segments** (`next_page` + `segments`) | **1.5 KiB** | **2.2 KiB** | ~1.5 KiB | < 0.6% of `Program` live bytes. |
| **`Program` TOTAL** | **287.6 KiB** live (383.8 KiB cap) | **467.8 KiB** live (563.0 KiB cap) | `M1a+M2`: **203.8 KiB (-29.2%)** / **337.5 KiB (-27.9%)** | **Active working set drops -83.9 KiB/blk (`wikidata`) and -130.3 KiB/blk (`c06`).** |

### Word Length Histogram (codes `>= 256`, aggregated)

| Length bucket | Wikidata codes | Wikidata payload B | Wikidata `slot16` B | `c06` codes | `c06` payload B | `c06` `slot16` B |
|---|--:|--:|--:|--:|--:|--:|
| `2` | 84,117 | 168,234 | 1,345,872 | 230,769 | 461,538 | 3,692,304 |
| `3` | 42,733 | 128,199 | 683,728 | 162,027 | 486,081 | 2,592,432 |
| `4` | 22,780 | 91,120 | 364,480 | 90,495 | 361,980 | 1,447,920 |
| `5..8` | 65,540 | 403,220 | 1,048,640 | 230,044 | 1,388,829 | 3,680,704 |
| `9..16` | 49,790 | 607,463 | 796,640 | 149,140 | 1,824,214 | 2,386,240 |
| `17..32` | 17,923 | 414,397 | 286,768 | 50,005 | 1,132,102 | 800,080 |
| `33..64` | 18,209 | 847,346 | 291,344 | 41,013 | 1,812,130 | 656,208 |
| `65..128` | 12,749 | 1,152,425 | 203,984 | 17,812 | 1,628,928 | 284,992 |
| `129..256` | 9,826 | 1,768,983 | 157,216 | 11,582 | 1,982,530 | 185,312 |
| `257+` | 14,115 | 4,186,817 | 225,840 | 18,011 | 1,179,900 | 288,176 |

*Key insight:* **63.7% (`wikidata`) / 71.3% (`c06`)** of all non-literal dictionary entries are `<= 8` bytes, and **44.4% (`wikidata`) / 48.3% (`c06`)** are `<= 4` bytes — paying 16 bytes each in `Program.slots`.

*Emit payload share:* **90.6%** of emitted dictionary bytes come from `LONG` (`731.6 KiB/blk` on `wikidata`, `561.3 KiB/blk` on `c06`), only **9.4%** (`wikidata`) / **24.5%** (`c06`) from short words.

---

## 2. `Plan`-Local (Worker-Owned, 10 Workers Concurrent)

| Structure | Wikidata mean live (cap) | `c06` mean live (cap) | Observation / Redundancy |
|---|---|---|---|
| `o.edges` (links buffer, `open.rs:765`) | **443.7 KiB** (`m*4`) | **791.4 KiB** (`m*4`) | `m * 4 > (17*ns + 12) * 4` on **601/601 (100%)** Open blocks! Dropping `r.strips` copy does **NOT** shrink `o.edges` allocation size (only removes the `39 KiB` copy!). Live node arena is only 120.9 KiB (`wikidata`) / 136.7 KiB (`c06`). |
| `OutQ16` (in `s.rle`, `ranks.rs:342`) | **345.2 KiB** (172.6 chunks) | **537.8 KiB** (268.9 chunks) | True rank payload is 221.9 KiB (`wikidata`) / 395.7 KiB (`c06`); **123.3 KiB (35.7%) / 142.1 KiB (26.4%)** is 2 KiB chunk slack (prior C3 deferred at `+16.1M Ir`, `0 DLmw` at `2M`). |
| `FlatSlice` (tail of `s.rle`) | **138.2 KiB** stop (512 KiB lim) | **114.1 KiB** stop (512 KiB lim) | Live bytes at seal: **47.1 KiB** (`wikidata`, **66% dead**) / **46.2 KiB** (`c06`, **60% dead**). Only **1/233** (`wikidata`) and **0/368** (`c06`) exceed 256 KiB. |
| `r.strips` (`ranks.rs:348`) | **38.1 KiB** (**620.4 KiB** cap!) | **38.7 KiB** (**620.4 KiB** cap!) | Reserved **16× larger** than actual `ns` (virtual only, untouched pages unfaulted). **100%** of strips fit `width <= 65,535` (86% `<= 255`). Copied redundantly into `o.edges[..3*ns]` at `open.rs:767` (**already removed by `b2v9` #4106**!). |
| `o.bands` (`8 * bands`) | **27.8 KiB** | **41.9 KiB** | Transient between `seal` and `wire_fwd_edges`. |
| `b.syms` + `r.lit/one` | **104.2 + 26.1 KiB** | **177.4 + 44.4 KiB** | Exact MTF/RLE2 input and 1-bit bitmaps. |
| **Per-Worker `Plan` TOTAL** | **1,123.2 KiB/worker** | **1,745.7 KiB/worker** | ×10 workers = **10.97 MiB (`wikidata`) / 17.05 MiB (`c06`)**. |

---

## 3. Ten-Worker Active Working Set vs 20.0 MiB i9-10900K L3

Pending counts from `fresh-output-pay-once/data/arena-replay.txt` (10 equal cores, window=40: `14.4` mean, `23` max) and VM 4-core trace (`39` max):

| Configuration | `wikidata` `ship` | `wikidata` `M1a` | `wikidata` `M1a+M2` | `c06` `ship` | `c06` `M1a` | `c06` `M1a+M2` |
|---|--:|--:|--:|--:|--:|--:|
| 10-core mean (`14.4` pending) | 15.01 MiB | 14.79 MiB (-0.22) | 13.83 MiB (-1.18) | 23.63 MiB | 23.27 MiB (-0.36) | 21.79 MiB (-1.83) |
| 10-core peak (`23` pending) | 17.43 MiB | 17.08 MiB (-0.35) | 15.55 MiB (-1.88) | 27.56 MiB | 26.99 MiB (-0.57) | 24.63 MiB (-2.93) |
| VM-4c peak (`39` pending) | 21.92 MiB | 21.33 MiB (-0.59) | 18.73 MiB (-3.19) | 34.87 MiB | 33.90 MiB (-0.97) | 29.90 MiB (-4.96) |
