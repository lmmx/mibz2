# Cheap strip constructor (`decoder-composition--cheap-strip-constructor`)

Investigation entered under `decoder-composition` (mechanism: `low-pressure-strip-builder`,
draws on `9f4ade92d75d829406659ce557f41001a2473dd4:research/composition-probes/stable-strip-positions/{HANDOFF,P75}.md`
and `docs/journal/2026-12-22-ground-up-decoder.md`).

Destination: 83.88 ms on Wikidata x4 `decode_parallel` at 10 threads on the i9-10900K (vs 125.77 ms for 0.5.38).
All measurements here are deterministic Valgrind Callgrind guest counts
(`U = Ir/4 + 14*(Bcm+Bim) + (D1mr+D1mw) + 4*(DLmr+DLmw) + 8*I1mr`), never cloud wall timings.
No production edits to `src/`, no GPU, no PGO, no stored index, no CPU-model checks, no new `unsafe` code.

**Base pin:** `935239c7f9eabd1a01b87fd8a29988d78bde0fb6` (same Rust base as H81 for apples-to-apples comparison).
PR #4097 (W1) is untouched. No i9 attempt was queued or signalled.

## Summary verdict

**`b2v9` (3-pass `Split-F-Merge` with fixed-size zero-bounds-check cell views and full-overlap `G ∩ I` intersection) clearly beats both H81 and stock on the complete worker across both code layouts (`D`, `J`), on held-out and distinct `h06` blocks, passing every exactness and malformed-input gate with zero `unsafe`.**

On the same machine, toolchain (`rustc 1.99.1`), glibc and Callgrind (`3.22.0`) as rebuilt `stock` and `h81` controls:

- **Held-out total (`plan+finish+emit`) vs H81:** `0.995578` (**−1.921M U, −0.442%**, D) / `0.995560` (**−1.957M U, −0.444%**, J).
- **Held-out worker (`plan+finish`) vs H81:** `0.994415` (**−1.870M U, −0.559%**, D) / `0.994313` (**−1.939M U, −0.569%**, J).
- **Distinct `h06` total vs H81:** `0.997624` (**−1.869M U, −0.238%**, D) / `0.997749` (**−1.797M U, −0.225%**, J).
- **Held-out total vs stock:** `0.960170` (**−17.945M U, −3.98%**, D) / `0.959936` (**−18.315M U, −4.01%**, J).
- **Branch mispredicts vs H81:** **`−228k` to `−304k Bcm`** across all splits/layouts (**`−712k` to `−936k Bcm`** vs stock).
- **Hardware risk to test on i9:** vs `h81`, `b2v9` trades `+3.61M` to `+7.08M Ir` (`issue_only` 1.003–1.005), `+224k` to `+344k D1`, and `+40k` to `+94k DL` for `−228k` to `−304k Bcm` (`double_misses` 0.989–0.995). Against `stock`, `b2v9` wins on every single metric simultaneously (`dIr`, `dBcm`, `dD1`, `dDL`).

`b1` (`split-h81`, outlining H81 unchanged) **loses to local H81 on every split and layout** (`+0.91M` to `+1.60M U`, `+0.16%` to `+0.26%`), confirming that register-pressure relief alone does not fix H81's cost without eliminating `consume!` and expanding `G ∩ I`.

## 1. Exact breakdown of H81's +45–48% builder cost over stock (training, 117 direct blocks, 375,526 strips)

From the archived Callgrind profiles (`stock-sim-{D,J}`, `h81-sim-{D,J}`, `stock-worker-{D,J}`, `h81-worker-{D,J}`, `callgrind-3.24.0`):

### Outlined builder (`rank_nodes_from_edges` vs `position_nodes`, D layout)

