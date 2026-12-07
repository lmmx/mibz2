claim: decoder-composition--move-pointer-band-squaring
by: antigravity
outcome: done
evidence: research/composition-probes/move-pointer-band-squaring/README.md, research/composition-probes/move-pointer-band-squaring/PROOFS.md, research/composition-probes/move-pointer-band-squaring/registration.md, research/composition-probes/move-pointer-band-squaring/data/MANIFEST.sha256

Investigated zero-sort O(M) run-space interval squaring (B_1->B_2->B_4->B_8->B_16 and width-gated adaptive depth) with direct Nishimoto-Tabei move pointers, zero-split STOP_BIT predecessor-guarded multi-lane stitching, and deferred 1-miss/step walk directly from `mibz2::runs::Runs` (`#![forbid(unsafe_code)]`, base `2f59b48b`, frozen pre-data registration `ca5b0820`, SHA-256 `72e9734a...`).

**Results (strict C2):**
- **Rule 0 (Exactness): PASS (`0` failures).** `4/4` `cargo test --release` suites (`510` binary, `363` ternary, `1,000` seeded multi-cycle/periodic, large `gcd(n,16)` multi-lane) plus `233/233` Wikidata Open, `34/34` dense (`docs_md`, `src_rs`, `repo_json`), and `24/24` guard blocks byte-exact vs `mibz2::bwt::walk`.
- **Stage 0 structural discovery (`stage0_census.tsv`):** On `116` held-out Wikidata Open blocks (`r_1/n = 0.0719`), band count stays compact (`m8/r1 = 1.979`, `m16/r1 = 2.725`, `m32/r1 = 3.877`), **but** unbalanced `k=8` move pointers suffer `mean = 29.07` (`max = 4,248`) linear chase steps per move step from heavy-tailed BWT runs.
- **Rule A (Move-pointer `E` vs shift-6 directory, `confirm_e_base.tsv`, `n=7`, `2/2 VALID`, `spread 1.029–1.030`):** PARTIAL / STRICT FAIL (budget-bounded on `native`/`jcc32` under shared-VM contention at 90 min cap). Unbalanced `v2_k8_unbal_1l` is **1.160x–1.164x SLOWER** than `ctrl_shift_dir_k8` (`890.0–894.5` vs `767.5–768.3 ms`, `SLOW`). Exact `d=2` fixed-point balancing (`+26.3%` bands, `<= 2` chase steps) + 4-lane deferred 1-miss/step (`v3_k8_d2_4l`) cuts `E` **1.84x vs unbalanced** to `0.633x–0.634x` (`486.1–486.8 ms`, `FAST`, short of `<= 0.50x`); `v3_k16_d2_4l` reaches `0.453x–0.458x` (`347.9–351.9 ms`, `FAST`), still `1.27x–1.31x` slower than shipped `OpenCells` full paid `C+E` (`269.1–274.2 ms`).
- **Rule B & C (Paid `C+E` vs `OpenCells` / `Segmented`): SCOPED OBSTRUCTION.** Even unbalanced zero-sort AoS-16B `B_1->B_8` takes `C = 1,554–2,566 ms` (`6.6x–8.2x` `OpenCells` full `C+E` `236–311 ms`; `3,486–7,127 ms` balanced; `43x–85x` `Segmented` on dense) because each squaring pass performs two L3-missing BWT permutations over `M_{2^j}` bands.

**Next distinct action:** Do not pursue fixed-depth run-space squaring or unbalanced move pointers as paid `OpenCells` challengers; reuse `src/lib.rs`/`src/v2.rs` only for structural/oracle work, and direct paid 10 GB/s composition toward variable-length O(r_1) path contraction or attacking the 140 ms serial Huffman scanner `S`.
**Incidents:** none
**Utility:** 2 | eliminates unbalanced move pointers and fixed-depth run-space squaring from the paid `OpenCells` design space with exact proofs, O(M) oracle, and 2/2 VALID held-out evidence.

**Integration (claude-code, re-acquired 2 December):** head f37dde0b2b had no complete pull_request check set (its pushes triggered no or partial workflow runs). This carrier record is pushed with ordinary git so the checks run on an exact head, which then gates the squash.
