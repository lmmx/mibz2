# Combined decoder candidate: H81 + LB64 (S dropped, ported past #4027)

Investigation: `decoder-composition--combined-h81-s-lb64-i9`
Base: `a60552acc7deef25c68515f50932acc87cb3634f` (master, includes `#4027` at `1e842bc1`)
Target: Wikidata ×4 `decode_parallel` at 10 threads on the i9-10900K (83.88 ms target vs 125.77 ms for 0.5.38).
**No i9 measurement has run. No production source files are changed on this branch.**

## Decisions

1. **H81 port past `#4027`:** `h81.patch` applies cleanly to `master`, **except** `#4027`'s new `Kernel::run_ranks` (`BzReader::new`, `BzReader::parallel`, `decode`, in-memory pool) calls `construct_ranks` with `self.rle_meta.enabled == false`, which would trip `assert!(collect_meta)` inside `induced_position_edges`. The port (`patches/h81-4027-aot.patch`) guards `induced_position_edges` behind `if self.rle_meta.enabled`, keeping `run_ranks` on `induced_rank_edges` unchanged.
2. **S vs H81's W1 (step 3):** Both replace AA overlap filtering inside `wire_fwd_edges`. Measured apples-to-apples on `master` + `#4027` (ordinary release, Callgrind 3.22.0, `screen.md` `U` formula), **W1 beats S in all 4/4 cells**:
   - `wiki-D`: −0.134% (−1.17M U, −2.67M Ir, −25.8k Bcm, −2.0k DLmr)
   - `wiki-J`: −0.129% (−1.14M U, −2.80M Ir, −22.8k Bcm, +2.4k DLmr)
   - `h06-D`:  −0.118% (−0.94M U, −2.00M Ir, −20.1k Bcm, −14.3k DLmr)
   - `h06-J`:  −0.131% (−1.05M U, −1.90M Ir, −32.6k Bcm, −10.6k DLmr)
   Structurally, H81 replaces the `aa_bands` search entirely (`Prefix::positions` + `Prefix::find` on `r.strips`, `o.bands`, and `PrefixQueues`), so S (`sparse::recover` populating `aa_bands`) cannot stack on top of H81. **Kept H81's W1/positioned path; dropped S.** Never sum their savings.
3. **Adding LB64 on top of H81 (step 4):** Composed cleanly in `patches/combined-h81-lb64.patch` (0 new `unsafe` lines; every new file carries `#![forbid(unsafe_code)]`; uses `safe_arch = "=0.7.4"`):
   - Fixed both `e >> self.bits >= 256` literal checks in H81's `Prefix::compare` to `self.lens[(e >> self.bits) as usize] != 1` (LB64 stores literals at `512..768`).
   - Added `need_flags: bool` to `sq_moment::at_seal` so H81's `positioned = true` blocks run `compute::<false>` instead of `compute::<true>` (skipping redundant quartet/suffix scanning).
   - Parameterized `sq_layout::edit::<const ORDERED: bool>` and passed `reuse_hits: bool` on the cold retry after `layout.exchange`, because `Prefix::positions` converts positioned packets into resolved hits in place (and clears `o.rle_meta.positioned`).
   - **Matched AOT result (`+avx2,+pclmulqdq,+sse4.1,+ssse3`):** LB64 **gains in both `D` and `J` on `wiki`** (`−1.734% D / −1.289% J` incremental over `h81_aot`, **−5.099% D / −4.660% J** combined over matched `stock_aot`). **Kept LB64** for the i9 comparison.
   - **Important `h06` (distinct c06) caveat:** On `h06` (142 distinct c06 blocks), only **4 / 136** (2.9%) Programs stay certified in LB64's 512-slot width-class buckets (vs **219 / 233** = 94.0% on `wiki`). `h06` pays LB64's `begin()` + sparse dictionary misses (`+297k..+301k DLmr`), so LB64 regresses **`+0.589% D / +0.534% J`** relative to `h81_aot` on `h06` (though combined `H81+LB64` still beats `stock_aot` by `−1.614% D / −1.658% J` on `h06`). Therefore the i9 comparison includes all three matched arms (`stock_aot`, `h81_aot`, `h81_lb64`) in both layouts and requires `h06` reporting alongside Wikidata ×4.

## Combined Callgrind results (never summed; measured directly)