| Scope | `stock-sim-D` U | `h81-sim-D` U | Delta U | `Ir` delta | Scalar spills (stock → h81) | `Bcm` (stock → h81) |
|---|---:|---:|---:|---:|---:|---:|
| Total `nodes` | 17.232M | 25.527M | **+8.295M (+48.1%)** | +17.764M | 5.99M → **14.84M** (+8.86M) | 239.7k → **483.2k** (+243.5k) |
| `L` loop | 10.721M | 8.688M | −2.033M | −3.309M | 5.61M → 6.43M | 114.5k → 13.5k (−101.0k) |
| `F` loop | 6.313M | 14.980M | **+8.667M (+137%)** | +17.690M | **0.38M → 8.41M (+8.04M)** | **123.9k → 417.6k (+293.7k)** |
| — `F_rank` | (in F) | 2.954M | — | — | 1.88M | 123.7k |
| — `F_other` (`consume!`) | (absent) | **9.450M** | — | — | 2.78M | **293.1k (4.10M U)** |
| — `S_install` | (in F) | 2.576M | — | — | **3.76M (10/strip)** | 0.8k |
| `close` + `gather` | 0.073M | 1.618M | +1.545M | +3.142M | 0.01M (+0.42M in `gather`) | 0.4k → 51.1k |

(`J` layout matches closely: `nodes` 17.929M → 26.059M, +8.130M U (+45.3%); scalar spills +8.86M; `Bcm` +244.8k.)

### Inlined worker (`induced_out_scratch_flat_with::<Narrow>`)

| Loop | `stock-worker-D` | `h81-worker-D` | `stock-worker-J` | `h81-worker-J` |
|---|---:|---:|---:|---:|
| `L` | 10.953M U (spill 6.13M, Bcm 115.1k) | 8.593M U (spill 6.80M, Bcm 13.2k) | 11.312M U (spill 6.13M, Bcm 114.0k) | 8.789M U (spill 6.80M, Bcm 13.5k) |
| `F` | 6.502M U (spill 1.13M, Bcm 124.0k) | **15.638M U (spill 9.13M, Bcm 416.2k)** | 6.595M U (spill 1.13M, Bcm 124.0k) | **16.357M U (spill 9.13M, Bcm 445.1k)** |
| `L+F` | 17.455M U (spill 7.25M) | **24.231M U (spill 15.93M)** | 17.907M U (spill 7.25M) | **25.146M U (spill 15.93M)** |

**Root causes of H81's +8.30M U builder excess:**
1. **Register-spill explosion (+8.68M extra scalar spills in worker = +2.17M U issue):** `#[inline(always)] project_gaps` keeps L, F, `consume!`, `active`, `base`, `write`, `meta`, and `image` all live in one frame; `F` alone jumps from 1.13M to **9.13M** scalar spills (24.3/strip, 10/strip just in `S_install`).
2. **`consume!` two-pointer merge branch mispredicts (+293k Bcm = +4.10M U):** six nested conditional branches (`while r < d` 166k, `d < r` 38k, `l == b` / `l < b` 88k). An 8-bit gshare simulator reproduces this count to 0.6% (`294,977` vs `293,149`).
3. **4-word `image` scatter & `gather` (+1.55M U in `close`/`gather`, +0.48M U `D1mw`/`DLmw` at `88f8f`):** 16 B/entry scattered across 256 byte buckets (`101,891 D1mw`, `93,970 DLmw`).

## 2. P75 slot ownership verdict: **CLOSED ON COST**

Supply proof ([`p75.py`](p75.py)) executed on all 117 training blocks (`stock.trace`), 52,015 `p72.small()` synthetic cases, width-32,768 decline test, and 21,845-strip (`last=65,536`) stress test:
- Training: **117/117 passed** (`ns=375,526`, `last=780,634`, `pos_b=491,604` — exact match to P73, `neg_b=289,030`, `neg_a=303,887`).
- Moving-guide overlap: **117/117 ok**, `max(4*(last+1)-(guide+2*at)) = 0`.
- All three layouts fit 117/117 training blocks (`max_width=27,232`, `max_id=9,043`); Layout 3 declined as required at `last=65,536`.
- Fixed views (early / late): `4096` pos_B 16/36, cells 0/12; `8192` pos_B 111/117, cells 28/109; `16384` all 117/117.
- Synthetic: `p72.small()` 52,011 ok, 4 declined; `width=32,768` properly declined.

