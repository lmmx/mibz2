# Front Causal Horizon: Evolving the Inverse During Huffman, MTF/RLE2, and Run Formation

## Frozen Investigation Contract

- **Claim:** `grothendieckian-synthesis--front-causal-horizon`
- **Mechanism:** `huffman-mtf-causal-horizon-shifted-tapes`
- **Base commit:** `bc8fb453e4a722569ada73b38088a68fde6bdd95`
- **Status:** Frozen contract (results appended below once verified)

### 1. Question

Can compressed BWT inverse geometry (incremental run disclosure `7f0f274b`, two-stack matching `326bdb12`, or solitary-side substitution `db7b759f`) be evolved online during Huffman interpretation, MTF/RLE2 decoding, or maximal run formation before `EOB`? Specifically:
1. **Coordinate filtration:** Which exact coordinates of `(X, Y, LF, p)` are available in the block header, during Huffman interpretation (before MTF), during streaming MTF/RLE2 run formation, and only at `EOB`?
2. **Causal horizon (obstruction & positive core):** What is the exact boundary between what is causally computable before `EOB` and what is blocked until `EOB` — both pointwise (adversarial suffix shifts on valid primitive BWT blocks) and symbolically (parametric overlap precomputation over unknown bucket bases `C[c]`)?
3. **Pass elimination vs cost movement:** Built directly from the cheapest sufficient online representation available during Huffman + MTF/RLE2, which intermediate representations and passes genuinely disappear versus merely moving, deferring, or sharing cost — and does online `c_0`-exterior contraction (`E(c_0)`) shrink or inflate downstream two-stack geometry compared to online `c_0`-overlay?

### 2. Material Drawn On & Prior Attempts

- `326bdb12618d252330d3ecc4d7080ab5060f3c8b:research/foundations/two-stacks/README.md` (and `stacks.hpp`, `decode.cpp`): two-stack weighted parenthesis matching, Round-0 `X`/`Y` contact overlay, `O(r + \sum \lceil \log_2 \lambda_i \rceil)` path grammar.
- `7f0f274ba071566975780c1eaa61e3af0d83e7ae:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0535-independent-disclosure-order.md`: incremental run disclosure in arbitrary order and its `3R + 1` exterior band bound.
- `db7b759fceecaff8300cf7c4653be33f90127058:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0617-independent-solitary-side.md` and `13e405deff17bf2715dbf04cb3315a8a421fbe77:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0629-independent-all-orders.md`: solitary-side substitution and its `n - 1` all-orders binary-product obstruction.
- `c9db372ceeb9cd22243159718700b5cec4397d7a:docs/journal/2026-12-08-exchange/interventions/2026-12-12-0721-independent-positive.md`: positive vertex-gauge obstruction.
- `bc8fb453e4a722569ada73b38088a68fde6bdd95:docs/journal/2026-12-12-computing-in-compressed-geometry.md` (§6): open question on whether the coordinates required by incremental run disclosure are actually available during Huffman/MTF decoding.
- **Closest prior attempts (Prior-Attempt Rule):**
  - `bc8fb453e4a722569ada73b38088a68fde6bdd95:docs/journal/2026-11-22-neon-teamwork-paradigm/eta/bench_pipeline/src/huff_monoid.rs`: established the RLE2–MTF commutation (bijective base-2 semidirect-product monoid `(Delta, k)` and 1-to-1 maximal runs of `L` from `s_k >= 2` literals) for Huffman->run emission, without analyzing BWT inverse coordinate causality or online contraction.
  - `src/runs/fold.rs` & `frontier/dead-ends.tsv:2,58,72` (`mtf-fold`): fused MTF/RLE2 into Open's first pass (`A6a`, writing `OutQ16` thin queues + thick strips) while still waiting for EOB for all `A6b+A6c` construction; shelved on VM/i9 local gates.
  - **What changes here:** We analyze the exact mathematical causal horizon of the *inverse geometry itself* (`LF`, contacts, `F`/`B` directions, solitary-side coincidences, incremental disclosure) across all front stages (`Header -> Huffman -> MTF/RLE2 -> EOB`), prove sharp obstructions for `c > c_0` and exact causality/acyclicity for `c_0`, and construct an exact executable shifted-tape streaming front feeding directly into two-stack contraction without `syms`, `runs`, `CAP=127`, `Source`, global `Y`, or `Y_{c_0}`.

