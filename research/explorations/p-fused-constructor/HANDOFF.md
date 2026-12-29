# Qualification Handoff: Fused Front-End Constructor Candidates (Z and Y)

**Status:** Research branch only (`research/p-fused-constructor`). Both surviving
candidates (**Z** front-only and **Y** position-composed) cleared every frozen
throughput, correctness, memory, and buildability gate under
`../compressed-front-end/prices/P-guarded.md` and `JOURNAL.md`, and passed
independent adversarial B5/evidence review with documented caveats
(`receipts/review/independent-review.md`).

**No production merge, release, cooperative recipe registration, ready signal,
or physical i9 dispatch has been performed.** Model cycles and VM timings cannot
qualify i9; a separate production port onto current `origin/master` plus a
bounded physical i9 A/B recipe is required for qualification.

## Surviving Candidates & Exact Pins

All trees are deterministically reproduced from base `29ce1ebc829a26a770188988df7dc0b1af9ec30c`
via `python3 -B research/explorations/p-fused-constructor/build.py <ARM> <DEST>`
under pinned `rustc 1.99.1 (58cf8f9c3 2026-10-13)` and `valgrind-3.22.0`:

| Arm | Role | Build # | Composition over G (V6) | Tree SHA-256 (`.pin`) | Matched Apart (`.pin`) |
|---|---|---:|---|---|---|
| **Z** | Front-only candidate (self-contained on `29ce1ebc`) | 10/12 | `cap + skip + tails + tighter + growth + flags` | `3fec90e89ca81834cd5f0fad409b249d37b6123d248e28696fc0a2c4a0c948cf` | `ZA`: `927ab4aa9e3db16bc5bf199703da0fe85b0b61dd13b5a95512e3b90cfa694327` |
| **Y** | Position-composed candidate (`K + b2v9` with `PROJECT_WORDS` under 1/8 `growth`) | 11/12 | `cap + skip + tails + tighter + position + growth` | `7887d8310e4f9f06209dfb71be2632a804bbff82c3cbca4f6f5523c95d0a7ed3` | `YA`: `76d001ecf319d423d00755cdf273f9dbd8cc138568a19cef01df5e56282f5d46` |

Exact unified diffs from unmodified V6 (`G`, `15a4ae5d...`):
- `receipts/review/G-to-Z.diff` (235 lines; touches `src/joined/dense.rs`, `src/joined/fast.rs`, `src/open.rs`, `src/open/interval_rle.rs`)
- `receipts/review/G-to-Y.diff` (2,099 lines; `K` changes plus pinned `b2v9.patch` `95076854...`)

Earlier V5 (`1fa05e28...`) and V6 (`15a4ae5d...`) verdicts are untouched.

## Summary of Verified Measurements

### 32-Pair Core Model (`receipts/audit-all.txt`, per full block)

Reuses archived stock `join/results/S/model.tsv` (`73993b7f...`). Identical 4
unmeasured instruction forms (`Movdqa`, `Movsb`, `Stosb`, `Syscall`) across all
arms.

| Arm | Wikidata saved vs S (sample / file) | Wikidata loop (own apart) | Wikidata vs G | Worst later stage vs S | Wikidata stage-3 Ir | h06 saved vs S (sample / file) | h06 loop |
|---|---:|---:|---:|---:|---:|---:|---:|
| **G** (V6) | 749,620.8 / 729,568.6 | 162,303.0 | 0.0 | +6,539.8 | 1,974,800.1 | 1,260,016.9 / 1,251,957.2 | 321,013.1 |
| **T** | 756,673.8 / 736,376.9 | — | -7,053.0 | +2,655.7 | 1,974,800.1 | 1,269,087.3 / 1,260,927.8 | — |
| **K** | 761,042.8 / 740,625.8 | — | -11,422.0 | +438.0 | 1,974,879.8 | 1,274,909.3 / 1,266,907.3 | — |
| **Z** | **773,430.3 / 753,165.2** | **176,723.6** | **-23,809.4** | **+2,251.0** | **1,920,284.0** | **1,280,824.7 / 1,272,749.8** | **342,652.2** |
| **X** | 849,812.9 / 828,382.2 | — | -100,192.1 | +1,460.2 | 1,963,599.9 | 1,407,675.3 / 1,400,843.0 | — |
| **P** | 903,286.4 / 886,227.3 | — | -153,665.6 | +3,362.0 | 1,932,087.0 | 1,411,089.5 / 1,404,449.4 | — |
| **Y** | **904,996.2 / 888,070.2** | **171,901.6** | **-155,375.4** | **+1,118.6** | **1,932,161.8** | **1,407,720.0 / 1,401,189.5** | **329,609.8** |

Frozen model gates (`>= 600,000` Wikidata sample, `>= 140,000` own-apart loop
at file mean, `<= +15,000` worst later stage vs S): **both Z and Y clear all
three with large margins.**

Attribution separation:
- **Z vs K**: safe Rust 16-start + 8-start SSE2 reduction in
  `scan_long_word_flags` cuts `scan_long_word_flags` Callgrind Ir by -57.6%
  (212,462 → 90,012 on pair `11+12`), saving -54,595.8 stage-3 Ir / -15,458.8
  stage-3 cycles on Wikidata and -36,090.1 stage-3 Ir / -9,686.2 stage-3 cycles
  on h06 at zero memory cost.
