# Orthogonal Active Ten-Worker Scratch-Footprint Investigation

Investigation into reducing `mibz2`'s active ten-worker scratch footprint **independently** of the 2 KiB shared frame pool (`claude/loving-goodall-dg1hv3` at `54b17ed5`), A2 (`#4114`, STOP), ClaimDead, `clflushopt`, huge pages, and SMT lifecycle work.

**No production edits to `src/`, no merges, no heavy CI, no i9 dispatch.**

## Headline Results

- **New Scratch-Materialization Ledger ([`LEDGER.md`](LEDGER.md)):** Full live-range, width, slack, and cache-line audit across **233 Wikidata Open blocks**, **368 distinct `c06` Open blocks**, and **4 guard corpora** (`text-x8`, `random`, `records`, `onebyte` — all 0 Open blocks).
- **1 Clean Survivor — `M1a v2` (`dict-packed-lit`, [`m1a-v2-dict-packed-lit.patch`](m1a-v2-dict-packed-lit.patch)):**
  - Replaces `Program`'s `(slots: Vec<[u8; 16]>, widths: Vec<u8>, long: Vec<u8>)` with `(offs: Vec<u32>, bytes: Vec<u8>)` keeping `0..256` literals inline (1.25 KiB vs 4.25 KiB, zero `w < 256` branch, zero `lens` load, zero `LONG` pointer indirection).
  - Shrinks active `Program` dictionary **`-24.5%`** (`63.4 → 47.9 KiB/blk`, `wikidata`) and **`-36.5%`** (`69.9 → 44.4 KiB/blk`, `c06`).
  - Beats `base` inside `spell` on **every metric** (`-327k Ir`, `-543k D1mr`, `-3.91k DLmr`, `-14.0k DLmw`, `-155.8k Bcm`).
  - At `2 MiB` L3 (10W share): **`c06` `DLmr -126.3k (-8.08 MB)` + `DLmw -171.8k (-11.00 MB)`** (`D1mr -1.38M`, `Bcm -77.6k`); `wikidata` `DLmw -90.1k (-5.77 MB)` / `DLmr +0.7k` (`D1mr -555.3k`, `Bcm -118.3k`).
  - **0% overlap** with the 2 KiB shared frame pool (`54b17ed5`) and **0% semantic overlap** with `b2v9` (`#4106`).
  - Verified exact on `wikidata.bz2`, `c06.bz2`, 3 synthetic edge corpora, multi-epoch growth (`512 KiB`, `1 MiB`, `10 MiB`), `9/9` malformed/CRC cases, and `5/5` `open::out_tail_tour::` release unit tests (including fixing the `!avx2` scalar fallback caught by `disjoint_page_order_and_overflow_tile`).
- **1 Overlap Found — `M3` (`no-strip-copy`, [`m3-no-strip-copy.patch`](m3-no-strip-copy.patch)):**
  - Eliminates the redundant `39 KiB` `r.strips → o.edges[..3*ns]` copy (`-9.02M Ir`, `-43.2k DLmw` in `memcpy`), **but `b2v9` (`#4106`) already contains this exact change** — do not double-count.
- **4 Clean STOPs (all documented in [`FORECASTS.md`](FORECASTS.md)):**
  - **`M2 v2` (`tape-esc-side`, [`m2-v2-tape-esc-side.patch`](m2-v2-tape-esc-side.patch)):** Cut tape `-31.6%` (`wikidata`) / `-27.3%` (`c06`) and `c06` `2M` `DL -953.3k (-61.0 MB)`, **but even repaired with branchless AVX2 pack and inline literal-run copy, `Bcm` jumped `+5.13M` (`wikidata`) / `+16.48M` (`c06`)** — loses by ~5–7× on Comet Lake AVX2. Reopen only with AVX-512 VBMI2 `vpcompressw` / `vpexpandb`.
  - **`M4` (`rle-edit-delta`):** Price ceiling `[-0.001, -0.013 ms]` on `c06` (`0.34 KiB/blk` mean).
  - **`M5` (`flat-slice-reclaim`):** Only `1/233` (`wikidata`) / `0/368` (`c06`) exceed 256 KiB; mid-elimination compaction costs ~90 MB L1/L2 traffic on x4.
  - **`M6` (`strips-cap-trim`):** Capacity-only (`Vec::reserve` does not fault untouched pages).

## Files

- `LEDGER.md` — Scratch-materialization ledger (live vs capacity vs cache lines vs 10W L3 working set)
- `FORECASTS.md` — Joint ranking, Cachegrind matrix, overlap matrix, frozen i9 forecasts, B5 safety audit
- `m1a-v2-dict-packed-lit.patch` — Clean survivor patch (`git apply --check` clean on `d870a2a5`)
- `m2-v2-tape-esc-side.patch`, `m3-no-strip-copy.patch`, `m1-dict-g32.patch`, `m1a-dict-packed-lit.patch`, `m2-tape-esc-side.patch`, `m123-combined.patch` — Archived prototype/ablation patches
- `analyze_trace.py`, `price_model.py`, `run_cg_matrix.py`, `verify_all.py` — Analysis, cost calibration, Cachegrind, and verification tools
- `results/` — `cg_all_summary.json`, `trace_wikidata.txt`, `trace_c06.txt`, `trace_guards.txt`, `trace_wikidata.jsonl.gz`, `trace_c06.jsonl.gz`