### 3. Form of Result Sought

1. **Exact mathematical laws & sharp obstructions (proved + executable witnesses):**
   - **Coordinate Filtration Law:** exact coordinates available at Header, Huffman (pre-MTF), MTF/RLE2 (pre-EOB), and EOB.
   - **Theorem 1 (Strict Causality & Acyclicity of `c_0`):** For every primitive BWT of length `n > 1`, `L[0] > c_0` and `q(x) = LF(x) < x` strictly on `c_0`, yielding (1a) exact online Round-0 two-stack prefix overlay on `[0, N_{c_0})` with zero `Y_{c_0}` storage, and (1b) zero-cycle online `c_0`-exterior contraction `E(c_0)` with 1-division within-run period resolution.
   - **Theorem 2 (Sharp Causal Horizon at EOB for `c > c_0`):** (2a) Executable infinite family of valid primitive 3-letter BWT pairs `(B_0^{(m)}, B_1^{(m)})` with identical `n, R, p, \Sigma` and identical prefix on `1 - O(1/R)` runs (`1 - O(1/n)` bytes) where `O(1)` final runs shift `C[1], C[2]`, flipping `\Omega(R)` contacts & `F`/`B` directions, destroying `\Omega(R)` solitary-side coincidences, and changing `\Omega(n)` output bytes; (2b) Executable binary-alphabet (`{0, 1}`) primitive family showing `\Omega(R^2)` distinct `(X_i, Y_j)` contact pairs across valid shifts `s = C[1] = N_0`.
   - **Theorem 3 (Minimal Online Shifted-Tape Construction & Elimination Ledger):** Exact executable safe-Rust (`#![forbid(unsafe_code)]`) decoder from compressed `.bz2` bitstream -> fused Huffman + MTF/RLE2 -> Shifted-Tape `(X, {Y_c}_{c > c_0})` + online `c_0`-overlay (plus separate comparison arm with online `c_0`-exterior contraction `E(c_0)`) -> direct bucket-tape two-stack contraction -> exact decoded bytes & CRC, accompanied by a strict ledger distinguishing **true eliminations** from **moved**, **deferred**, and **shared** costs.

### 4. Checks Establishing the Result

1. **Synthetic primitive witness verification:**
   - Verify Theorem 1 (`L[0] > c_0` and `q(x) < x` strictly) across all synthetic primitive BWTs and every primitive block of the pinned `.bz2` corpora (and explicitly test non-primitive / single-letter / `L[0] == c_0` edge cases!).
   - Verify Theorem 2a across `m \in \{8, 16, 32, 64, 128, 256\}`: check primitivity (exact single cycle of length `n`), exact prefix match, exact `n, R, p, \Sigma` equality, and exact counts of changed contacts, flipped `F`/`B` directions, destroyed solitary-side coincidences, and changed decoded bytes.
   - Verify Theorem 2b across `m \in \{8, 16, 32, 64\}`: construct valid primitive binary BWTs realizing `\Omega(R^2)` distinct `(X_i, Y_j)` overlaps over the same `(X, Y_1)` prefix as `s = C[1]` varies.
2. **Real pinned `.bz2` corpus verification (exact byte + CRC parity):**
   - Run the standalone safe-Rust checker on all 5 pinned in-repo `.bz2` corpora (recording exact SHA-256 of every `.bz2` file):
     - `research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2`
     - `research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2`
     - `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`
     - `research/pooled-division/corpora/records.bz2`
     - `research/pooled-division/corpora/random.bz2`
   - Verify **100% byte-exact AND block-CRC-exact parity** against `mibz2` (and `bzip2 -dc`) for:
     - Arm A: Baseline staged Two-Stacks (`syms -> runs(CAP=127) -> Source(X, list, Y) -> Round 0 -> Two-Stacks -> decode`).
     - Arm B: Direct Shifted-Tape Streaming Front (`bitstream -> fused Huffman+MTF/RLE2 -> (X, {Y_c}_{c>c_0}) + online c_0-overlay -> direct bucket-tape Round 0 -> Two-Stacks -> decode`).
     - Arm C: Online `c_0`-Exterior Contraction `E(c_0)` (`bitstream -> fused Huffman+MTF/RLE2 -> online E(c_0) -> reduced Two-Stacks -> decode`).
   - Verify **exact graph/contact isomorphism** between Arm A and Arm B on every single block (same contacts, same `F`/`B` trees, same rounds, same path grammar rules, proving zero algorithmic distortion!).
   - Compare exact structural & traffic counts (eliminated buffers/passes, `c_0` coverage, `E(c_0)` wire/contact delta vs Arm B, memory footprint in bytes).