- **Y vs X vs P**: dropping `PROJECT_WORDS` in `X` lost +53.5k cycles/block vs
  `P` on Wikidata due to `recover_positions` fallbacks. Keeping `PROJECT_WORDS`
  under `growth` (`cap + cap / 8` instead of `Vec::resize` doubling) in `Y`
  captures all of `P`'s projection speedup (+905.0k vs S, -155.4k vs G) while
  keeping all of `X`'s memory savings (-856 KiB vs G on Wikidata, -1,115 KiB vs
  G on h06). Of Y's -155.4k vs G, ~144.0k comes from `b2v9` (`Y - K`) and
  ~11.4k plus the -856 KiB / -1,115 KiB retained memory savings come from `K`.

### Memory, Exactness, Safety & Buildability Gates

| Gate | Z | Y | Receipt |
|---|---|---|---|
| Retained heap Wikidata / h06 vs G | -846,824 B / -1,105,228 B | -856,248 B / -1,115,100 B | `receipts/{Z,Y}/screen.txt` |
| 429 one-worker files (`<= +5%`) | PASS (max `+3.403864%` on `empty.bz2`) | PASS (max `+3.403864%` on `empty.bz2`) | `receipts/{Z,Y}/one.tsv` |
| 129 isolated refusals | PASS (0 drift, 0 held diff, max `+3.403864%`) | PASS (0 drift, 0 held diff, max `+3.403864%`) | `receipts/{Z,Y}/isolated.tsv` |
| 573 standalone real blocks | PASS (max `-14.5350%`, sum `-613.0 MB` vs S) | PASS (max `-14.5350%`, sum `-604.9 MB` vs S) | `receipts/{Z,Y}/singles.txt` |
| 2/4/10w x 31 runs + 5 ms overlap | PASS (`handoff` overlap `+0.0807%`) | PASS (`handoff` overlap `+0.0807%`) | `receipts/{Z,Y}/{n*,overlap*}.tsv` |
| `exact.sh` (guard start/end, 421 cases, 2/4/10w, 1,500 damage) | PASS (bit-identical to S) | PASS (bit-identical to S) | `receipts/{S,Z,Y}/exact-suite.sha256` |
| Boundary (380 edge cases) + 154 release lib tests | PASS (skipping V6 `made.rs` defect) | PASS (skipping V6 `made.rs` defect) | `receipts/{Z,Y}/{boundary,lib-tests}.log` |
| Planted faults | PASS (6/6 caught incl. 2 `flags` oracle faults) | PASS (4/4 caught) | `receipts/{Z,Y}/faults.log` |
| Frame pointers (`-C force-frame-pointers=yes`) | PASS | PASS | `receipts/{Z,Y}/frame-pointers.log` |
| Two crate copies in one binary | PASS (`TWO_COPIES_OK len=7937675`) | PASS (`TWO_COPIES_OK len=7937675`) | `receipts/{Z,Y}/two-copies.log` |
| MSRV 1.80.0 (`--locked`) | PASS | PASS | `receipts/{Z,Y}/msrv.log` |
| Paired VM diagnostic (`S/G/Z/Y`, 16 rounds, 1t median) | Wikidata -12.16%, h06 -11.97% vs S | Wikidata -17.62%, h06 -16.88% vs S | `receipts/vm-zy/*.tsv` |
| Independent adversarial review | **PASS WITH CAVEATS** (0 B5/UB defects) | **PASS WITH CAVEATS** (0 B5/UB defects) | `receipts/review/independent-review.md` |

## Required Pre-Port / Qualification Checklist

Before opening a production PR or registering a physical i9 cooperative recipe:

1. **Fix inherited V6 unit test defect (`src/joined/made.rs:659-688`)**:
   `maximum_claim_after_shipped_reader` asserts `syms.bytes.capacity() == room(18_002)`
   (`900,119`), whereas `head.rs:173-174` soundly clamps `groups` to
   `(900_000 + 1).div_ceil(50) = 18_001` (`room(18_001) = 900,069 <= 900,100`).
   Update the test (e.g., initial capacity `900_050` growing to `room(18_001)` =
   `900,069`, or explicit `900_100` no-growth assertion) so `cargo test` passes
   with zero skipped tests.
2. **Add in-tree oracle unit test for `scan_long_word_flags` (if porting Z)**:
   Include a naive-window oracle test in `src/open/interval_rle.rs` covering
   lengths `17..=80`, all positions, runs of 3, final-byte-only quartets, and
   random words, and update the stale doc comment at `interval_rle.rs:110`
   (plus the stale comment at `dense.rs:651`).
3. **Rebase decision on `origin/master`**:
   - **Recommended incremental path**: port **Z** (`G-to-Z.diff` + V6 front end)
     onto current `origin/master`, keeping `b2v9` / `retained.rs` refactoring
     explicitly separate so front-end + constructor credits are measured cleanly
     on physical i9.
   - **Combined path (Y)**: note `origin/master`'s `src/open/endpoint/out_scratch_flat/retained.rs`
     differs from `b2v9.patch` (`95076854...`); either carry `b2v9`'s refactored
     `project_gaps` + `PROJECT_WORDS` explicitly or apply only `growth` to
     `origin/master`'s existing `retained.rs` and re-verify.
4. **Physical i9 qualification**: register a single bounded `bench/cooperative/<recipe>.json`
   against current `origin/master` (both default and JCC32 layouts, Wikidata x4
   and held-out h06, plus non-Wikidata breadth guards) under `docs/team/PERFORMANCE-POLICY.md`.