**Cost closure:** P74 bounded P73/P75's gross budget at **≤10.508M U** *before* charging `owner[v]` lookups on 1.11M BM8 steps, mate/slot link updates, extra `(owner, prev)` writes for 491,604 positive B slots inside already-spilling L/F, bounds checks, or cold paths. P75 does not remove `consume!` (293k Bcm = 4.10M U) or the register-spill explosion. Closed on cost; no BM8 slot-ownership kernel built.

## 3. Ten builder designs and ablation ([`sim_ablation.tsv`](sim_ablation.tsv))

| ID | Design | Status / Result |
|---|---|---|
| B1 | `split-h81` | **Built & measured in worker D/J:** loses to local H81 on all 6 pairs (`+0.91M` to `+1.60M U`, `+0.16%` to `+0.26%`) |
| B2 | `v9-fixed-view-lean` (`b2v9`) | **Champion — built & fully validated in D/J:** 3-pass `Split-F-Merge` (`build_l_v9` 8.55M + zero-spill `build_f_s_v9` 3.68M + lean `merge_v9_fast` 11.37M = **23.600M U** self on worker-D train; **100% safe Rust**) |
| B3 | `v6-trimmed-merge` | Superseded by `b2v9` |
| B4 | `image-2w` | Deferred follow-up (not needed to clear gate) |
| B5 | `l-decoupled-before` (`b2v6`) | Closed: `compute_active` added `+52k Bcm` (`+0.33M U` vs `b2v5`) |
| B6 | `v9-no-c-join` | Rejected on paper: coalescing removes 108,306 nodes |
| B7 | `f-two-state-aligned` | Closed on paper (gshare8: 308,574 Bcm > H81 294,977) |
| B8 | `drain-disjoint-cmov` | Closed on paper (gshare8: 165,217 Bcm) |
| B9 | `p75-slot-ownership` | Closed on cost (§2) |
| B10 | `u128-cell-store` | Deferred secondary micro-opt |

Two additional targeted ablations tested on `b2v9` (`b2v10a`, `b2v10b`, both passed 431+142 exactness):
- **`b2v10a`** (tight `g_off = 4*most`, dropping fixed `&mut [u32; 65536]` view): added **`+16.44M Ir` (`+4.73M U`)** of bounds checks (`build_f_s_v9` 13.03M → 21.41M Ir; `merge_v9_fast` 28.58M → 36.64M Ir) while `DLmw` did not improve (`339k → 342k`, `DLmr` −783). **Closed** — `b2v9`'s fixed-size `[u32; 65536]` / `[[u32; 4]; 16384]` views eliminate 16.4M instructions in pure safe Rust.
- **`b2v10b`** (tight `g_off` + `[u32; 3]` `i_out` carrying `succ_id`): reduced `merge_v9_fast` `D1mr` by `25k` (`210.7k → 185.7k`) but cost `+18.8k D1mw` and `+15.5k DLmw` in `build_f_s_v9` (net worse). **Closed.**

## 4. Final apples-to-apples worker scores (all local `callgrind-3.22.0`, [`worker_scores_local.tsv`](worker_scores_local.tsv))

**Environment reconciliation:** Rebuilding `h81-worker-{D,J}` locally on Ubuntu 24.04 (`callgrind-3.22.0`) vs the archived Debian `callgrind-3.24.0` traces showed a systematic `+1.51M Ir` / `+1.38M Dw` (`+0.37M` to `+0.74M U`) baseline shift across all arms (`emit` `+47,912 Ir`, `worker - middle` `+1.364M Ir`). All comparisons below therefore use locally rebuilt `stock`, `h81`, `b1`, and `b2v9` binaries under the exact same toolchain and Valgrind build.

