# Investigation: `decoder-composition--iterated-open-contraction`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--iterated-open-contraction`
- **Mechanism:** `iterated-open-strip-contraction`
- **Base commit (`origin/master`):** `2f59b48b0020f68502809790d4c103fb0528069e`
- **Draws on (provenance):**
  - `src/open.rs@2f59b48b0020f68502809790d4c103fb0528069e`
  - `frontier/atlas/products/2026-12-01-labelled-band-composition.md@2f59b48b0020f68502809790d4c103fb0528069e`
  - `docs/notebook/2026-12-02-explore-open-limit-landscape/README.md@2f59b48b0020f68502809790d4c103fb0528069e`
  - `docs/notebook/2026-12-02-explore-open-work-anatomy/README.md@2f59b48b0020f68502809790d4c103fb0528069e`
- **Safety:** `#![forbid(unsafe_code)]` across the entire probe crate; zero edits to root `src/`, `Cargo.*`, or `bench/workstation-queue.txt`.
- **Budget:** At most 2 active work hours; local 2-vCPU Xeon VM compute only (no workstation queue entries, no new spending, no production changes).

> **Diagnostic scope notice:** All timings in this investigation are local VM diagnostic measurements (2-vCPU Intel Xeon @ 2.30 GHz, AVX2/BMI2, Linux x86_64), collected via steal-free `CLOCK_THREAD_CPUTIME_ID` in both **default** and **JCC-32B** (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) builds and both **WARM** and **COLD64M** (64 MiB cache eviction) regimes. They do not substitute for target i9-10900K C6 adoption runs.

---

## 1. Frozen Pre-Data Contract (Recorded Before Implementation & Data)

### 1.1 Question & Mathematical Mechanism

Shipped `OpenCells` (`src/open.rs`, `LIMIT = 16`) eliminates maximal same-byte thick strips (`width > 16`) from the `n <= 900,000`-row BWT permutation `FL`, producing a contracted labelled permutation $\pi_1 : [0, m_1) \to [0, m_1)$ on the $m_1$ retained thin rows (on canonical Wikidata Open blocks, $m_1 \approx 58{,}000 \approx n / 15.5$), where each row $u \in [0, m_1)$ emits a multi-byte word $w_1(u)$ and jumps to $\pi_1(u)$.

Recent primary anatomy (`2026-12-02-explore-open-limit-landscape`) established that on 233 canonical Wikidata Open blocks:
1. `lanes::walk` over $\pi_1$ accounts for `931.6M Ir` (`33.2%`) and **92% of all L2 cache misses** because `edges[0..m_1]` + word tables (`~0.5–1.2 MiB`) exceed the 256 KiB L2 cache;
2. `endpoint::induced` drops `-38.9%` (`-282.7M Ir`) when `L1` is raised from `16` to `32`, at the cost of a slightly larger $m_1$;
3. Safe-Rust micro-refactors of `Walk::run::<4>` at fixed $m$ cannot reduce walk work (`2026-12-02-explore-open-work-anatomy`): reducing walk work requires reducing $m$ (or L2 working set) directly.

**Core hypothesis (`Open^2`, Iterated Exact Translation-Strip Contraction):**
Because Level-1 elimination removes thick strips of *other* bytes sitting between thin runs of byte $a$, formerly separated thin runs of byte $a$ become **adjacent in retained-rank space $[0, m_1)$** (`OutQ16` emits consecutive retained ranks $r, r+1, \dots$). When these coalesced ranks fall inside a single Level-1 `Band` $[d, d+\text{span})$ carrying constant word code $c$, they form a **Level-2 translation strip** of $\pi_1$:
$$[l, l+w) \subseteq [0, m_1), \quad \pi_1(l+t) = \mathrm{to} + t, \quad c_1(l+t) = c \quad (\forall t \in [0, w)),$$
whose width $w$ can even *exceed* $L_1$, and which lives inside the already $15\times$-smaller permutation $\pi_1$.

