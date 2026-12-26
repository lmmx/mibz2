# Wave 2 Composition: `b2v9 + A2` (Safe, Zero-`unsafe`, Zero-`h06`-Regression)

**Why this composition:** Selected by our Wave 1 calibrated whole-call pricing model (`origin/research/whole-call-composition-model@5141c7730`) as the cleanest self-contained exact foundation on the safe Pareto frontier:
- Model forecast (`wikidata-x4`, 10T, fresh `decode_parallel`): **`122.21 ms [121.3, 123.0]`** (`−3.56 ms` vs `125.77 ms`, `0` new `unsafe`, `0` `h06` regression, `DRAM 3.01 GB [3.59 B/B]`, `WS 2,177 KiB`).
- Contrast with `H81 + LB64` (`#4105`): `LB64` adds `+64 KiB` WS, `+0.08 GB` DRAM, `+1` `unsafe` dispatch wrapper, and regresses `h06` (`+0.59% D / +0.53% J` vs `H81`) for only `−0.36 to −0.63 ms` on Wikidata.

## Source & Safety

- Base: `origin/master` `8e2cd55097063b99e9683c058525523091b0445b` (`v0.5.38` + `#4027`)
- Composed patches (standard default build; **no `safe_arch` dependency**, **no AOT `+avx2` flags**, **no release policy change**):
  - `H81` past `#4027` (from `research/combined-h81-s-lb64-i9@b12a6570`, `Cargo.*` excluded — zero `safe_arch` references in `src/`)
  - `b2v9-vs-h81.patch` (from `research/cheap-strip-constructor@c57a5706`, touches only `src/open/endpoint/out_scratch_flat/retained.rs`, applied cleanly!)
  - `A2` (from `research/ten-worker-memory-traffic@b4c206f9`): `src/open/out_tail_tour/program/checks.rs` and `src/placed/contiguous.rs` applied cleanly; 2-line signature merges in `src/open.rs` and `src/open/out_tail_tour/program.rs` preserving `H81+b2v9`'s `const ORDERED: bool` and `queues` arguments while moving `tape` onto `Program`.
- **New `unsafe` lines added:** **0** (only `+#[forbid(unsafe_code)]` in `retained.rs`).

## Verification

- **Full library test suite (`cargo test --lib -- --test-threads=4`, default features):** **`353 passed; 0 failed; 7 ignored`** (including `a_small_block_leaves_the_decoder_its_room`, `the_rank_front_hands_over_blocks_of_all_256_byte_values`, `recovery_matches_error_kind_block_and_bit`, `deterministic_differential_damage`, `late_corruption_after_multiple_growths_preserves_error`).
- **Byte-exact corpus parity (all 4 matched arms identical: `base`, `a2`, `b2v9`, `b2v9_a2`):**
  - `wiki.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B`): `decode_whole(1)` `fnv=7c8f9ec6cf35f47a fallback=false`
  - `x4.bz2` (`838,800,784 B`): `decode_parallel(10)` `fnv=a863161270fb45a5`
  - Held-out `c06` distinct (`h06.bz2`, SHA-256 `c5389ce48bf807c6183723cc1db9b785d7a967eb5e823b00b15d237148e98ef6`, 400 blocks, `331,200,000 B`): `decode_parallel(10)` `fnv=3cee6d17491640e7`
- **Malformed-input parity (251 deterministic bitflips + truncations on `c06`, `decode` vs `decode_parallel(10)`):** `ok=0 err=251 mismatches=0`.

## Matched 2×2 Cachegrind Factorial (`2M_10w`: `I1=32K/8w, D1=32K/8w, LL=2M/16w`, `--branch-sim=yes`)

### Primary: `wiki.bz2` (431 blocks, 233 Programs, `decode_whole(1)`)

| metric | `base` | `a2 - base` | `b2v9 - base` | `b2v9_a2 - base` | interaction |
|---|---:|---:|---:|---:|---:|
| `Ir` | 3,290,675,128 | −50,966,827 | −69,203,238 | **−120,176,133 (−3.65%)** | −6,068 |
| `Dr` | 576,154,512 | −88,118 | −19,196,529 | **−19,285,419 (−3.35%)** | −772 |
| `Dw` | 627,679,519 | −50,423,189 | −7,887,311 | **−58,309,452 (−9.29%)** | +1,048 |
| `I1mr` | 261,527 | +2,494 | +21,699 | +21,982 | −2,211 |
| `D1mr` | 39,955,413 | +34,289 | +53,054 | **−5,225** | **−92,568** |
| `D1mw` | 16,552,679 | −791,148 | −380,719 | **−1,159,035 (−7.00%)** | +12,832 |
| `DLmr` | 3,733,481 | +473 | −2,279 | −841 | +965 |
| `DLmw` | 10,916,852 | −274,154 | +11,740 | **−272,334 (−69.7 MB ×4)** | **−9,920** |
| `Bcm` | 11,552,903 | −7,874 | −1,469,908 | **−1,467,705 (−12.70%)** | +10,077 |
| **`U_score`** | **1,101,660,750** | **−14,698,246 (−1.334%)** | **−38,013,432 (−3.451%)** | **−52,672,223 (−4.781%)** | +39,455 (+0.004%) |

`U = Ir/4 + 14*(Bcm+Bim) + (D1mr+D1mw) + 4*(DLmr+DLmw) + 8*I1mr`. Interaction is **+0.004%**: **`b2v9` and `A2` compose 99.925% additively on `U_score`**, with a **super-additive `−92,568` `D1mr` and `−9,920` `DLmw` cache synergy**.

### Held-out distinct: `c06` (`h06.bz2`, 400 blocks, 331.2 MB, `decode_whole(1)`)

| metric | `base` | `b2v9_a2` | delta |
|---|---:|---:|---:|
| `Ir` | 7,225,401,444 | 7,089,902,337 | −135,499,107 (−1.88%) |
| `Dr` | 1,355,637,870 | 1,319,029,569 | −36,608,301 (−2.70%) |
| `Dw` | 1,089,910,217 | 1,061,971,139 | −27,939,078 (−2.56%) |
| `I1mr` | 386,127 | 423,737 | +37,610 (+9.74%) |
| `D1mr` | 100,464,469 | 100,659,891 | +195,422 (+0.19%) |
| `D1mw` | 30,526,905 | 29,890,987 | −635,918 (−2.08%) |
| `DLmr` | 6,721,426 | 6,681,769 | **−39,657 (−0.59%)** |
| `DLmw` | 22,904,499 | 22,854,152 | **−50,347 (−0.22%)** |
| `Bcm` | 24,246,515 | 21,697,861 | **−2,548,654 (−10.51%)** |
| **`U_tot`** | **2,398,436,523** | **2,328,383,478** | **−70,053,045 (−2.921%)** |

*(Contrast `H81 + LB64`: −1.61% on 142-block `h06`, with `+219k DLmr` and `+112k DLmw` worse than stock.)*

## Next Step (No Hardware Dispatch Run Here)

Once `#4104` (`A2`) and `#4106` (`b2v9`) return i9 readbacks (and `C1-mpw` is qualified against `S1a/S2`), rebase `b2v9 + A2` (plus `C1-mpw` and optionally `FlatQ`) onto `master` for a paired i9 `default` + `jcc32` run against `base`, `A2`, and `b2v9`. No production merge, heavy CI, or hardware dispatch was run here.
