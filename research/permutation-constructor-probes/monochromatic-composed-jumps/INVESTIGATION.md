# Investigation: Monochromatic Composed Jumps and the Boundary-Seeded Derived-Column Acquisition Floor

Append-only record for `permutation-constructor-golf--monochromatic-composed-jumps` (mechanism
`monochromatic-band-composed-jump-constructor`, session `2dba44ba9022`). Frozen pre-data registration
at commit `593b600a3767d91ffbc90b71e936eca8743acb15` ([`registration.md`](registration.md), SHA-256
`044fc9e081450879a649558ab137b7c6efc4d8fed74c3b39a5b21a4b585ec510`).

**Disposition (Stage 2 frozen Go/No-Go gate): STOP AT STAGE 2 — SHARP MECHANISM SPLIT & SCOPED FLOOR OBSTRUCTION.**
No Stage 3 wall timing was executed because the frozen Stage 2 combined-work gate (`W_best <= 18.0M`
or `<= 13.53M` OpenCells parity) failed decisively (`W_best = 21.60M = 1.597× OpenCells`, even after
removing `54.7%` of chase work and `34.4%` of spelling work).

---

## 1. Pins and Environment

- **Base commit:** `origin/master` `f51d6b71` (incorporating `#2578` `w5` and `#2580`).
- **Frozen registration:** `593b600a3767d91ffbc90b71e936eca8743acb15` (`registration.md`, SHA-256 `044fc9e0…c510`).
- **Corpus:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452`, 12 windows `w00..w11`,
  `bzip2` shim for `lbzip2`, libbzip2 + mibz2 + corpus SHA-256 checked):
  `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` total blocks, `233`
  Open-admitted via `src/open_core.rs` byte-identical to `#2561` / `#2578`; primary held-out = last
  `116` blocks, `104,398,845` B; secondary replication split = first `117` train blocks, `105,298,817` B).
- **Code & build:**
  - Stage 1 exhaustive Python 3 stdlib oracle: [`check_jumps.py`](check_jumps.py) (`cbe6a8d8…df9a`).
  - Stage 2 standalone `#![forbid(unsafe_code)]` Rust crate: [`src/main.rs`](src/main.rs)
    (`d8e32362…856c`), [`src/open_core.rs`](src/open_core.rs) (`92a27156…5382`), `cargo fmt --check`
    and `cargo clippy --release --all-targets -- -D warnings` clean; release binary SHA-256
    `d98a112e25bd80c966805117f84c9824351739d5a6e765c4429f284de608d473`.
  - Pure mathematics, exhaustive exactness verification, and operation-count census only (no wall timing,
    no catalogue row, no production/root code edits).
- **Raw artifacts & manifest:** `data/stage1_oracle.json`, `data/stage2_heldout.tsv`,
  `data/stage2_heldout.log`, `data/stage2_train.tsv`, `data/stage2_train.log`, `data/env.txt`,
  `data/SHA256SUMS`, and [`findings.tsv`](findings.tsv).

---

## 2. Stage 1: Exact Theorems (Theorems 1–5) & Exhaustive Oracle (`0` Failures)

Let `L[0..n)` be any string (extended BWT of its stable-`LF` cycles, `FL = LF^-1`) with `r` maximal
equal-letter `L`-runs `R_j = [u_j, u_j + ℓ_j)` (`c_j = L[u_j]`) and corresponding `F`-bands
`B_m = [a_m, a_m + ℓ_m)` sorted by `a_m`, where `FL(a_m + δ) = u_m + δ` and `LF(u_j + δ) = a_{π(j)} + δ`.
Let `A = I(w) ∪ {orig_ptr}` (or `I(w)` without `orig_ptr`), `G_in(A) = {g : {g, g+1} ⊆ A}`, and
`G_touch(A) = {g : |{g, g+1} ∩ A| = 1}`.

### Theorem 1 (Whole-Band `FL`-Unary Jump Contraction — `C1`)
On the `r_w2` width-`>= 2` `F`-bands, define `B_m ->_FL B_{m'}` iff `R_m ∩ A = ∅` and `R_m ⊆ B_{m'}`.
1. **Width monotonicity:** `B_m ->_FL B_{m'}` implies `ℓ_m <= ℓ_{m'}` (since `|R_m| = ℓ_m <= |B_{m'}| = ℓ_{m'}`).
2. **Periodic cycles:** Every directed cycle in `->_FL` consists of equal-width bands completely disjoint
   from `A` (detected in `O(r_w2)` time; no seed entering such a cycle ever hits `A`).
