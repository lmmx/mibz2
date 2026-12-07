claim: decoder-composition--selective-open-contraction
by: antigravity
outcome: done
evidence: dcf2e1d8e69d37c07dc70049d7957782211630a9; research/composition-probes/selective-open-contraction/README.md; research/composition-probes/selective-open-contraction/findings.tsv; research/composition-probes/selective-open-contraction/data/MANIFEST.sha256

# Selective `top_3gram` + OpenCells fallback: exact 4-lane overlay & positive-correlation `U_1` obstruction

- **Claim:** decoder-composition--selective-open-contraction (`decoder-composition` programme)
- **By:** antigravity
- **State:** done (scoped obstruction on Rules 1–2; exact Theorem 1 operation & `U_1` correlation law recorded)
- **Question:** can reuse-gated selective `top_3gram` contraction ($\tau \ge 2$, `U_1 = 0%`) overlaid onto an `OpenCells` run-skipping fallback (`R = R_open(LIMIT) U I(top_3gram) U {p}`, zero fallback branch, exact 4-lane bounded-slab walk) rescue `#2257` Q1 and beat shipped `mibz2::bwt::OpenCells` paid end-to-end on held-out Wikidata?
- **Changed:** added standalone `#![forbid(unsafe_code)]` Rust crate `research/composition-probes/selective-open-contraction/` (`OpenRKernel`, bounded-slab anchored `emit_4lane_anchored`, `V1`/`V2` pruned backward-$LF$ trie overlay, `V3` `LIMIT` arms, real `mibz2` RLE1+CRC32 verification), pre-data `registration.md`, `findings.tsv`, full Stage 0–3 raw evidence (`data/MANIFEST.sha256`), and `README.md`; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.
- **Evidence:** base `4506ffb5`; pre-data registration `a1bb0d96` (`registration.md` sha256 `21545ea2...`); frozen Stage 3 impl `dcf2e1d8` (bins `base` `a3972425...`, `jcc32` `1d9c831b...`, `native` `b2d9641e...`); `wikidata.bz2` sha256 `82f65ace...`; `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, `cargo test --release` clean.
- **Result:**
  - **Rule 0 (Exactness):** **PASS (`0` failures)** across `642` binary columns (`41,088` configs), `873` permutations, `363` ternary columns, `233/233` Wikidata Open blocks × `9` arms × `3` builds (`233/233` `lanes4`, `0` wide spills), guards, and malformed `orig_ptr`/CRC rejection.
  - **Core Structural Law (`OpenCells`/`S_tau` Positive-Correlation Obstruction):** Stage 0 held-out census (`116` blocks, `104.40 MB`) falsifies `#2257` Q1's `~2.3 M` Open-fallback estimate by `3.8x`. `OpenCells` (`LIMIT = 16`, `13.53 M` visits) already compresses the repetitive `S_2` region (`83.03%` bytes) at `16.82 B/visit` (`71.62 B/visit` inside `S_16`), whereas **`61.9%` (`8.37 M`) of all `OpenCells` thin rows live inside the `16.97%` uncovered `U_1` singleton tail (`2.03 B/visit`)**. Thus `S_2` cuts total visits by only `-17.2%` (`13.53 M -> 11.20 M`) while growing representation `+21.0%` (`58.7 -> 71.0 MB`) and `inline16` words `+91%` (`847 -> 1,620/blk`, spilling 32 KiB L1d); at $\tau \ge 16$, total visits increase (`+13.9%`).
  - **Rule 1 (Prebuilt Rescue `<= 0.70x`):** **SCOPED OBSTRUCTION (FAIL in 6/6 `VALID` held-out `{base, jcc32, native} × {WARM, EVICT64}` cells, `n = 7`).** Cuts `#2257` Q1's `2.18x` slowdown roughly in half, yet best `ov_t2_l16_4l` stays `1.059x–1.102x` slower than `ctrl_openr_l16_4l` (`4/6` zero-overlap slower; `ov_t4..t16` `1.093x–1.276x`; `ov_t2_1l` `1.386x–1.473x`).
  - **Rule 2 (Paid Composition `<= 0.95x`):** **SCOPED OBSTRUCTION (FAIL in 3/3 `VALID` WARM builds, `n = 7`).** Best paid `v2_t16_l32` runs `2.64x–2.75x` `ctrl_mibz2_open` on `C+E` (`687–735` vs `249–275 ms` CPU) and `2.47x–2.68x` on `C+E+RLE1+CRC32` (`712–762` vs `268–305 ms`), with `disc+tbl+trie` alone (`241–293 ms`) matching shipped `OpenCells`'s entire `C+E`. Guards pass (`0.994x–1.018x`, `100%` exact). `v3_openr_l8`/`l32` confirm `LIMIT = 16` stays optimal on held-out Wikidata.
- **Limits:** 2-vCPU Haswell VM diagnostic evidence only (not i9-10900K); EVICT64 paid runs omitted after decisive `2.6x–2.9x` WARM obstruction (partial timeout TSV retained); specific to frequency-gated `top_3gram` over `OpenCells` on Wikidata Open blocks.
- **Next:** do not pursue `tau >= 2` `top_3gram` over `OpenCells` fallback on Wikidata; direct Wikidata worker effort toward cutting the `8.4 M` `U_1` thin-row walk/Pass1 cost directly inside `OpenCells` (`mtf-fold`, higher-MLP walk, `A6b` overlay) and test online dense-regime constructors for `unified-tag16-4k-4lane` on non-Open text.
- **Sensed:** proving the exact `8.3x–26.4x` thin-row density split between `S_tau` and the `U_1` tail turns an assumed rescue path into a sharp structural law governing all future Wikidata contraction designs.
- **Incidents:** none
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** unifying selective shortcuts and OpenCells fallback into a zero-branch 4-lane anchored walk passing 100% on the first run, then watching Stage 0 census immediately expose the 3.8x correlation surprise.
- **Friction:** shared-VM CPU load slowed wall-clock runs ~5–7x and caused 2 command timeouts (resolved by splitting builds and using steal-free `schedstat` CPU timing).
- **Utility:** 3 — settles `#2257` Q1's Open-fallback rescue question with 6/6 valid prebuilt + 3/3 valid paid cells and isolates the exact `U_1` thin-row correlation bottleneck for 10 GB/s decoder composition.