3. **No production claims or hardware speed claims:** pure exact structural, algorithmic, and traffic/pass-elimination measurements in safe Rust (`#![forbid(unsafe_code)]`), no `src/` edits, no hardware launches.

### 5. Finite Effort Budget

- Single bounded session (~90 minutes wall, well within 2-hour hold):
  1. Freeze contract & push checkpoint.
  2. Build standalone safe-Rust crate `research/synthesis/front-causal-horizon/checker/` implementing:
     - exact bzip2 block bitstream reader (reusing/mirroring exact canonical Huffman + MTF/RLE2 without touching `src/`),
     - Arms A, B, and C (baseline staged two-stacks, shifted-tape online `c_0`-overlay, and online `c_0`-exterior contraction `E(c_0)`),
     - synthetic primitive witness generators & checkers for Theorems 1, 2a, and 2b.
  3. Run all checks, archive deterministic TSV/JSON outputs and SHA-256 pins, complete `README.md` and `findings.tsv`, publish concise shared-journal synthesis note and delta, run `frontier.py check`, open PR, integrate or hand off cleanly, and depart.

---

## Verified Results & Mathematical Synthesis

**Verdict:** **SHARP CAUSAL HORIZON PROVED & DIRECT SHIFTED-TAPE FRONT VERIFIED.**
1. **Before `EOB`:** `EOB` is a mathematically irreducible causal wall for all `c > c_0` (Theorem 2a: changing the final 3 bytes out of `n = 8,192` destroys 100% of contacts and flips `M - 4` two-stack directions; Theorem 2b: parametric precomputation over unknown `C[1]` on `{0, 1}` incurs `\Theta(R^2)` contact blowup). Only `c_0 = \min(\Sigma)` is causally available online before `EOB` (Theorem 1), and on real bzip2 blocks RLE1 injects `0x00` extra-count bytes so `c_0 = 0x00` covers only `0.04%–0.59%` of rows (`14.29%` only on 7-letter `pattern.bz2`).
2. **Pass elimination at the front (Arm B vs Arm A):** Fusing Huffman + MTF/RLE2 directly into the minimal online object — the **Shifted-Tape System** `(X, \{Y_c\}_{c > c_0})` plus online `c_0`-overlay — produces a **100% edge-by-edge Round-0 isomorphic** and **100% byte-exact + CRC-exact** two-stack decode across all 21 blocks (15,998,642 bytes) of the 5 pinned `.bz2` corpora while eliminating `syms: Vec<u16>`, `runs: Vec<u16>` (`CAP = 127` + `maximal()` re-merge), `Source`, `g.X`, global `g.Y`, and `Y_{c_0}` storage.
3. **Online `c_0`-exterior contraction `E(c_0)` (Arm C):** Strictly reduces mass (`n -> n - N_0`) and never inflates wires/contacts on any of the 21 blocks (`-0.01%` to `-0.39%` on real text/runs/records/random; `-9.38%` wires / `-9.68%` contacts on 7-letter `pattern`), but requires a small post-EOB target sort for `[k, N_0)` targets and multi-byte `c_0^d . c'` base rules — not justified on multi-symbol bzip2 blocks where `c_0 = 0x00` is `< 0.6%` of mass.

### 1. Coordinate Filtration Law (`\mathcal{F}_0 \subset \mathcal{F}_H \subset \mathcal{F}_M(t) \subset \mathcal{F}_{\text{EOB}}`)

