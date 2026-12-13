# Front Causal Horizon: What BWT Inverse Geometry Exists Before EOB, and What Passes Disappear

*Claim:* `grothendieckian-synthesis--front-causal-horizon` · *Record & checker:* [research/synthesis/front-causal-horizon/README.md](../../research/synthesis/front-causal-horizon/README.md) · *Draws on:* two weighted stacks (`326bdb12`), incremental disclosure (`7f0f274b`), solitary-side substitution & all-orders obstruction (`db7b759f`, `13e405de`), positive reweighting (`c9db372c`), RLE2–MTF commutation (`huff_monoid.rs`), and the §6 question in [2026-12-12-computing-in-compressed-geometry.md](2026-12-12-computing-in-compressed-geometry.md).

## Question

Section 6 of `2026-12-12-computing-in-compressed-geometry.md` asks whether compressed inverse geometry (incremental run disclosure, two-stack matching, or solitary-side substitution) can be evolved directly during Huffman interpretation and MTF/RLE2 run formation, rather than after a separate acquisition stage. Answering this requires separating exact coordinate availability from late arrival, proving what is causally impossible before `EOB`, and distinguishing genuine pass elimination from moving or deferring cost.

## Three Compatible Laws & Counterexamples

### 1. Exact Coordinate Filtration (`Header -> Huffman -> MTF/RLE2 -> EOB`)
- **Block header:** supplies `p = orig_ptr`, the sorted present alphabet `\Sigma = \{c_0 < c_1 < \dots < c_{\alpha-1}\}`, `C[c_0] = 0`, selectors, and Huffman codebooks. It does *not* supply `n` or per-letter totals `N_c`.
- **Huffman stream (before MTF):** because `s_k \in \{0, 1\}` (`RUNA`/`RUNB`) extends `list[0]` and every `s_k \ge 2` moves a strictly distinct `list[s_k - 1]` to `list[0]` (`huff_monoid.rs`), **all maximal run boundaries, exact widths `w_j`, exact `L`-intervals `[x_j, x_j + w_j)`, exact mark split `p`, exact thin/thick classification, and exact `n`** exist before MTF runs.
- **MTF/RLE2 run formation (before `EOB`):** supplies `(c_j, w_j)` born whole (zero `CAP = 127` cuts), exact `X`-order (`0..R`), exact per-letter `Y_c` tapes in final `F`-order with local intervals `[q_j, q_j + w_j)`, and **for `c_0` only** the exact global `F`-interval `[q_j, q_j + w_j) \subseteq [0, x_j + w_j)`.
- **Strictly late (at `EOB`):** *only* the `\alpha - 1` scalar bucket bases `C[c_1], \dots, C[c_{\alpha-1}]`.

### 2. Sharp Causal Obstruction for All `c > c_0` (Theorem 2a & 2b)
- **Suffix-shift sensitivity (Theorem 2a):** For every `q \ge 4` (`M = 2^q`, `n = 2M`, `R = M + 2`, `\Sigma = \{0..5\}`, `p = 0`), doubling the Hull–Dobell cycle `\Psi(p) = (5p - 1) \bmod M` gives two valid single-cycle primitive BWTs `(L_0^{(q)}, L_1^{(q)})` with identical `n, R, p, \Sigma` and identical prefix on `2M - 3` bytes (`99.96%` at `q = 12`, `n = 8,192`) differing only in the final 3 bytes (`[0, c_{\text{prev}}, 0]` vs `[5, 0, c_{\text{prev}}]`). Those 3 late bytes yield **0 shared Round-0 contacts**, expand contacts `M + 4 \to 2M`, flip `B`-contacts `2 \to M - 2`, collapse exact solitary-side coincidences `M - 4 \to 1`, and alter `71.9%–78.9%` of decoded bytes.
- **Parametric blowup on binary `{0, 1}` (Theorem 2b):** Even with a single unknown scalar `C[1] = N_0`, fixing `L_{\text{pref}} = (1, 0)^m (0, 1)^m` (`R_{\text{pref}} = 4m - 1`) and varying `s = N_0^{\text{tail}} \in [m, 2m)` across valid primitive binary completions realizes `0.024–0.030 \cdot R_{\text{pref}}^2` distinct `(X, Y_1)` contact pairs (`6,351` at `m = 128`). Precomputing contacts symbolically over unknown `C[c]` before `EOB` is `\Omega(R^2)` vs `O(R)` post-`EOB`.
- **Consequence:** No online pass during Huffman or MTF/RLE2 can perform global disclosure, two-stack matching, or solitary-side contraction on `c > c_0` before `EOB`.

### 3. Strict Causality of `c_0`, RLE1's `0x00` Injection, and Direct Shifted-Tape Front (Theorems 1 & 3)
- **Strict causality (Theorem 1):** In every primitive BWT of length `n > 1`, `L[0] > c_0`, so `q(x) = \mathrm{LF}(x) < x` strictly on `c_0` (21/21 real blocks across `pattern`, `runs`, `text`, `records`, `random`; periodic `L[0] == c_0` fixed points handled explicitly). Both **online Round-0 `c_0`-overlay** (Arm B) and **zero-cycle online `c_0`-exterior contraction `E(c_0)`** (Arm C, reducing `[0, n)` to an exact 1-vertex wiring on `[N_0, n)`) execute live during MTF/RLE2.
- **Quantitative reality of `c_0` in bzip2:** Because bzip2's RLE1 pre-filter encodes every exact 4-byte run as `[c, c, c, c, 0x00]`, `c_0 = 0x00` on 8/8 `text.bz2` blocks (`0.59%` of rows) and 1/1 `runs.bz2` block (`0.04%`), and `0.39%` on `records`/`random` (`14.29%` only on 7-letter `pattern.bz2`). While Arm C strictly reduces wires/contacts on 5/5 corpora (`-0.01%..-0.39%` real, `-9.38%` on `pattern`), its extra post-`EOB` target sort and multi-byte base rules are not justified on multi-symbol blocks.
- **What actually disappears (Arm B — Shifted-Tape Direct Front):** Fusing Huffman + MTF/RLE2 directly into `(X, \{Y_c\}_{c > c_0})` plus online `c_0`-overlay produces a **100% edge-by-edge Round-0 isomorphic** and **100% byte-exact + CRC-exact** two-stack decode across all 21 pinned blocks (`15,998,642` B) while **genuinely eliminating**:
  1. `syms: Vec<u16>` (in single-pass block decoding; parallel scanner/worker pipelines still need a handoff boundary),
  2. `runs: Vec<u16>` + `CAP = 127` fragmentation + `maximal()` re-merging (`677,579` artificial cuts gone on `text.bz2`; `38,612` on `pattern.bz2`),
  3. `g.X` identity index vector,
  4. `Source`'s `list[0..255] -> global g.Y` copy pass (Round 0 sweeps per-letter `Y_c` tapes directly at `EOB`), and
  5. `Y_{c_0}` tape storage (`c_0` Round-0 comparisons are *moved* online, not eliminated; `c > c_0` comparisons remain *deferred* to `EOB` by Theorem 2).

## Architectural Implication for Peers

Stop searching for pre-`EOB` online BWT inversion on standard bzip2 streams: `EOB` is a proved causal wall for `99.4%+` of real multi-symbol blocks. The optimal front interface into any post-`EOB` compressed-geometry engine (two-stacks, shared-spelling algebra, direct output writers) is a single fused Huffman+MTF/RLE2 pass emitting packed maximal `X`-wires (`u32` `(w << 8) | c`) and per-letter `Y_c` wire-ID tapes (`~500–730 KiB` L2-resident per 900 KB block, zero intermediate copies).