3. **Zero-split exactness:** Path compression of `->_FL` runs in `O(r_w2)` time with `0` splits and
   contracts every maximal chain `B_{m_0} ->_FL ... ->_FL B_{m_t}` into one affine jump
   `(dest_band = m_t, Δ_tot = Σ(u_{m_i} - a_{m_i}), steps = t, word = c_{m_0}…c_{m_{t-1}})`, preserving
   exact first-hit gaps, hit depths, touch stops, deaths, and chase word factors for every interior gap
   of `B_{m_0}`. ∎

### Theorem 2 (Span-Deferred Wavefront Group Jumping — `C2`)
Represent a sorted group of surviving seeds `g_1 < … < g_s` inside `B_m` as
`(band = m, base = g_1, offsets = [0, g_2 - g_1, …, g_s - g_1], depth, shared_word)`.
Under `Λ⁻¹` (`FL`), `base' = base + (u_m - a_m)` maps the entire group's gap span into row interval
`[base', base' + δ_s + 2)`. Whenever `[base', base' + δ_s + 2)` lies inside a single `F`-band `B_{m'}`
and is disjoint from `A`, **all `s` seeds advance in `O(1)` time** (`base <- base'`, zero per-seed writes,
shared letter `c_m` appended once). Partitioning occurs only on an actual `F`-band split or `A`-hit/touch,
reproducing the exact multiset of hits, depths, touch stops, deaths, and chase words as single-step `Λ⁻¹`. ∎

### Theorem 3 (Dual `LF`-Unary Contraction & Seed/Non-Unary Duality — `S2`)
Define `R_j ->_LF R_{j'}` iff `B_j ∩ A = ∅` and `B_j ⊆ R_{j'}` (equivalently `L` is monochromatic on `B_j`).
1. Every width-1 `L`-run (`ℓ_j = 1`) whose singleton `B_j = {a_j}` lies outside `A` is trivially `LF`-unary.
2. **Exact Seed/Non-Unary Duality:** A width-`>= 2` `L`-run `R_j` with `B_j ∩ A = ∅` is `LF`-**non-unary**
   if and only if `B_j`'s interior contains at least one `L`-run boundary `τ` (which is precisely a step-0
   surviving seed `τ ∈ S_1` or step-0 hit).
3. Contracting `->_LF` creates `0` splits and preserves exact reverse return words and source anchors `LF^d(y) ∈ A`. ∎

### Theorem 4 (Bijective Orbit Disjointness of `LF` Spelling)
Because `LF` is a bijection on `[0, n)`, for any choice of one representative anchor `x_j ∈ A` per derived
run `j = 0..r_D-1`, the `r_D` backward `LF` spelling walks from `x_j` until first return to `A` are
**pairwise vertex-disjoint** in `[0, n)`. Zero row-level sharing is possible: any spelling method that walks
single rows without run/interval contraction or trie/DAG factorisation visits `Σ |w_j|` distinct rows. ∎

### Theorem 5 (Universal `L`-Run Coverage of Derived-Run Spelling — New Structural Theorem)
For any extended BWT `L` and anchor set `A`, the set of `L`-runs visited by the backward `LF` walks of
the first anchors `{dest_lo_j}` of the derived runs on `A` equals **precisely** the set of all `L`-runs
intersecting at least one cycle that meets `A`. In particular, for every single-cycle BWT (and every
multi-cycle BWT with a hit on every cycle), **`100.00%` of all `r` `L`-runs** are visited by derived-run
spelling.

**Proof.** Let `R_j` be any `L`-run containing a row `y` on a cycle meeting `A`. Let `d >= 0` be minimal
such that `x := FL^d(y) ∈ A` (so `y = LF^d(x)` with `0 <= d < |word(B)|` where `B = [dest_lo, dest_lo + w)`
is the derived run containing `x`). If `LF^d(B)` straddled an `L`-run boundary `τ`, then `L[LF^d(x_1)] != L[LF^d(x_2)]`
for two rows in `B`, giving distinct `(d+1)`-th reverse return-word letters inside the same derived run `B`
(contradiction). Hence `LF^d(B) ⊆ R_j`, so `LF^d(dest_lo) ∈ R_j`. Conversely, every visited row lies on a
cycle meeting `A`. ∎