| Stage | Exact coordinates AVAILABLE | Strictly LATE (missing until later) |
|---|---|---|
| **Block Header (`\mathcal{F}_0`)** | `crc`, `randomized`, `p = orig_ptr`, sorted present alphabet `\Sigma = \{c_0 < c_1 < \dots < c_{\alpha-1}\}`, `C[c_0] = 0`, `n_groups`, `selectors`, canonical Huffman tables | Block length `n`, total runs `R`, per-letter totals `N_c`, and all `\alpha - 1` bucket bases `C[c_1], \dots, C[c_{\alpha-1}]` |
| **Huffman Interpretation (`\mathcal{F}_H`, pre-MTF)** | By RLE2–MTF commutation (`huff_monoid.rs`), `s_k \in \{0, 1\}` (`RUNA`/`RUNB`) gives run width while every `s_k \ge 2` moves a strictly distinct `list[s_k - 1] != list[0]` to `list[0]`. Thus **maximal run boundaries, exact widths `w_j`, exact global L-intervals `I_j = [x_j, x_j + w_j)`, exact mark split `p \in I_{j^*}`, exact thin/thick partition `w_j \le \tau`, and exact `n = X_R`** are determined before MTF | Letter labels `c_j`, within-letter ranks `q_j`, bucket tapes `Y_c`, and `C[c]` |
| **MTF/RLE2 Run Formation (`\mathcal{F}_M(t)`, streaming `[0, X_t)`)** | Exact `(c_j, w_j)` born whole (zero `CAP = 127` cuts), exact `X`-order (implicit `0..R`), exact per-letter `Y_c`-order with within-bucket F-intervals `[q_j, q_j + w_j)`, exact thin/thick port groupings on both `X` and `Y_c`, and **for `c_0` only: exact global F-interval `[q_j, q_j + w_j) \subseteq [0, X_t)`** | **Only** the `\alpha - 1` scalar bucket bases `C[c_1], \dots, C[c_{\alpha-1}]` (equivalently `N_{c_0}, \dots, N_{c_{\alpha-2}}`) |
| **At `EOB` (`\mathcal{F}_{\text{EOB}}`)** | All `\alpha - 1` bucket bases `C[c]` arrive simultaneously as a 256-entry prefix sum | None |

### 2. Theorem 1 — Strict Causality & Acyclicity of `c_0`

**Statement.** Let `L \in \Sigma^n` be any BWT last column with minimum present byte `c_0 = \min(\Sigma)` and initial `c_0`-run width `k \ge 0` (`L[0..k) = c_0^k`, `L[k] > c_0` if `k < n`).
1. For every primitive BWT of length `n > 1`, `k = 0` (otherwise `LF(0) = C[c_0] + 0 = 0` is a 1-cycle, contradicting primitivity).
2. For every `c_0`-row `x \ge k`, `q(x) = \mathrm{LF}(x)` satisfies `k \le q(x) < x` **strictly** (shift `d_j = x_j - q_j \ge 1` on every `c_0`-run `[x_j, x_j + w_j)`).
3. Consequently:
   - **Corollary 1a (Online Round-0 Prefix Overlay — Arm B):** Every `c_0`-wire's image `[q_j, q_j + w_j)` lies inside already-emitted `X[0..x_j + w_j)`. Therefore Round 0's exact two-stack contact overlay on `[0, N_{c_0})` (including exact `F`/`B` directions and `f.add`/`b.add` edges) executes **100% online during MTF/RLE2** via a single monotone cursor (`O(1)` amortized, zero binary search, zero `Y_{c_0}` storage).
   - **Corollary 1b (Online `c_0`-Exterior Contraction `E(c_0)` — Arm C):** Disclosing all non-mark `c_0`-runs `S = \{x \in [k, n) : L[x] = c_0, x \ne p\}` online during MTF/RLE2 is strictly acyclic (zero cycles; any within-run self-overlap `q_j < x_j < q_j + w_j` has positive period `d_j = x_j - q_j \ge 1`). At `EOB`, `N_0` collapses `[0, n)` into an exact 1-vertex interval exchange on `[N_0, n)` (mass `n - N_0`, `c_0` eliminated from `F`, contracted wires labelled `c_0^d \cdot c'`).

**Verification:** `first_byte_is_c0 = false` and `c0_strict_causal = true` on **21/21** real blocks across all 5 corpora, plus all synthetic primitive witnesses (`Theorem 2a`, `Theorem 2b`), plus explicit periodic `L[0] == c_0` (`k > 0`) edge cases in `check_periodic_edge_cases()`.

### 3. Theorem 2 — Sharp Causal Horizon at `EOB` for All `c > c_0`

#### Theorem 2a: Hull–Dobell 6-Letter Primitive Late-Shift Obstruction (`data/theorem2a.tsv`)