Moreover, two distinct strip orientations exist on any labelled bijection $\pi_1$:
- **Forward-domain strips (`FWD`):** maximal $[l, l+w)$ with $\pi_1(l+t) = \mathrm{to}+t$ and constant label $c_1(l+t) = c$ (eliminated by forward composition $w'(x) = w(x) \cdot c$ when an incoming edge lands in $[l, l+w)$).
- **Target/arrival-labelled strips (`ARR` / inverse view):** maximal $[\mathrm{to}, \mathrm{to}+w)$ with $\pi_1^{-1}(\mathrm{to}+t) = l+t$ and constant next-label $c_1(\mathrm{to}+t) = c$ (equivalently merging a strip's word into its predecessor's label).
- **Direct `Bands × OutQ16` fusion:** Level-2 `FWD` strips are directly visible during `wire_fwd_edges` as maximal contiguous unit-stride runs emitted by `OutQ16` inside each `Band` $[d, d+\text{span})$, potentially eliminating materialisation of Level-1 `edges[0..m_1]` altogether.

We ask:
1. **Structural question (Stage 1 Census):** Across canonical Wikidata Open blocks (train split `wikidata[0..117]`) and `text`, how much of $\pi_1$ is covered by Level-2 (and Level-3) exact translation strips across $(L_1, L_2)$ pairs (`L1 in {16, 24, 32, 48, 64}`, `L2 in {1, 2, 3, 4, 6, 8, 12, 16}`), how much does $m_1 \to m_2$ shrink, how many Level-2 elimination steps/words/bytes are incurred, and do strips coalesce across eliminated Level-1 thick strips (`w > L1`)?
2. **Paid performance question (Stage 2–3):** Can paid two-level `Open^2(L1, L2)` (including direct `Bands × OutQ16` strip extraction, adaptive gating, and optional non-recursive 1-hop / composed post-walk variants if full Level-2 elimination is too costly) beat **both** shipped `OpenCells(LIMIT=16)` and single-level `Open(LIMIT=32)` on combined `C + E` (and full `C + E + RLE1 + CRC32`) without violating the `<= +1.0 MiB` per-worker scratch or guard bounds?

### 1.2 Exact Semantics & Verification Contract (Mandatory Stage 0 Gate)

- **Input:** Any valid BWT column `(records: &[u16], n: usize, orig_ptr: u32)` with `0 < n <= 900_000` and `orig_ptr < n`, plus arbitrary finite labelled bijections $\pi : [0, m) \to [0, m)$ (including multi-cycle, periodic, fixed-point, and mark-inside-strip cases), plus raw `.bz2` streams (valid and malformed) for end-to-end decoder/error-kind parity.
- **Output:** Byte-identical $n$-byte inverse BWT output (and post-RLE1+CRC32 decoded stream + `ErrorKind` parity on malformed `.bz2` streams) matching shipped `mibz2::bwt::OpenCells` / `mibz2::decode`.
- **Mandatory Stage 0 exactness checks (0 failures allowed):**
  1. Exhaustive arbitrary permutations on $n = 1..=6$ (`1 + 2 + 6 + 24 + 120 + 720 = 873` permutations with non-trivial multi-byte labels across all marks and $L_2 \in \{1, 2, 3\}$);
  2. Exhaustive binary BWT columns $n = 1..=6$ (`642` columns × all marks × multiple `(L1, L2)` pairs);
  3. Adversarial spiral / self-overlapping / periodic / multi-cycle / mark-splitting Level-2 strips (including `rotation_1024`, period-2/3/7 cycles, all-thick-except-mark);
  4. All `431/431` canonical Wikidata blocks (`233` Open + `198` non-Open, verified against `bench/wikidata.json` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`), plus deterministic `text`, `random`, `runs`, `records`, `onebyte`, and malformed `.bz2` error-kind parity.

### 1.3 Frozen Corpora & Train / Held-Out Split

- **Primary corpus:** Canonical `wikidata.bz2` built from pinned `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`, `bench/wikidata.json` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open-admitted blocks):
  - **Train / development split:** first `117` Open blocks (`wikidata[0..117]`) — used for Stage 1 census and Stage 2 variant iteration/tuning.
  - **Held-out confirmation split:** last `116` Open blocks (`wikidata[117..233]`, ~104.4 MB decoded) — untouched until Stage 3 frozen confirmation.
- **Guard corpora (deterministic, SHA-256 logged):**
  - `text` (pinned repository Rust/Markdown source blocks compressed with `bzip2 -9`, ~8 MiB)
  - `runs` (long repetitive runs, ~8 MiB)
  - `records` (high-entropy structured records, ~6 MiB)
  - `random` (incompressible PRNG bytes, ~6 MiB)
  - `onebyte` (single repeated byte, ~4 MiB)

### 1.4 Pre-Data Decision Rules (Frozen)

- **Rule 0 (Exactness):** `0` failures across all Stage 0 exhaustive, adversarial, `431/431` Wikidata, guard, and malformed-input checks.
- **Rule 1 (Stage 1 Structural Viability Screen on `wikidata[0..117]`):**
  - Measure exact $m_2 / m_1$, coalesced strip counts (`w > L1`), `steps_2`, `words_2`, and `spelling_2` bytes across `(L1, L2)`.
  - If no `(L1, L2)` achieves `m_2 / m_1 <= 0.70` (at least 30% visit reduction) OR `steps_2` exceeds `3.0 * (m_1 - m_2)`, record that structural law explicitly before deciding whether a distinct rescue (e.g., non-recursive 1-hop strip contraction, wider `L1` + light `L2`, or target-labelled orientation) escapes it.
- **Rule 2 (Stage 3 Held-Out Paid `C+E` Confirmation on `wikidata[117..233]`):**
  - Compare against matched controls `C0_shipped_open` (`LIMIT = 16`, shipped `mibz2::bwt::OpenCells` + 4-lane walk) and `C1_open_l32` (`LIMIT = 32` single-level Open + fast `push_wide`) over `n = 11` interleaved alternating repeats using steal-free `CLOCK_THREAD_CPUTIME_ID` on pinned CPU, in **both `default` and `JCC-32B`** builds and **both `WARM` and `COLD64M`** regimes.
  - **PASS:** winning `Open^2` variant achieves median `C+E <= 0.950x C0_shipped_open` with 95% CI upper `< 1.000` AND `< 0.980x C1_open_l32` in all 4 held-out cells (`default/JCC-32B × WARM/COLD64M`), with guard corpus overhead `<= 1.050x` and peak per-worker scratch delta `<= +1.0 MiB`.
  - **PARTIAL / SCOPED OBSTRUCTION:** any other outcome is reported verbatim with exact phase-by-phase attribution (`Pass1`, `Induce1`, `Strip2/Wire1`, `Induce2`, `Wire2`, `Walk`, `RLE+CRC`) and peak scratch/RSS.

---

## 2. Append-Only Execution Log

- **Frozen pre-data contract commit:** `7ca08a4a5718b71f54ea63c047fa3b92a0ce7a61` (pushed to `origin/research/iterated-open-contraction` prior to implementation and measurements).
- **Environment & binaries (`data/binaries.sha256`, `data/MANIFEST.sha256`):** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (x86_64, AVX2/BMI2), `rustc 1.99.1`, `#![forbid(unsafe_code)]`, `cargo clippy --release --all-targets -- -D warnings` clean (`0` warnings), `cargo test --release` `4/4` PASS.
  - Default binary SHA-256: `48eb1d1834a82a47082bf91ac2ceddd3571b6b9845643aad4c8e522b426fde15`
  - JCC-32B binary SHA-256: `033baa9b729de2f90d912816ccf52c78bc416921e74e85e8830245d470f59377`
- **Effort consumed:** ~1.25 of 2.00 active work hours (local VM compute only; zero workstation queue entries, zero production `src/` edits).

### 2.1 Stage 0 — Exhaustive & Real-Corpus Exactness (`Rule 0: PASS`, `0` failures)

1. **Exhaustive algebraic checks (`cargo test --release`, `0.24 s`):**
   - `exhaustive_all_permutations_n1_to_n6`: `> 30,000` `Open^2` + `> 30,000` `OneHop` checks across all `1..=6` permutations, 3 multi-byte label patterns, all marks, and `l2 in {1, 2, 3}`, wrapping past cycle length (`4n + 7` bytes) to verify periodic/multicycle orbits. (Caught and fixed a subtle packed-edge carry bug in `discover_strips_fwd` where `dst == m - 1` incremented into `code` bit 0 before any corpus measurement.)
   - `exhaustive_binary_bwt_open1_and_open2`: `> 5,000` exhaustive binary BWT `Open^1`, `Open^2`, and `Open^3` checks (`n = 1..=6`, all marks, `l1 in {1..4}`, `l2 in {1, 2}`).
   - `spiral_rotation_1024_and_long_words`: exact spiral contraction on `rotation_1024` (shift `+1` and `+7`) with 19-byte `LONG` words (`m_out = 2`).
   - `iterated_open3_on_nested_coalescing_strips`: nested coalescing strips verified across `Open^2` and `Open^3`.
2. **Real canonical corpora & malformed-input parity (`data/stage0_exact_v2.txt`):**
   - `wikidata.bz2` verified against `bench/wikidata.json` SHA-256 (`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`): **`431/431` blocks (`5,172` checks)** exact across `Open1`, `Open2`, and `OneHop` (`l1 in {16, 32}`, `l2 in {1, 4, 16}`).
   - Guard corpora exact: `text` (`7` blocks / `56` checks), `runs` (`1` / `8`), `records` (`4` / `32`), `random` (`3` / `24`), `onebyte` (`1` / `8`).
   - Malformed `.bz2` `ErrorKind` parity: `8/8` (`Empty`, `NotBz2` x3, `BadBlockMagic`, `Truncated`, `StreamCrc`, `TrailingData`).

### 2.2 Stage 1 & Stage 1b — Structural Census & `Open^1` vs `Open^2` vs `OneHop` Laws (`wikidata_train117`, `105.3 MB`)

Raw tables archived verbatim in `data/stage1_census.tsv` and `data/stage1b_compare_l1_l2.tsv`.

| Mode | `L1` | `L2` | `m_out` | Total strips | Total elim steps | Live `words_out` | `spell_kb` | Notes |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `Open1(1)` | 1 | — | 5,547,961 | 2,084,958 | 7,169,698 | 449,575 | 59,377.5 | single-level baseline |
| `Open2(16, 1)` | 16 | 1 | 5,529,289 (`-0.34%`) | 2,087,676 | 5,626,594 (`-21.5%`) | 639,458 (`1.42x`) | 74,204.8 (`1.25x`) | pruned live dict |
| `Open1(4)` | 4 | — | 8,571,502 | 880,529 | 3,001,408 | 202,527 | 17,829.1 | single-level baseline |
| `Open2(32, 4)` | 32 | 4 | 8,564,095 (`-0.09%`) | 880,255 | 2,456,623 (`-18.2%`) | 379,727 (`1.88x`) | 39,217.8 (`2.20x`) | pruned live dict |
| `Open1(8)` | 8 | — | 10,180,039 | 622,755 | 2,091,140 | 154,881 | 9,791.1 | single-level baseline |
| `Open2(32, 8)` | 32 | 8 | 10,178,935 (`-0.01%`) | 621,474 | 1,789,390 (`-14.4%`) | 290,822 (`1.88x`) | 26,384.2 (`2.69x`) | pruned live dict |
| `Open1(16)` | 16 | — | 13,042,101 | 375,526 | 1,299,259 | 118,647 | 4,780.2 | shipped `LIMIT=16` |
| `Open2(16, 16)` | 16 | 16 | 12,977,446 (`-0.50%`) | 378,436 | 1,310,831 (`+0.9%`) | 107,285 | 3,642.3 | `2,910` coalesced strips (`w>16`, max `70`) |
| `Open2(32, 16)` | 32 | 16 | 13,043,334 (`+0.01%`) | 373,956 | 1,193,910 (`-8.1%`) | 193,655 (`1.63x`) | 11,466.6 (`2.40x`) | pruned live dict |
| `Open2(64, 16)` | 64 | 16 | 13,040,905 (`-0.01%`) | 374,921 | 1,124,018 (`-13.5%`) | 224,648 (`1.89x`) | 14,797.8 (`3.10x`) | pruned live dict |
| `Open1(32)` | 32 | — | 16,581,032 | 218,814 | 798,763 | 93,757 | 2,395.9 | single-level `LIMIT=32` |
| `OneHop(16, 1)` | 16 | 1 | 11,776,323 (`-9.7%`) | — | 0 | 297,767 | 13,132.7 | non-recursive 1-hop |
| `OneHop(32, 1)` | 32 | 1 | 15,266,524 (`-7.9%`) | — | 0 | 242,204 | 6,363.8 | non-recursive 1-hop |

**Three structural laws established by Stage 1/1b:**
1. **Near-zero cross-strip coalescence (`<= 0.50%`):** Level-1 elimination coalesces only `2,910` strips (`64,655` rows = `0.50%` of `m1`, max width `70`) above `L1 = 16` on `wikidata_train117` (`0.25%` on `text`, `0.00%` on `records`). Consequently, for every `L2 <= L1`, `Open^2(L1, L2)` yields within `0.01%–0.50%` of the exact same `m` as single-level `Open^1(L2)`, `Open^3` removes `< 1.4%` further (`0.26%` at `L2 = 4`), and arrival-labelled (`ARR`) orientation has slightly *fewer* coalesced strips than forward-domain (`FWD`) (`0.27%` vs `0.50%` at `L1 = 16`).
2. **Step reduction (`-8.1%` to `-21.5%`) vs dictionary/spelling amplification (`1.63x–3.10x`):** Staging elimination in two levels cuts total interval-exchange steps by `-8.1%` (`32, 16`) to `-21.5%` (`16, 1`) relative to `Open^1(L2)`, **but** even after live-word-only pruning (zero dead Level-1 words copied) and memoized DAG expansion, Level-2 per-edge `(base_code, extra_handle)` wiring inflates unique words `1.42x–1.89x` and `spelling` bytes `1.63x–3.10x` at equal `m` (`4.78 MiB -> 11.5–14.8 MiB` at `m = 13.04M`; `34.5 MiB` at `Open^2(16, 4)` = `295 KiB/block`, overflowing the `256 KiB` L2 cache).
3. **Why non-recursive `OneHop` fails structurally (`7.9%–9.7%` max reduction):** Because `~83%` of Level-2 thick rows jump into *another* Level-2 thick row, enforcing `in_strip[pi(y)] == 0` eliminates only `9.7%` of `m1` at `(16, 1)` (vs `57.6%` full `Open^2`) while still paying an `O(m)` rewrite pass and `2.75x` `spelling` growth.

### 2.3 Stage 2 — Development Iteration & Diagnostic Bug Catch

- **V1 (`data/stage2_dev_v1.tsv`):** Initial naive prototype (`Open1` double-scan + unmemoized DAG + unpruned dict + naive walk) ran `5.13x–6.53x` vs `C0_shipped_open16` (`225.8 ms`).
- **V2 (`data/stage2_dev_v2.tsv`):** Added single-pass `Pass1`, 15-byte inline rules, memoized DAG expansion, live-word-only pruning, `V3_onehop`, and unrolled `run<K>` 4-lane walk. Cut `Open2` from `1,159–1,475 ms` to `685–837 ms`, **and** instrumenting `walk_fast`/`walk_fallback` exposed a subtle final-segment check bug (`ctx.steps >= ctx.m` firing before the final `ctx.hit()`), causing `walk_fast = 0, walk_fallback = 1521` (running 4-lane walk and 1-lane fallback back-to-back!).
- **Fixed 4-lane diag (`data/stage2_diag_fixed4lane.tsv`):** Fixing `run<K>`'s final-hit check (`hit || (0..K).any(...)`) restored **`walk_fast = 1,521 / walk_fallback = 0`** and cut `C1_local_open16` `e_ms` from `237 ms` to `113 ms` (total `327 ms` vs `C0_shipped_open16` `261.5 ms`).

### 2.4 Stage 3 — Frozen Held-Out Confirmation (`wikidata_heldout116`, `116` blocks, `104.4 MB`, `n = 11`, `4/4 VALID`)

Raw tables archived verbatim in `data/stage3_confirm_default.tsv` and `data/stage3_confirm_jcc32.tsv`. Every held-out Wikidata cell achieved **`walk_fast = 6,496 / walk_fallback = 0`** and **`VALID`** control spread (`1.0972–1.1825 <= 1.25`).

| Cell (`c0_spread`) | Arm | `med_ms` | `[min..max]` | `gm / C0` `[95% CI]` | `zo` | `c1_ms` | `c2_ms` | `e_ms` |
|---|---|---:|---|---|---:|---:|---:|---:|
| **Default WARM** (`1.0972` VALID) | `C0_shipped_open16` | **253.93** | `[240.17..263.52]` | `1.0000` | — | — | — | — |
| Default WARM | `C1_local_open16` | 332.86 | `[307.74..352.18]` | `1.3009 [1.2744, 1.3281]` | true | 191.82 | 0.00 | **107.91** |
| Default WARM | `C2_local_open32` | 314.75 | `[287.34..343.98]` | `1.2421 [1.2057, 1.2796]` | true | 179.59 | 0.00 | 119.66 |
| Default WARM | `V2_open2_32_16` | 709.28 | `[662.60..746.96]` | `2.7976 [2.7577, 2.8381]` | true | 183.37 | 339.46 | 131.75 |
| Default WARM | `V2_open2_16_4` | 839.77 | `[779.84..872.20]` | `3.2978 [3.2211, 3.3764]` | true | 219.57 | 493.13 | **107.16** |
| Default WARM | `V3_onehop_16_1` | 776.60 | `[724.23..817.34]` | `3.0556 [2.9988, 3.1135]` | true | 221.69 | 392.04 | 110.51 |
| **Default COLD64M** (`1.1825` VALID) | `C0_shipped_open16` | **242.89** | `[234.92..277.78]` | `1.0000` | — | — | — | — |
| Default COLD64M | `C1_local_open16` | 299.21 | `[287.90..310.42]` | `1.1873 [1.1282, 1.2496]` | true | 221.74 | 0.00 | **82.63** |
| Default COLD64M | `C2_local_open32` | 292.23 | `[283.92..325.98]` | `1.1714 [1.1067, 1.2398]` | true | 159.22 | 0.00 | 132.69 |
| Default COLD64M | `V2_open2_32_16` | 652.13 | `[627.17..673.09]` | `2.5831 [2.4576, 2.7150]` | true | 198.29 | 349.91 | 116.12 |
| Default COLD64M | `V2_open2_16_4` | 784.17 | `[756.28..846.11]` | `3.1440 [2.9862, 3.3100]` | true | 219.26 | 479.66 | **99.84** |
| Default COLD64M | `V3_onehop_16_1` | 749.09 | `[720.40..787.27]` | `2.9646 [2.8311, 3.1045]` | true | 216.41 | 392.96 | 112.77 |
| **JCC-32B WARM** (`1.1005` VALID) | `C0_shipped_open16` | **215.98** | `[215.59..237.26]` | `1.0000` | — | — | — | — |
| JCC-32B WARM | `C1_local_open16` | 279.92 | `[275.21..307.32]` | `1.2985 [1.2734, 1.3241]` | true | 223.36 | 0.00 | **83.96** |
| JCC-32B WARM | `C2_local_open32` | 275.26 | `[270.72..322.74]` | `1.2724 [1.2463, 1.2990]` | true | 151.98 | 0.00 | 135.87 |
| JCC-32B WARM | `V2_open2_32_16` | 591.73 | `[579.60..636.27]` | `2.7137 [2.6467, 2.7823]` | true | 167.69 | 331.76 | 92.05 |
| JCC-32B WARM | `V2_open2_16_4` | 715.51 | `[684.52..764.06]` | `3.2716 [3.1580, 3.3893]` | true | 211.22 | 449.86 | **98.97** |
| JCC-32B WARM | `V3_onehop_16_1` | 645.08 | `[628.47..674.02]` | `2.9420 [2.8535, 3.0332]` | true | 214.58 | 336.46 | 104.17 |
| **JCC-32B COLD64M** (`1.1695` VALID) | `C0_shipped_open16` | **226.13** | `[215.55..252.09]` | `1.0000` | — | — | — | — |
| JCC-32B COLD64M | `C1_local_open16` | 301.06 | `[279.77..314.59]` | `1.3082 [1.2646, 1.3533]` | true | 198.64 | 0.00 | **91.97** |
| JCC-32B COLD64M | `C2_local_open32` | 294.51 | `[271.87..309.23]` | `1.2665 [1.2272, 1.3071]` | true | 151.89 | 0.00 | 119.86 |
| JCC-32B COLD64M | `V2_open2_32_16` | 652.42 | `[571.55..705.75]` | `2.8077 [2.7186, 2.8997]` | true | 169.38 | 280.96 | 150.41 |
| JCC-32B COLD64M | `V2_open2_16_4` | 780.98 | `[687.30..822.12]` | `3.3422 [3.2702, 3.4159]` | true | 218.31 | 441.65 | **92.16** |
| JCC-32B COLD64M | `V3_onehop_16_1` | 679.65 | `[623.52..780.10]` | `2.9551 [2.8202, 3.0965]` | true | 257.08 | 405.84 | 117.18 |

- **Guard corpora (JCC-32B VALID cells):** `text` (`c0_spread = 1.1925`): `V2_open2_32_16` `9.44x`, `V2_open2_16_4` `11.39x`, `V3_onehop` `11.23x` vs `C0` (`Segmented` fallback); `records` (`1.1516`): `1.60x–3.32x`; `random` (`1.0917`): `5.01x–16.45x` (un-gated forced Open); `runs` and `onebyte` hit the 4 ms `schedstat` tick floor (`NOISY`, preserved honestly).
- **Per-worker scratch (`wikidata_heldout116`):** `k2 = 4,411,520 B` (`+4.21 MiB/worker`, failing the `<= +1.0 MiB` bound; `VmHWM` `87.6 MiB` warm / `154.6 MiB` cold64).

### 2.5 Strict Frozen Verdict: **SCOPED OBSTRUCTION (STOP for Iterated `Open^2`/`Open^d` and `OneHop` on `OpenCells`)**

- **Rule 0 (Exactness):** **PASS** (`0` failures across `> 65,000` exhaustive checks, `431/431` Wikidata blocks, `5/5` guards, `8/8` malformed parity).
- **Rule 2 (Paid `C+E` & Scratch):** **FAIL (0/4 held-out cells; decisive oracle-zero obstruction).**
  1. **Oracle-zero 4-lane walk wall:** Even setting Level-2 construction cost `C_2 = 0`, `V2_open2_16_4` (`-34.4%` visits, `7.2x` larger `spelling = 295 KiB/block` overflowing L2 + spilling `INLINE = 16` into indirect `LONG` loads) fails to beat `C1_local_open16`'s 4-lane walk (`92.2–107.2 ms` vs `82.6–107.9 ms`).
  2. **Paid `C+E` & scratch wall:** Full paid `V2_open2` and `V3_onehop` lose `2.58x–3.34x` vs `C0_shipped_open16` (`2.05x–2.68x` vs `C1_local_open16`, zero repeat overlap in `4/4 VALID` cells) and require `+4.21 MiB/worker` extra scratch.
  3. **Independent positive replication:** Single-level `C2_local_open32` beat `C1_local_open16` in **`4/4` held-out Wikidata cells** (`-1.7%` to `-5.4%`), independently corroborating `explore-open-limit-landscape` that `OpenCells` benefits from **raising** `L1` (`16 -> 32`, shrinking `endpoint::induced` and dictionary footprint) rather than lowering the strip threshold via a second pass.
  4. **Next eligible direction:** Do not invest further in iterated `Open^2`/`Open^d` or `OneHop` strip contraction over `OpenCells`'s `INLINE = 16` + indirect `spelling` dictionary. Toward 10 GB/s, direct worker-side effort to (a) eliminating `Pass1` (`37.5%` `Ir`) + raising `L1 = 24..32` (`default-a5a6a-fast-build` / `mtf-fold-streaming-admission`) and (b) compact flat-span / fixed-width word consumers (avoiding `INLINE = 16` spillover) with fast online constructors.