### Stage 1 Exhaustive Oracle Results (`check_jumps.py`, `data/stage1_oracle.json`)

Checked exhaustively over ALL strings in `{a,b}^{1..12}` (`8,190`) and `{a,b,c}^{1..8}` (`9,840`) —
`18,030` extended BWTs including non-primitive and multi-cycle — plus `130` explicit `orig_ptr` / periodic
/ Sturmian (`fib_5..fib_9`) / multi-cycle cases (`37.45 s`):

| Quantity | Exhaustive count | Failures |
|---|---:|---:|
| Strings `L` (all extended BWTs) | 18,030 | 0 |
| Context cases `(L, A)` checked (Theorems 1–5 + `S3_FL`) | 180,206 (`+ 130` synthetic) | 0 |
| Derived runs verified (`S2_LF` + `S3_FL` + Theorem 4) | 331,519 | 0 |
| Full-coverage cases (Theorem 5: `100%` of `r` `L`-runs) | 44,346 | 0 |
| `FL`-unary / `LF`-unary edges verified | 97,795 / 632,804 | 0 |
| `FL` / `LF` `A`-disjoint periodic cycles handled | 49,575 / 149,261 | 0 |
| Multi-seed `J2_span` group jumps verified | 1,078 | 0 |

---

## 3. Stage 2: Held-Out Wikidata Operation-Count Census & Floor Dissection

Primary held-out split: `116` Open-admitted Wikidata blocks (`N = 104,398,845` B, `data/stage2_heldout.tsv`,
`data/stage2_heldout.log`). Secondary replication split: `117` train blocks (`N = 105,298,817` B,
`data/stage2_train.tsv`, `data/stage2_train.log`).

### Exactness & 12-Integer Cross-Check against `#2578` (`w5`) — PASS (`233 / 233`)
- Byte-exact decoded replay against `mibz2::bwt::walk`: **`116 / 116` held-out (`117 / 117` train), `0` mismatches.**
- All jump arms (`C1`, `C2`, `C1+C2`, `C3 K=2`, `C3 K=4`, `S1`, `S2`, `S2_group`, `S3`, `S3_group`): **`0` mismatches.**
- Exact single-integer match to `#2578` (`w5`) on held-out `116` blocks:
  `r = 7,508,693`, `r_w2 = 2,204,908` (`29.36% r`), `k = 2,832,044`, `S0 = 7,508,698`,
  `step0_hits = 46,468`, `step0_dead = 5,842,297`, `surv_S1 = 1,619,933`, `C0 = 13,561,102`,
  `later_hits = 694,817`, `touch_stops = 119`, `r_d_bands = 741,512`, `distinct_words = 422,682`,
  `dict_bytes = 22,113,560`, `C_word_unshared = 34,522,238`, `S0_fused = 23,573,168` (train `23,332,270`,
  exact match to `#2578` train).

### 3A. Chase Arms & Exact 4-Way Partition of `C0 = 13,561,102` (Held-Out 116 Blocks)

| 4-way partition of `C0 = 13,561,102` single-step `Λ⁻¹` moves | Held-out moves | Share | Train (`12.37M`) share |
|---|---:|---:|---:|
| (a) Whole-band `FL`-unary (`R_m ⊆ B_{m'}` disjoint from `A`) | `6,845,618` | **`50.48%`** | `48.71%` |
| (b) Non-unary multi-seed span-contained (`s >= 2`, `[g_min', g_max'] ⊆ B_{m'}`) | `2,974,529` | **`21.93%`** | `20.98%` |
| (c) Non-unary singleton (`s = 1`) | `1,019,980` | `7.52%` | `8.25%` |
| (d) Multi-seed actual split or `A`-hit/touch | `2,720,975` | `20.06%` | `22.06%` |

| Chase arm | Build ops | Chase ops (group + split) | Total charged ops | vs `C0` (`13.56M`) | vs `OpenCells` (`13.53M`) |
|---|---:|---:|---:|---:|---:|
| `C0` single-step `Λ⁻¹` (`w5` baseline) | `0` | `13,561,102` | `13,561,102` | `1.000×` | `1.002×` |
| `C1` whole-band `FL`-unary (`1.48M = 67.07% r_w2`, max chain `73`) | `2,204,908` | `10,120,581` | `12,325,489` | `0.909×` | `0.911×` |
| **`C2` pure span-deferred wavefront (`0` jump-table build)** | **`0`** | **`6,139,950`** (`2.87M + 3.27M`) | **`6,139,950`** | **`0.453×` (`-54.7%`)** | **`0.454×`** |
| `C1 + C2` combined | `2,204,908` | `5,463,438` (`2.19M + 3.27M`) | `7,668,346` | `0.565×` | `0.567×` |
| `C3 K = 2` bounded-split (`1.90M` pieces) | `8,721,084` | `7,445,889` | `16,166,973` | `1.192×` (**WORSE**) | `1.195×` |
| `C3 K = 4` bounded-split (`2.20M` pieces) | `10,619,632` | `6,165,112` | `16,784,744` | `1.238×` (**WORSE**) | `1.241×` |