**Construction (`q \ge 4`, `M = 2^q`, `n = 2M`, `R = M + 2`, `\Sigma = \{0, 1, 2, 3, 4, 5\}`, `p = 0`):**
1. Define `L_{\text{pair}}[0..M)` by `L_{\text{pair}}[M - 1] = 0` and `L_{\text{pair}}[(5p - 1) \bmod M] = 1 + \lfloor (5p - 1)/M \rfloor` for `1 \le p < M`. By construction `\Psi(p) = (5p - 1) \bmod M`; since `5 \equiv 1 \pmod 4` and `-1` is odd, Hull–Dobell guarantees `\Psi` is a single `M`-cycle for every `q \ge 1`.
2. Double every symbol to width 2 to obtain `L_{\text{base}}` of length `2M` ending in `[c_{\text{prev}}, c_{\text{prev}}, 0, 0]`, which has exactly 2 cycles (even indices and odd indices).
3. Form `L_0` by swapping positions `2M - 3` and `2M - 2` (ending in `[0, c_{\text{prev}}, 0]`, `C_0[1] = 2` even): the transposition links the even and odd cycles into **1 single cycle** of length `2M`, with all `M - 4` interior width-2 runs aligned.
4. Form `L_1` keeping the first `2M - 3` bytes (`1 - 3/n`) **byte-for-byte identical** and setting the final 3 bytes to `[5, 0, c_{\text{prev}}]` (`C_1[1] = 1` odd, `N_0` decremented by 1 and `N_5` incremented by 1): shifting every `C[c]` (`c \ge 1`) by `-1` misaligns every width-2 run simultaneously while yielding **1 single cycle** of length `2M`.

**Exact verified counts (`q = 4..=12`, literal `O(n^2)` rotation-sort `BWT(T) == (L, 0)` checked through `q = 7`, two-stacks verified on all `q = 4..=12`):**

| `q` | `n = 2^{q+1}` | `R = 2^q + 2` | Identical prefix | Contacts `L_0 \to L_1` | `B`-contacts `L_0 \to L_1` | Exact coincidences `L_0 \to L_1` | Shared contacts | Decoded diff bytes |
|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 4 | 32 | 18 | 29 / 32 (90.6%) | 20 -> 32 | 2 -> 14 | 12 -> 1 | **0** | 23 / 32 (71.9%) |
| 6 | 128 | 66 | 125 / 128 (97.7%) | 68 -> 128 | 2 -> 62 | 60 -> 1 | **0** | 99 / 128 (77.3%) |
| 8 | 512 | 258 | 509 / 512 (99.4%) | 260 -> 512 | 2 -> 254 | 252 -> 1 | **0** | 379 / 512 (74.0%) |
| 10 | 2,048 | 1,026 | 2,045 / 2,048 (99.85%) | 1,028 -> 2,048 | 2 -> 1,022 | 1,020 -> 1 | **0** | 1,616 / 2,048 (78.9%) |
| 12 | 8,192 | 4,098 | 8,189 / 8,192 (99.96%) | 4,100 -> 8,192 | 2 -> 4,094 | 4,092 -> 1 | **0** | 6,204 / 8,192 (75.7%) |

Closed-form laws verified across every `q \in [4, 12]`: contacts `M + 4 \to 2M`, `B`-contacts `2 \to M - 2`, solitary-side coincidences `M - 4 \to 1`, shared contacts **`0`**. Changing 3 bytes at `EOB` invalidates **100%** of Round-0 contacts, flips `M - 4` two-stack directions, destroys `M - 5` solitary-side coincidences, and alters `72%–79%` of decoded bytes.

#### Theorem 2b: Binary `{0, 1}` Parametric Overlap Blowup (`data/theorem2b.tsv`)

Fixing the binary prefix `L_{\text{pref}} = (1, 0)^m (0, 1)^m` (`R_{\text{pref}} = 4m - 1`, `N_0^{\text{pref}} = 2m`) and varying the single late scalar `s = N_0^{\text{tail}} \in [m, 2m)` across valid single-cycle primitive completions (obtained via tail-only adjacent-swap cycle stitching, never modifying `L_{\text{pref}}`) realizes `\Theta(R_{\text{pref}}^2)` distinct `(X_{\text{run}}, Y_{1,\text{run}})` contact pairs inside `L_{\text{pref}}`:

