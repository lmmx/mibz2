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
