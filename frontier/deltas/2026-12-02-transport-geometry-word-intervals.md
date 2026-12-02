claim: permutation-constructor-golf
by: antigravity
outcome: done
evidence: ae6d2cc9ce4c1eb85eb15f60d3e5fef08e48f573; frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md; research/permutation-constructor-probes/transport-geometry/PROOFS.md; research/permutation-constructor-probes/transport-geometry/data/MANIFEST.sha256

# Transport geometry of the inverse BWT: Theorems 1–8, obstructions, and backward-gather online shortcuts

- **Claim:** permutation-constructor-golf
- **By:** antigravity
- **State:** done (one bounded contribution; recurring claim remains open)
- **Question:** does FM boundary transport (`T_w(b)-T_w(a)`) admit exact output-sensitive discovery of maximal affine shortcut intervals and a faster online constructor than `#2257` FL-chasing and online controls?
- **Changed:** added independent proofs and literature audit (`PROOFS.md`), finite falsification + adversarial families (`verify_theorems.py`), `#![forbid(unsafe_code)]` Rust crate (`v1`–`v7` constructors + matched controls + Stage 0 census), raw TSV audit/manifest builder (`summarize.py`), full Stage 0–2 archives, and immutable receipt `frontier/atlas/constructors/2026-12-02-transport-geometry-word-intervals.md`; zero edits to `src/`, root `Cargo.*`, or `frontier/atlas/catalog.json`.
- **Evidence:** base `7c236827`; pre-data registration `f37673c3` (`registration.md` sha256 `422cf75e...`); frozen impl `ae6d2cc9` (baseline bin `42097982...`, native bin `1b06f4c5...`); corpora sha256 `82f65ace...` / `ae6b9f59...` / `dd3329e2...` / `d87064ec...`; manifest `research/permutation-constructor-probes/transport-geometry/data/MANIFEST.sha256` (25 files audited, 0 mismatches).
- **Result:** Proved and verified Theorems 1–8 (`0` failures across `1,022,928` binary checks, `363` ternary wrap-around $L$, `300` multicycle/periodic $L$, `3/3` Rust test suites, `150/150` real blocks, `24/24` guards). Proved exact zero-coalesce run-space Weiner conservation (Thms 2–3), dense FM-splitting obstruction (`165M–325M` rank queries vs `55M–75M` FL hops, Thm 5), predecessor-guarded bit-31 online multi-lane stitching (Thm 7), and backward-gather Hot-42 $8\text{ KiB}$ duality (Thm 8). Confirmation (`16/16 VALID` cells, `n=7`):
  - **Rule 0 (Exactness):** **PASS (`0` failures)**.
  - **Rule A (`<= 0.10x` `C` vs `#2257` AND `>= 80%` visit reduction):** **PARTIAL / STRICT FAIL** on simultaneous conjunction: `v6b_lf2_runopt_8lane` (`k<=2`) cuts `C` **`14.6x–29.4x`** (`0.034x–0.068x`) at `59.7%–74.7%` of `#2257`'s visit reduction; `v2_adj3_fused`/`v4_weiner_k6` hit `86.6%–96.7%` visit reduction at `5.6x–7.1x` `C` speedup.
  - **Rule B (`C+E <= 0.95x ctrl_fl_online_4lane` + zero overlap, 12 dense cells):** **PARTIAL / STRICT FAIL** (`11/12 <= 0.95x`, `6/12` zero overlap: baseline `5/6 FAST` at `0.792x–0.864x`, native `1/6 FAST` at `0.874x–0.956x`). On `wikidata_heldout` (`4/4 VALID`), `v6b` beats **both** `ctrl_fl_online_4lane` (`0.580x–0.640x`, `4/4 FAST`) and matched 8-lane `ctrl_lf_online_8lane` (`0.815x–0.895x`, `4/4 FAST`), while staying `1.91x–2.77x` behind shipped `Segmented`/`OpenCells` due to the 256-stream L1-dTLB gather floor (`~3.8 ns/B`).
  - **Rule C (Open crossover & Lead #4):** **CROSSOVER CONFIRMED** (`4/4 VALID`: `v4_weiner_k6` beats `v3_adj4_layered` `1.47x–1.50x` on `C`, reversing dense order); `v5_band_native_k8` shrinks memory `3.22x` (`421 -> 131 MB`) but shift-directory search inflates `E` `3.3x` (scoped obstruction).
  - **Rule D (Guards):** `24/24` byte-exact PASS (`guard_random` bails before Pass 2); timing cells `VOID` from `4 ms` `schedstat` tick floor.
- **Limits:** 2-vCPU Haswell VM online receipt only (unpriced; not i9-10900K or production adoption); strict conjunctive Rules A and B did not pass simultaneously; tiny guard timing cells `VOID`.
- **Next:** test whether L1-dTLB-tiled/prefetched $LF^2$ gather drops Pass 2 below `1.5 ns/B` on dense corpora, and test move-pointer band-native consumers (removing shift-directory binary search) on Theorem 3's certified Open bands.
- **Sensed:** flipping forward scatter to backward gather with a `1 us` Hot-42 closed-form `8 KiB` table turned a theoretical adjoint identity into a `15x–29x` constructor speedup that beats matched 8-lane LF online on Wikidata, while Stage 0's census cleanly exposed why FM binary splitting fails on dense BWTs.
- **Incidents:** none
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Most enjoyed:** proving zero-coalesce Weiner segment conservation, finding the real $P \nmid n$ multicycle bug via exhaustive testing, and watching `v4_weiner_k6` invert the dense ordering on held-out Wikidata.
- **Friction:** 10-minute command timeout split the first native confirmation run (partial retained append-only) and Linux's `4 ms` `schedstat` quantum caused `VOID` spreads on sub-12 ms guard cells.
- **Utility:** 3 — isolates exact transport identities, dense FM-split/TLB obstructions, Open run-space crossover, and a `15x–29x` faster safe online shortcut constructor.