| Split | Layout | Scope | `stock` U | `h81` U | `b1` U (`/h81`) | **`b2v9` U (`/h81` \| `/stock`)** | `b2v9−h81` `dBcm` | `dIr` | `dD1` | `dDL` | `Ir`-only `/h81` | `2x`-miss `/h81` |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `train` | D | total | 434.269M | 417.823M | 418.869M (`1.0025`) | **415.911M (`0.9954` \| `0.9577`)** | −228,481 | +3.61M | +224k | +40.4k | 1.0032 | 0.9915 |
| `train` | J | total | 440.585M | 423.881M | 424.787M (`1.0021`) | **421.999M (`0.9956` \| `0.9578`)** | −234,360 | +3.98M | +224k | +44.5k | 1.0035 | 0.9916 |
| `held` | D | worker | 350.881M | 334.878M | — | **333.008M (`0.9944` \| `0.9491`)** | −235,009 | +3.96M | +232k | +50.6k | 1.0044 | 0.9894 |
| `held` | D | total | 450.535M | 434.512M | 435.621M (`1.0026`) | **432.590M (`0.9956` \| `0.9602`)** | −238,824 | +3.96M | +234k | +50.5k | 1.0035 | 0.9917 |
| `held` | J | worker | 357.245M | 340.909M | — | **338.970M (`0.9943` \| `0.9488`)** | −246,673 | +4.37M | +231k | +47.6k | 1.0048 | 0.9890 |
| `held` | J | total | 457.145M | 440.787M | 441.769M (`1.0022`) | **438.830M (`0.9956` \| `0.9599`)** | −248,008 | +4.37M | +234k | +47.5k | 1.0037 | 0.9915 |
| `distinct` | D | total | 806.844M | 786.841M | 788.437M (`1.0020`) | **784.972M (`0.9976` \| `0.9729`)** | −294,949 | +6.17M | +344k | +93.6k | 1.0030 | 0.9950 |
| `distinct` | J | total | 819.102M | 798.529M | 799.784M (`1.0016`) | **796.731M (`0.9977` \| `0.9727`)** | −303,785 | +7.08M | +342k | +84.4k | 1.0033 | 0.9950 |

**Stage mechanism (`b2v9 − h81`, local):** `b2v9`'s full-overlap `G ∩ I` intersection pre-eliminates **10,692,603 bytes** on training vs H81's 8,911,504 (+20.0% more removed bytes, with 702,282 vs 672,328 nodes, +4.45%). That alone cuts `eliminate` by:
- `train`: **−1.111M U (D, −53.5k Bcm)** / **−1.149M U (J, −56.3k Bcm)**
- `held`: **−1.392M U (D, −66.9k Bcm)** / **−1.428M U (J, −69.5k Bcm)**
- `distinct` (`h06`): **−3.253M U (D, −141.5k Bcm)** / **−3.296M U (J, −144.5k Bcm)**

Meanwhile, `b2v9`'s three outlined passes cut `build_f_s_v9` to **3.676M U (351 Bcm, 373k spills)** — 2.64M U faster than stock F — leaving `merge_v9_fast` at **11.371M U (256.3k Bcm)**.

## 5. Scorecard vs frozen forecast (`778b73693`)

| Candidate | Forecast `nodes` / H81 | Measured | Forecast held worker / H81 | Measured (D / J) | Forecast verdict |
|---|---:|---:|---:|---:|---|
| B1 (`split-h81`) | 0.86–0.96 | **1.061** (`26.93M` vs `25.37M`, sim-D) | 0.992–0.998 | **1.0026 / 1.0022** total | **MISS** — outlining kept `consume!` and spills |
| B2 (`b2v9`) | 0.78–0.92 | **0.930** (`23.60M` 3-fn self vs `25.37M`) | 0.985–0.996 | **0.9944 / 0.9943** worker | **HIT** on worker (0.9943–0.9944); **near miss** on builder ratio (0.930 vs 0.920) because `merge_v9_fast` stayed at 256k Bcm after `select_unpredictable` proved too instruction-heavy (`b2v7`) |