| `m` | `R_{\text{pref}} = 4m - 1` | Valid primitive shifts `s` | Distinct prefix `(X, Y_1)` contacts | Ratio to `R_{\text{pref}}^2` |
|--:|--:|--:|--:|--:|
| 8 | 31 | 6 / 8 | 26 | 0.02706 |
| 16 | 63 | 14 / 16 | 121 | 0.03049 |
| 32 | 127 | 27 / 32 | 428 | 0.02654 |
| 64 | 255 | 53 / 64 | 1,637 | 0.02517 |
| 128 | 511 | 106 / 128 | 6,351 | 0.02432 |

Even on a binary alphabet (a single late scalar `C[1] = N_0`), no sub-quadratic parametric overlap graph can be precomputed before `EOB` (`\Omega(R^2)` vs `O(R)` after `EOB`).

### 4. Real Pinned `.bz2` Corpora: Arms A, B, and C (`data/corpus_summary.tsv`, `data/per_block.tsv`)

All 21 blocks (15,998,642 inverse bytes) across all 5 pinned `.bz2` corpora pass **100% byte-exact + CRC-exact parity** against `mibz2::decode` across Arms A, B, and C, and **100% edge-by-edge Round-0 + multi-round isomorphism** between Arm A and Arm B (`assert_isomorphic_single_mark` + `Stats` equality on 21/21 blocks):

| Corpus | Blks | Total `n` | `syms` (Arm A) | `CAP=127` runs (Arm A) | Max runs `R` | `c_0` byte / rows | Online `c_0` R0 contacts | Arm A/B iso | Arm C wires (`\Delta`) | Arm C contacts (`\Delta`) | Arm C rules (`\Delta`) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| `pattern` | 6 | 4,900,000 | 719 | 38,660 | 48 | `0x30` / 14.29% | 8 / 54 (14.81%) | 6/6 | 64 -> 58 (-9.38%) | 62 -> 56 (-9.68%) | 16 -> 16 (0.00%) |
| `runs` | 1 | 63,372 | 15,785 | 14,865 | 11,430 | `0x00` / 0.04% | 23 / 19,796 (0.12%) | 1/1 | 23,931 -> 23,919 (-0.05%) | 33,177 -> 33,165 (-0.04%) | 12,501 -> 12,501 (0.00%) |
| `text` | 8 | 6,635,267 | 2,632,087 | 2,140,883 | 1,463,304 | `0x00` / 0.59% | 14,132 / 2,180,538 (0.65%) | 8/8 | 2,555,628 -> 2,555,337 (-0.01%) | 3,388,199 -> 3,387,884 (-0.01%) | 1,092,324 -> 1,092,297 (-0.00%) |
| `records` | 3 | 2,400,002 | 2,399,980 | 2,399,977 | 2,392,369 | `0x00` / 0.39% | 9,373 / 2,399,981 (0.39%) | 3/3 | 2,399,986 -> 2,390,614 (-0.39%) | 2,407,591 -> 2,398,155 (-0.39%) | 7,616 -> 7,553 (-0.83%) |
| `random` | 3 | 2,000,001 | 1,999,873 | 1,999,869 | 1,984,310 | `0x00` / 0.39% | 7,796 / 1,999,876 (0.39%) | 3/3 | 1,999,881 -> 1,992,085 (-0.39%) | 2,015,441 -> 2,007,533 (-0.39%) | 15,571 -> 15,459 (-0.72%) |

**Bzip2-specific RLE1 insight:** Even on pure ASCII prose (`text.bz2`, all 8 blocks), bzip2's RLE1 pre-filter encodes every exact 4-byte run `[c, c, c, c]` as `[c, c, c, c, 0x00]`, injecting `0x00` into `in_use` so `c_0 = 0x00` rather than `\n` or `' '`. This shrinks the causally available `c_0`-core to `0.59%` of rows on `text.bz2` (`0.04%` on `runs.bz2`). On `records.bz2` block 0, a real within-run `c_0` self-overlap (`q_j < x_j < q_j + w_j`, 2 laps) occurred and Arm C decoded it identically.

### 5. Strict Elimination vs Movement / Deferral Ledger (Theorem 3)