**Chase finding (positive):** Dynamic span-deferred wavefront grouping (`C2`) genuinely breaks the `13.56M`
pair-update floor down to **`6.14M` total ops (`0.453× C0`, zero jump-table build; `6.01M = 0.485×` on train)**.
Adding `C1` reduces chase steps only slightly further (`5.46M`) at the cost of `2.20M` build (`7.67M` net),
and static multi-piece splitting (`C3 K=2,4`) pays `8.72M–10.62M` build to save `6.1M–7.4M` chase (net loss,
extending `#2561`'s `M2` squaring obstruction down to `K = 2`).

### 3B. Spelling Arms & Combinatorial Lower Bounds (Held-Out 116 Blocks)

| Spelling arm (`741,512` bands, `34.52M` unshared bytes) | Build / lazy unary | Jump / step + split ops | Total charged ops | vs `S0` (`23.57M`) | vs `OpenCells` (`13.53M`) |
|---|---:|---:|---:|---:|---:|
| `S0` two-ended chase-fused `LF` (`w5` baseline) | `0` | `23,573,168` | `23,573,168` | `1.000×` | `1.742×` |
| `S1` width-`>=2` `LF`-unary (`1.67M = 75.91% r_w2`), fused | `2,204,908` | `15,119,913` | `17,324,821` | `0.735×` | `1.280×` |
| **`S2` all-run `LF`-unary (`6.98M = 92.93% r`), fused, deduplicated lazy** | **`6,864,978`** | **`8,599,088`** (`5.69M` non-u + `2.90M` rep) | **`15,464,066`** | **`0.656×` (`-34.4%`)** | **`1.143×`** |
| `S2` all-run `LF`-unary, plain, deduplicated lazy | `6,977,586` | `15,719,031` (`10.03M` non-u + `5.69M` rep) | `22,696,617` | `0.963×` | `1.677×` |
| `S2_group` pure span-deferred `LF` (`0` build) | `0` | `26,934,066` (`24.33M + 2.60M`) | `26,934,066` | `1.143×` | `1.991×` |
| `S2_group + S2_all` plain | `7,508,693` | `13,617,755` (`11.02M + 2.60M`) | `21,126,448` | `0.896×` | `1.561×` |
| `S2_group + S2_all` fused | `7,508,693` | `11,214,270` (`10.47M + 0.75M`) | `18,722,963` | `0.794×` | `1.384×` |
| `S3` forward `FL`-unary (`C1` reused) | `2,204,908` | `26,767,891` | `28,972,799` | `1.229×` | `2.141×` |
| `S3_group` span-deferred forward + `C1` | `2,204,908` | `21,196,339` (`16.70M + 4.49M`) | `23,401,247` | `0.993×` | `1.730×` |

| Combinatorial lower-bound quantity (held-out `116` blocks) | Held-out value | Scale | Train (`117` blocks) |
|---|---:|---:|---:|
| Distinct `L`-runs visited in `S0` (Theorem 5 witness) | **`7,508,693`** | **`100.00% of r`** | **`7,632,909` (`100.00% of r`)** |
| Distinct `LF`-unary runs visited in `S2_fused` | `6,864,978` | `98.39%` of unary (`91.43% r`) | `6,988,432` (`98.49%` of unary) |
| Irreducible non-unary `LF` departures in `S2_fused` (`531,107` non-u runs) | `5,694,416` | `10.72` visits/non-u run | `5,531,186` (`10.29`/run) |
| Distinct `F`-bands visited in forward `S3` | `6,753,893` | `89.95% of r` | `6,957,933` (`91.16% of r`) |
| Uncompacted suffix trie `|T_suf(V)|` (`422,682` words) | **`15,367,617`** | **`0.1472 n` (`1.136× OpenCells`)** | `14,699,206` (`0.1396 n`) |
| Compacted suffix trie `|T̃_suf(V)|` | `597,081` | `1.41× |V|` | `596,509` (`1.42× |V|`) |
| Uncompacted prefix trie `|T_pre(V)|` | **`13,388,015`** | **`0.1282 n` (`0.989× OpenCells`)** | `13,166,227` (`0.1250 n`) |
| Compacted prefix trie `|T̃_pre(V)|` | `627,545` | `1.48× |V|` | `624,956` (`1.48× |V|`) |

### 3C. Combined Total & Frozen Stage 2 -> Stage 3 Go/No-Go Evaluation

- **Best exact zero-unsafe combination `(C*, S*)`:** `C2` pure span-deferred chase (`6,139,950`, `0` build)
  `+` `S2` deduplicated lazy all-run `LF`-unary fused spelling (`15,464,066`)
  `=` **`W_best = 21,604,016` (`21.60M`) logical transition ops** (`21.30M` on train).
  - Beats `w5` (`37.13M`) by **`-41.8%`**, **yet remains `1.597× OpenCells` (`13.53M`) and `1.801× v4d` (`12.00M` elimination steps)** — BEFORE counting the `r = 7.51M` initial run-table pass, hash-interning of `422,682` words (`22.11 MB` spelling bytes), or `derived_select_rle_u8` emission!
  - Even with an impossible zero-cost oracle for repeated unary jumps (`rep_unary = 0`), the **hard run-coverage + non-unary floor** (`6.14M` `C2` `+` `6.86M` Theorem 5 unique unary runs `+` `5.69M` non-unary `LF` departures) is **`18.70M` (`1.382× OpenCells`)**.
- **Frozen Stage 2 Go/No-Go Gate (`registration.md` §3):**
  - Gate 1 (`chase_ops <= 6.00M` AND `W_best <= 18.0M`): **FAIL** (`W_best = 21.60M > 18.0M`; `C1+C2` chase `5.46M <= 6.00M` gives `W = 23.13M` with `C1` build or `20.93M` ignoring build).
  - Gate 2 (`W_best <= 13.53M` `OpenCells` parity): **FAIL** (`21.60M = 1.597× OpenCells`).
- **Decision:** **STOP AT STAGE 2.** Stage 3 wall timing is NOT run (respecting the frozen stop rule and finite budget).

---

## 4. Scope of Obstruction and What Escapes It

**What is settled:**
1. **Chase half SOLVED in logical ops (`C2`):** Span-deferred wavefront group jumping removes `54.7%` of
   `C0` (`13.56M -> 6.14M`, `0` jump-table build), exploiting the `72.4%` of moves that are either
   whole-band `FL`-unary (`50.48%`) or multi-seed span-contained (`21.93%`). Static multi-piece splitting
   (`C3 K=2,4`) fails net work (`16.17M–16.78M`).
2. **Spelling half PROVED as the binding floor for boundary-seeded acquisition:** By **Theorem 5**,
   `100.00%` of all `r = 7.51M` `L`-runs are visited by derived-run `LF` spelling (`6.86M` unary runs even
   after two-ended chase reuse). Together with `5.69M` non-unary `LF` departures (`531k` non-unary runs)
   and `2.90M` repeated unary jumps (`15.46M` best spelling alone; `15.37M` uncompacted suffix-trie edges;
   `13.39M` uncompacted prefix-trie edges), **any** boundary-seeded constructor that finds the `741k`
   derived runs and then spells all `741k` / `422k` full return words via `LF` or `FL` monochromatic jumps
   is bounded well above `OpenCells` (`13.53M` retained visits) and `v4d` (`12.00M` elimination steps).

**Assumptions a future constructor would have to escape:**
- **Do not spell the full `22.11 MB` (`422k`-word) dictionary from single-context `L`-run walks.**
  Escapes outside this boundary-seeded spelling model include:
  (i) **Partial / selective contraction** (materialising only short/high-frequency return words and falling
  back to `OpenCells` on long words — avoiding the `7.51M` 100% `L`-run coverage tail);
  (ii) **L2-resident algebraic elimination** (like `v4d`, whose `12.00M` steps already beat `21.60M` by
  building shared DAG rules in one pass without separate chase + spelling); or
  (iii) **Amortising derived-column construction across multiple contexts or a compressed representation
  that does not emit `FlatSpanMap`'s `22.11 MB` explicit spelling table.**