## 6. Validation matrix (`b2v9`, both `D` and `J`)

| Check | Layout D | Layout J |
|---|---|---|
| Exact `wiki` (209,700,196 B, 10 threads) | PASS | PASS |
| Exact `x4` (838,800,784 B, 10 threads, SHA-256 `02949df2...`) | PASS | PASS |
| Exact `h06` distinct (122,400,000 B, 10 threads) | PASS | PASS |
| Fault mutations vs stock oracle ([`faults-b2v9-D.json`](faults-b2v9-D.json), [`faults-b2v9-J.json`](faults-b2v9-J.json)) | **1,606/1,606 exact** (75 ok, 1,531 errors; `responses_sha256: 381b277e...`, `detail_sha256: acbafc86...`) | **1,606/1,606 exact** (identical digests) |
| `cargo test --release --locked --lib` | **342 passed, 0 failed, 7 ignored** (142.89s) | **342 passed, 0 failed, 7 ignored** (148.34s) |
| `wikidata_x4_programs_accepted` | **932 programs accepted** (838,800,784 B, 2.17s) | **932 programs accepted** (838,800,784 B, 2.26s) |
| Census ([`census_summary.tsv`](census_summary.tsv)) | `wiki`: 233 Programs (`max_nodes/most=0.851`, 0 spirals, 1 with `ns<16`, 5 with min arena `< 65536+4*(ns+2)` — only 4 non-trivial before stream high-water growth); `h06`: 136 Programs (`max_nodes/most=0.874`, 0 spirals, 0 fallbacks) | same |
| New/changed `unsafe` | **0 lines** (`b2v9-vs-h81.patch` is 491 lines in `retained.rs` only; `b2v9-vs-base.patch` verified clean apply to `935239c7f9eabd1a01b87fd8a29988d78bde0fb6`, round-trip `-R b2v9-vs-h81.patch` matches archived `h81.patch` byte-for-byte) | same |

## 7. Frozen i9 cooperative registration & decision rule

Registered (NOT queued and NOT signalled) in `bench/cooperative/bench-cheap-strip-constructor-i9.json` via [`child.sh`](child.sh).

- **Question:** Does `b2v9`'s −239k to −304k fewer branch mispredicts and +20% pre-eliminated bytes beat both `stock` and `h81` in unpinned 10-thread `decode_parallel` wall time on Wikidata x4 (838,800,784 B) on the i9-10900K in both `D` and `J` code layouts, despite `+3.6M` to `+7.1M Ir` and `+40k` to `+94k DL` vs `h81`?
- **Frozen forecast (no i9 time measured yet):**
  - `b2v9 / h81` wall ratio on Wikidata x4 at 10T: `0.992–1.002` (D) and `0.992–1.002` (J); `b2v9 / stock` wall ratio: `< 0.975` in both layouts.
  - Because `issue_only` vs `h81` is `1.003–1.005` while `2x`-miss is `0.989–0.995`, the i9 run directly distinguishes whether Comet Lake's branch-mispredict penalty dominates `b2v9`'s extra instructions and LL misses.
- **Decision rule:** Score the complete matched grid only (`stock`, `h81`, `b2v9` and `stock32`, `h8132`, `b2v932`). STOP on any contract/digest failure. Advance `b2v9` over `h81` for rebase/integration study only if median paired `b2v9/h81` wall `< 1.000` **and** `b2v932/h8132` wall `< 1.000` on Wikidata x4 at 10T with no regression on `h06` distinct. Otherwise prefer `h81` (if `h81/stock < 1.000`) or STOP. No production adoption without a separate PR and exact-head review.