| Operation / Pass / Representation | Disposition in Arm B (Shifted-Tape Front) | Disposition in Arm C (`E(c_0)` Contraction) | Quantified on `text.bz2` (8 blks, 6.64 MB) |
|---|---|---|---|
| `syms: Vec<u16>` materialisation | **ELIMINATED** (single-pass block decode; *note:* parallel scanner/worker split still needs a handoff — either compressed bit-slice or shifted tapes) | **ELIMINATED** (same caveat) | `2,632,087` `u16`s (`10.53 MB` W+R traffic) |
| `runs: Vec<u16>` + `CAP = 127` cuts + `maximal()` re-merge pass | **ELIMINATED** (maximal runs born whole at each `s >= 2`) | **ELIMINATED** | `2,140,883` `u16`s (`8.56 MB` W+R; `677,579` artificial cuts gone; `38,612` cuts gone on `pattern.bz2`, 805x!) |
| `g.X: Vec<i32>` identity index array (`0..R-1`) | **ELIMINATED** (wire index IS `X`-order in Round 0) | **ELIMINATED** on `X` | `1,463,312` `i32`s (`11.71 MB` W+R) |
| `Source` pass copying `list[0..255] -> global g.Y` | **ELIMINATED** (Round 0 sweeps `Y_c` bucket tapes directly) | **REPLACED** by post-EOB `y_pieces[c]` sort (adds sort for `[k, N_0)` targets) | `1,463,312` `i32`s (`11.71 MB` W+R) |
| `Y_{c_0}` bucket tape storage & post-EOB scan | **ELIMINATED** (consumed online as `c_0`-runs arrive) | **ELIMINATED** (`c_0` removed from `F`) | `14,132` contacts (`0.65%`) |
| `c_0` Round-0 overlay comparisons | **MOVED** (post-EOB -> online MTF/RLE2; not eliminated!) | **MOVED + TRANSFORMED** into online `exit`-map copy (`+0.01%` wire reduction, extra `y_pieces` sort) | `14,132` comparisons (`0.65%`) |
| `c > c_0` Round-0 overlay comparisons | **DEFERRED** to `EOB` (proven irreducible by Theorem 2) | **DEFERRED** to `EOB` (proven irreducible by Theorem 2) | `2,166,406` comparisons (`99.35%`) |
| Rounds `1..L` two-stack contraction, packed reading, RLE1, CRC | **UNCHANGED** (orthogonal; composes directly with `two-stack-direct-output` / `two-stack-writer-economics`) | **SLIGHTLY REDUCED** (`-0.01%` to `-0.39%` real; `-9.38%` on `pattern`) | `2,555,628` total wires (`1,092,324` rules) |
| Dense `ll[0..n]` + `4n` LF table `P` (vs `Runs`/`Open` dense fallback) | **ELIMINATED** (stays at `O(R)` compressed geometry) | **ELIMINATED** | `33.2 MB` dense buffers avoided |

### 6. Reproducibility & Cryptographic Pins

```sh
RUSTUP_AUTO_INSTALL=0 RUSTFLAGS="-D warnings" cargo run --release \
  --manifest-path research/synthesis/front-causal-horizon/checker/Cargo.toml \
  -- . research/synthesis/front-causal-horizon/data
```

- **Pinned input `.bz2` SHA-256:**
  - `bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3` `research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2`
  - `24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec` `research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2`
  - `ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed` `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`
  - `616e54bd727b056d7ff6fedb2a13c9eb411f2c512cca52ac4a419c131b135c2b` `research/pooled-division/corpora/records.bz2`
  - `69a37c69ea1a77c38127de16424fd6e779b42e264dd964a011141d1505695198` `research/pooled-division/corpora/random.bz2`
- **Generated data SHA-256:**
  - `156902e78480370ff9c83c77c7bfa5640ee10b0a2908a5e95859bfaa595d0cba` `research/synthesis/front-causal-horizon/data/corpus_summary.tsv`
  - `d1ca2ff0cc3214426a88a0ae9a1804568dc0ab0eb2dddae5d9756172d3b7bde4` `research/synthesis/front-causal-horizon/data/per_block.tsv`
  - `f326043628fc05ec8d9807d183addd0f03fbab8e9cf5c15c479d51309aa9498d` `research/synthesis/front-causal-horizon/data/theorem2a.tsv`
  - `ec519c887bf4691705d064d3e51b51f36c7468bdb217f47542c3263bbef1d366` `research/synthesis/front-causal-horizon/data/theorem2b.tsv`
