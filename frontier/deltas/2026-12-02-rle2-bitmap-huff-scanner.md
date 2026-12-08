claim: decoder-composition--rle2-bitmap-huff-scanner
by: antigravity
outcome: done
evidence: research/composition-probes/rle2-bitmap-huff-scanner/{INVESTIGATION.md,README.md,findings.tsv,data/MANIFEST.sha256}; pinned base 72233a07; BASE_BMI2 88d42eca / JCC32_BMI2 1676f221; 490/490 blocks exact

**What was asked:** Test `rle2-run-collapsed-huff-lut` and `direct-bitmap-accumulator-huff-mtf` (breaking `B=10, K<=3` and eliminating `Vec<u16>` + MTF Pass-1 `prescan`) under frozen Rules 0–2 on held-out Wikidata and 6 guards.
**What I found:**
- *Rule 0 (Exactness):* **PASS** — `490/490` blocks (`20` `alpha==258`), `47,904,722` syms, synthetic `alpha==258`/`SelectorOverrun`/`Truncated`/`RunTooLong`, and safe scalar vs AVX2 MTF match with `0` mismatches across all 9 arms (`C0, C1, V1, V2, V3, V4a, V4b, V5a, V5b`) in `BASE_BMI2` and `JCC32_BMI2`.
- *Rules 1 & 2:* **FALSIFIED** across all treatment arms in all 4 held-out regimes (`JCC32`/`BASE` x `WARM`/`COLD32M`, `n=11` pinned CPU 0), proving two clean obstructions via `objdump` + Valgrind Callgrind (`32 KiB L1d`):
  1. *Scalar-vs-SIMD work conservation (`V4a`/`V4b`):* Zero-prescan `front_avx2_dense` cuts MTF `D1mr` `-78.5%` (`839.6k->180.7k`), `DLm` `-36.1%`, handover bytes to `0.425x`, and saves `4.12M Ir` (`~1.0 ms`). Yet building `(lit, one, dense_lits)` inside zero-spill L1-staged scalar Huffman (`V4a`/`V4b`) adds `+141M..+175M` `A3` `Ir` (`34x–43x` AVX2 prescan's `0.33 Ir/sym`), paying `+18..+19 ms` in `S` to save `~1.0 ms` in `M` (`wikidata_heldout` `S=1.57–1.63x`, `S+M=1.27–1.29x` vs `C0`).
  2. *Strict `32 KiB` L1d Pareto optimality of `(B=10, 4 B/entry, 4 KiB/table, K<=3)` (`V5a`/`V5b`, `V1`):* Canonical Wikidata (`38.5–40.2%` runs, `3.73` active tables/blk) caps `K<=6..10` lookup reduction at `-5.0%` (`-6.8%` `text`). Zero-bitmap `V5a` (`B=10, K<=6, 8 KiB/table`) captures `-5.9%` `A3` `Ir` (`134.5M` vs `C1` `142.9M`), **but** explodes `A3` `D1mr` `3.42x` (`253.8k->867.5k`) and `A2` build `2.42x`, losing `S=1.085–1.099x` / `S+M=1.063–1.174x` vs `C0` (`1.24x` on 6-table `records`). `V5b` (`B=9, 4 KiB/table`) restores `D1mr` (`249.8k`) but adds `+7.6%` lookups (`S=1.104–1.120x`). Tagged `4 KiB` `u32` `V1` suffers ~55% branch mispredictions (`S=2.68–2.75x`).
**What changed:** Added standalone probe `research/composition-probes/rle2-bitmap-huff-scanner/` (`src/`, `INVESTIGATION.md`, `README.md`, `findings.tsv`, `data/*.tsv`, `data/MANIFEST.sha256`) and this delta. Zero edits to production `src/`, root `Cargo.toml`, or workstation queue.
**What's next:** Do not pursue single-cursor scalar LUT widening (`K > 3`) or scalar bitmap building in Huffman. For 10 GB/s, attack serial `S` via concurrent whole-block scanning and cut downstream BWT/RLE1/CRC work (`15.11 Ir/B`). Programme `decoder-composition` stays open.
**Caveats:** Local 2-vCPU Haswell/Broadwell VM timing (not i9-10900K), though the `34x–43x` instruction gap and `3.42x` `32 KiB` L1d miss explosion are architecture-level (i9-10900K also has 32 KiB 8-way L1d).
**Incidents:** none
**Utility:** 2 | Closes two tempting scanner/MTF composition families (`K>3` scalar LUT widening and scalar bitmap accumulation) with exact Callgrind/held-out proof, redirecting 10 GB/s budget to parallel scanning and downstream BWT/RLE1/CRC.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** `V5a`/`V5b` cleanly isolating `-5.9%` `A3` `Ir` vs `3.42x` `32 KiB` L1d misses with zero confounding. **Friction:** none.