Parameters: Valgrind Callgrind 3.22.0, `--cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64`.
Formula (from H81 `screen.md`): `U = Ir/4 + 14*(Bcm+Bim) + (D1mr+D1mw) + 4*(DLmr+DLmw) + 8*I1mr`.
Boundary: single-worker `probe_plan_step` + `probe_finish_step` over every block (`wiki`: 431 blocks, 233 Programs; `h06`: 142 distinct blocks, 136 Programs). Full table in [`results/summary.tsv`](results/summary.tsv) and [`results/summary.json`](results/summary.json).

| Comparison | cell | `U_den` | `U_num` | `ΔU%` | `issue%` | `double%` | `ΔIr` | `ΔBcm` | `ΔDLmr` | `ΔDLmw` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `w1` / `s` (ord) | `wiki-D` | 872,904,681 | 871,735,861 | **−0.134%** | −0.116% | −0.143% | −2,671,267 | −25,813 | −1,973 | +252 |
| `w1` / `s` (ord) | `wiki-J` | 884,944,656 | 883,801,606 | **−0.129%** | −0.119% | −0.134% | −2,798,401 | −22,820 | +2,401 | −414 |
| `w1` / `s` (ord) | `h06-D` | 796,290,642 | 795,354,731 | **−0.118%** | −0.096% | −0.128% | −1,999,475 | −20,102 | −14,340 | −5,724 |
| `w1` / `s` (ord) | `h06-J` | 807,619,821 | 806,565,827 | **−0.131%** | −0.089% | −0.151% | −1,898,603 | −32,618 | −10,627 | −5,672 |
| `h81` / `stock` (ord) | `wiki-D` | 884,923,645 | 852,829,337 | **−3.627%** | −2.869% | −3.997% | −66,723,913 | −985,308 | −155,407 | −79,975 |
| `h81` / `stock` (ord) | `wiki-J` | 898,023,454 | 865,551,923 | **−3.616%** | −2.987% | −3.926% | −70,961,652 | −937,555 | −154,239 | −80,305 |
| `h81` / `stock` (ord) | `h06-D` | 806,884,748 | 787,124,377 | **−2.449%** | −1.906% | −2.715% | −40,402,853 | −631,039 | −89,102 | −37,799 |
| `h81` / `stock` (ord) | `h06-J` | 819,200,604 | 799,202,908 | **−2.441%** | −2.034% | −2.642% | −44,081,222 | −585,023 | −80,262 | −39,416 |
| `h81_aot` / `stock_aot` | `wiki-D` | 876,578,299 | 846,561,978 | **−3.424%** | −2.416% | −3.914% | −55,378,831 | −1,049,574 | −149,999 | −61,675 |
| `h81_aot` / `stock_aot` | `wiki-J` | 889,819,829 | 859,436,331 | **−3.415%** | −2.500% | −3.863% | −58,566,436 | −1,016,720 | −147,550 | −63,361 |
| `h81_aot` / `stock_aot` | `h06-D` | 799,560,773 | 782,048,007 | **−2.190%** | −1.394% | −2.577% | −29,153,776 | −685,335 | −77,684 | −15,341 |
| `h81_aot` / `stock_aot` | `h06-J` | 811,711,556 | 794,010,368 | **−2.181%** | −1.473% | −2.528% | −31,495,857 | −656,385 | −82,052 | −14,068 |
| `h81_lb64` / `h81_aot` | `wiki-D` | 846,561,978 | 831,880,596 | **−1.734%** | −3.703% | −0.764% | −82,814,376 | +342,573 | +480,805 | −86,073 |
| `h81_lb64` / `h81_aot` | `wiki-J` | 859,436,331 | 848,356,309 | **−1.289%** | −3.008% | −0.434% | −68,699,445 | +344,732 | +480,496 | −86,178 |
| `h81_lb64` / `h81_aot` | `h06-D` | 782,048,007 | 786,654,000 | **+0.589%** | +0.185% | +0.788% | +3,812,816 | +89,231 | +297,046 | +127,223 |
| `h81_lb64` / `h81_aot` | `h06-J` | 794,010,368 | 798,253,016 | **+0.534%** | +0.206% | +0.697% | +4,348,041 | +53,687 | +301,075 | +124,461 |
| **`h81_lb64` / `stock_aot`** | **`wiki-D`** | 876,578,299 | 831,880,596 | **−5.099%** | −6.030% | −4.647% | −138,193,207 | −707,001 | +330,806 | −147,748 |
| **`h81_lb64` / `stock_aot`** | **`wiki-J`** | 889,819,829 | 848,356,309 | **−4.660%** | −5.433% | −4.280% | −127,265,881 | −671,988 | +332,946 | −149,539 |
| `h81_lb64` / `stock_aot` | `h06-D` | 799,560,773 | 786,654,000 | **−1.614%** | −1.212% | −1.810% | −25,340,960 | −596,104 | +219,362 | +111,882 |
| `h81_lb64` / `stock_aot` | `h06-J` | 811,711,556 | 798,253,016 | **−1.658%** | −1.270% | −1.849% | −27,147,816 | −602,698 | +219,023 | +110,393 |

