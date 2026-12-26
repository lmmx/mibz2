claim: decoder-composition--compact-plan-materialization
by: antigravity
outcome: done
evidence: research/composition-probes/compact-plan-materialization/{README.md,LEDGER.md,FORECAST.md,data/census.tsv,data/sim_l3_results.txt,data/callgrind/,patches/}

# Compact `Plan`/`Finish` materialization: `STOP` on tested arms (`tag128-biased` + `inline8`, `M5`, `D2–D4`, strip packing)

Investigated orthogonal active-set reductions across the `Plan`/`Finish` boundary at `d870a2a5` without rebuilding the 2 KiB shared frame pool (`54b17ed5`), reopening A2 (`#4114`), filling dead scratch, `clflush`, or huge pages. No production edits to `src/` and no i9 dispatch.

- **Ledger (`census.tsv`, 233 Wikidata + 342 distinct Open blocks + 6 guards):** `tag128-biased` (256 B pages, 2-bit `pad` in `next_page`) cuts live tape by **-40.8% / -38.0%** (222.7→131.9 / 408.4→253.3 KiB/blk; beats `mask8` and fixed-`b`). `D1+D2` (`inline8`, no `0..256`) cuts `Program` dict **-20.6% / -29.4%** (63.4/71.4→50.4 KiB). `mtf.ll` (`mtf.rs:934`) reserves 900 KB on 198 Wikidata non-Open blocks with median `out_len` 22 B (capacity only).
- **Calibrated 10-worker shared 20 MiB inclusive-L3 sim (`sim_l3_fast.c`):** Matches PR `#4114` A2 readback (`+2,578` LRU / `+2,743` Random / `+2,982` QLRU R lines/blk vs measured `+2,690`). `tag128_d2` cuts DRAM traffic **-221 to -294 MB** on Wikidata x4 (R-stall ceiling **0.84 ms mid `[0.36, 1.46]` = 0.39 cyc/visit**). Overlap: ~0% with `b2v9` (`#4111`); **72.5–86.9% R / 80.9–90.2% W** with the 2 KiB frame pool (`54b17ed5`), while cutting **peak live 2 KiB frames by 36.5–38.0% (-1.30 to -1.37 MiB)**.
- **Verdict — `STOP` on all tested arms:**
  - `p6` (`tag128-biased` + `inline8`, scalar `chase` encoder, verified exact on Wikidata/distinct + malformed parity + adversarial unit test `tag128_d2_adversarial_edges` + 28-epoch `wiki-x4-w4`): Callgrind (`--branch-sim=yes`, 2× pass) shows **+875.3M Ir (+17.11% ex-main), +8.69M Bcm** on Wikidata (`chase` +1,012M Ir, `while i < take` 3.16M Bcm; `spell` -179.1M Ir but `inline8` `len != LONG` 3.47M Bcm) and `p5` shows **+2,920.9M Ir (+23.14%), +30.07M Bcm** on distinct (`len != LONG` 11.16M Bcm). Forecast on i9 x4: **~1.09–1.16× slower** (`STOP`).
  - Also `STOP`: `M5` (+40.7M Ir, 0 L3 lines), `D2` (`inline8`), `D3` (0.26/0.11 KiB), `D4` (dependent load for 3.8/6.3 KiB), `strips` 12→8 B (0.64%/0.52% >4,095), `mask8` and `fixed-b` (dominated by `tag128`).
- **Only reopen lever:** `tag128-biased` with a SIMD/table-driven `chase` encoder (`<= 2 Ir/code`, zero loop Bcm) keeping `inline16` (budget: `<= 0.39 cyc/visit` solo, `<= 0.08` on pool).

incidents: none