Plan/finish split for `h81_lb64` vs `h81_aot`:
- `wiki-D`: plan `+9,629,610` (+1.473%), finish `−24,310,991` (−12.610%), total `−14,681,381` (−1.734%)
- `wiki-J`: plan `+7,587,805` (+1.139%), finish `−18,667,828` (−9.651%), total `−11,080,022` (−1.289%)
- `h06-D`:  plan `+3,983,466` (+0.640%), finish `+622,527` (+0.389%), total `+4,605,993` (+0.589%)
- `h06-J`:  plan `+3,496,893` (+0.552%), finish `+745,756` (+0.464%), total `+4,242,648` (+0.534%)

Note on static target features: `h81_aot` vs `h81` (ordinary) shifts `U` by `−0.735% D / −0.707% J` on `wiki` and `−0.645% D / −0.650% J` on `h06`. All LB64 comparisons above use **matched** `+avx2,+pclmulqdq,+sse4.1,+ssse3` builds with identical `Cargo.toml`/`Cargo.lock`. **Production adoption of LB64 still requires runtime dispatch + independent B5 review of any `unsafe` dispatch wrapper.**

## Correctness

Full receipt: [`results/exactness.txt`](results/exactness.txt). All 12 isolated binaries (distinct SHA-256) passed:
- `decode_parallel(10)` byte-exact on `wiki` (431 blocks, 209,700,196 B), `x4` (838,800,784 B), `h06` (142 distinct blocks, 122,400,000 B), and all 6 guard corpora (`onebyte`, `pattern`, `random`, `records`, `runs`, `text`).
- `#4027` reader routes (`BzReader::new`, `BzReader::parallel(4)`, `mibz2::decode`) byte-exact on `wiki`, `h06`, and `runs`.
- 716 deterministic malformed and boundary inputs (697 errors, 19 successes) matched `stock-D` identically on both `decode_parallel(10)` and `decode`.
- Single-worker probe verified 431/431 `wiki` blocks (233 Programs) and 142/142 `h06` blocks (136 Programs) across all 14 binaries (including `stock_aot-D/J`).
- Full library suite on `h81_lb64` (`taskset -c 0-3`): **351 passed, 0 failed, 7 ignored** in both `D` and `J`; `wikidata_x4_programs_accepted` passed with 838,800,784 B and 932 accepted Programs in both `D` and `J`.

## Relation to #4097, #4100, and #4101

Those three PRs are **left completely unchanged**:
- **#4097** (`bench-ordered-rank-j3-i9`, W1 only, pinned `6ce44e19`): tests only W1 (`aa_bands` removal before wiring) on the older `935239c7` base. Here W1 is **superseded by full H81** (ported past `#4027`).
- **#4100** (`bench-direct-handoff-volume-i9`, S + stage ledger, pinned `df265e07`): S loses to W1 in 4/4 cells (`+0.12%..+0.13% U`) and cannot stack with H81's replacement of `aa_bands`. **S is dropped** from this combined candidate. The diagnostic stage-ledger portion of #4100 is orthogonal and untouched.
- **#4101** (`bench-settled-word-quanta-i9`, FIUW8 only, pinned `2622ecdb`): tests the earlier FIUW8 variant over `1e842bc1`. This PR tests the stronger **LB64** variant composed directly on top of **H81** (with `compute::<false>` synergy and `h81_aot` included in the same matched run so hardware evidence cleanly separates H81 from LB64).
