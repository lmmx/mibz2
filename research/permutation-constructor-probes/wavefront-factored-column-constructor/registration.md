# Registration: a complete wavefront derived-column constructor, with factored acquisition priced

Frozen on 6 December 2026 on `origin/master` `b0f25f8c543cd4aae4b435812d11d9f49e2ecf2c`, before any
new arm is implemented and before any census or timing of it. Investigation
`permutation-constructor-golf--wavefront-factored-column-constructor` (mechanism
`f-band-wavefront-column-constructor`).

Premises (read, not re-derived):

- `#2561` (`bwt-direct-return-boundaries`, merge `fd2b5b9a`): Theorem 4 (forward/backward first-hit
  duality, width-1 `F`-band extinction) and Q4: seeding every `L`-run boundary gap and moving it by
  its `F`-band's shift until it lands on an interior gap of `I(top_3gram)` reproduces all `741,283`
  `L_D` run boundaries on the 116 held-out blocks; `86.33%` of non-hitting seeds die at step 0;
  `13,561,070` pair moves in `B_wave = 1,767,332` distinct `(step, F-band)` activations. Left open:
  the pair updates themselves, derived-letter codes and `23.59M` fused / `34.52M` unshared spelling.
- `#2568` (`depth-one-routing-acquisition`, merge `f3f57f67`): factored `L -> C -> W` with
  `C = I(w[0])` costs `0.9467x` direct in substitution steps at `K = 1` (`10.44M + 2.18M` vs
  `13.34M`), multi-context break-even `K* = 2` (`0.554x`), counted without building `rho_C`.
- `#2519` (`derived-column-rle-constructor`, merge `2c6e2230`): `v4d`'s bands are exactly the
  derived column's maximal runs (`741,399 = r_D`, plus `111` `orig_ptr` anchors and `2` split
  pieces), `v4e` writes `derived_select_rle_u8` from them, and elimination (~70% of `C`) is the
  cost; "a rescue must obtain `L_D`'s runs without eliminating the `n - m` non-anchor rows".

## Question

On `A = I(top_3gram) ∪ {orig_ptr}` and the 116 held-out Wikidata blocks: does a constructor that
obtains `L_D`'s runs by the `F`-band wavefront (no elimination of non-anchor rows), then assigns
derived-letter codes, spells the word dictionary and writes `derived_select_rle_u8` plus the
primary-row rule, emitting through the same consumer as `v4e`, beat `v4d_endpoint_direct7` and reach
paid break-even with four-lane Open, charging all construction, code assignment, spelling,
dictionary, primary-row and emission work? Does single-letter factoring (`L -> C -> W`) reduce the
charged work once `rho_C` itself is built, and from which `K` does multi-context amortisation pay?

## Construction (all inside paid `C`)

Input is the block's run records (`records`) exactly as the existing arms receive them.

1. **Discovery (shared, unchanged):** `discover_top_3gram_bnb` and the density guard, exactly as
   `v4d`/`v4e` (same decline decisions). It yields the maximal `L`-runs `(u_m, byte_m)`, `C[]` and
   `I(top_3gram) = [lo, hi)`.
2. **Run-length rank structures:** `F`-band start `a_m` per run; a row-rank bitvector with inline
   counts over `L`-run starts (for `LF(j) = j + (a_m - u_m)`, `m = rank_L(j) - 1`) and over `F`-band
   starts (for the `F`-band of a gap and its shift `u_m - a_m`). Size `O(n/8 + r)`, no `O(n)` word
   arrays.
3. **Wavefront (M1 + M3):** seeds are the `r - 1` `L`-run boundary gaps; a seed already interior to
   `I` hits; otherwise it moves by its `F`-band's shift while both rows stay in one width-`>= 2`
   `F`-band, dies at the first band cut, hits on landing on an interior gap of `I`. Hits mark `L_D`
   run boundaries; `L_D` runs are read off a `k`-bit mark vector.
4. **Spelling, codes, dictionary:** for each `L_D` run starting at `u`, its backward word is read by
   `LF` steps from `u` until the walk re-enters `I`; the landing row `a` gives the run's forward
   piece `(start = a - lo, width, word, delta = u - a)`. The word is interned (hash plus byte
   compare) into `spans` and padded forward `spelling`; codes are first-seen order.
   - `wf0_wavefront_direct`: every run's word is walked in full (`Σ = 34.52M` unshared steps).
   - `wf1_wavefront_fused` (the primary candidate): a run whose boundary seed hit after `t` moves
     takes its first `t` backward letters from the previous run's word (the pair travelled together)
     and resumes `LF` at the seed's `+1` row (`Σ ≈ 23.59M` steps). A seed whose path touched the gap
     `lo - 1` or `hi - 1` (a pair straddling `I`'s edge; at most two per block) is spelled in full.
5. **Primary row:** `Inside` sets `mark_r`; otherwise walk `LF` from `orig_ptr` to the first row of
   `I` (`r_split`, `s1`), and split `r_split`'s word `s1 s2` with `r_dest` taken from its piece;
   `OutsideDisjoint` when no row of `I` is reached within `n` steps. `s1`/`s2` spans point into the
   padded spelling. Then `write_rle` exactly as `v4e`.

## Arms and exactness (before any timing)

| Arm | `C` | `E` |
|---|---|---|
| `ctrl_open_fwd_4lane` | unchanged | unchanged |
| `v4d_endpoint_direct7` | unchanged, frozen | `consume_flat_c32_1lane` |
| `v4e_bands_rle_u8` | unchanged, frozen | `consume_rle_u8` |
| `wf0_wavefront_direct` | steps 1-5, full spelling | `consume_rle_u8` |
| `wf1_wavefront_fused` | steps 1-5, fused spelling | `consume_rle_u8` |

Exactness (all must hold, else no timing and the failing arm is fixed or STOPped): `wf0`/`wf1`
byte-identical to `mibz2::bwt::walk` on the 15 routing fixtures, the 14-case synthetic suite, the
guard corpora (decline decisions identical to `v4d`) and all 233 primary Wikidata blocks; on every
non-declined block the `wf` piece list equals `v4e`'s after `write_rle` (start, width, delta, and
word bytes in place of codes, except an unjoined `r_split` wildcard whose code is unread).

## Factored and multi-context pricing (exact counts, decides whether a factored arm is timed)

Counts per block, summed over the 116 held-out blocks: direct charged work
`D1 = (r - 1) seed tests + pair moves to I`; factored charged work
`F1 = (r - 1) seed tests + moves to C-interior gaps + B_C + moves on rho_C bands to I`, where
`C = I(w[0])` and `B_C = Σ` over `L_C` runs of the `LF` steps that find each run's landing row in `C`
(the cost of building `rho_C`'s band shifts, omitted by `#2568`'s counts). **A factored arm
`wf2_factored` is implemented and timed only if `F1 <= 0.90 D1`**; otherwise it is recorded as a
priced obstruction. Multi-context: for the top `K = 1, 2, 4, 8, 16` trigrams of `C`,
`DK = Σ_j D1(W_j)` against `FK = (r - 1) + moves to C + B_C + Σ_j moves C -> W_j`, reporting the
smallest `K` with `FK <= 0.90 DK`. Multi-context is count-only here: the target consumer serves one
`top_3gram`, so no `K >= 2` product is timed under this registration.

## Timing and decision (workstation, decisive)

- Development timing on this container is diagnostic only and decides nothing.
- **Decisive run:** the i9-10900K workstation, one pinned core, same run, interleaved and
  order-rotated arms, 7 repeats, `WARM` and 64 MiB-evict cells, baseline x86-64 and
  `-C target-cpu=native` builds (four cells), `C + E` summed over the 116 held-out blocks per
  repeat, guard on, decline fallback to Open as in the existing harness.
- **Validity:** a cell is valid when `ctrl_open_fwd_4lane`'s `C + E` `max / min <= 1.25`. A recipe
  attempt with fewer than two valid cells may be retried once; a second such attempt is `VOID`.
- **G1 (beats `v4d`):** in every valid cell `wf1` median `C + E` strictly below `v4d`'s with at
  least 5 of 7 paired repeats lower.
- **G2 (paid break-even with Open):** in every valid cell `wf1` median `C + E <= 1.00x`
  `ctrl_open_fwd_4lane`.
- **Verdict:** `PASS` = G1 and G2 with at least two valid cells. `SCOPED` = G1 without G2: a
  measured constructor improvement over `v4d` that does not reach Open; reported with the phase split
  and the dead-ends row naming G2. `STOP` = G1 fails or `VOID`. `wf0` is an ablation of the fused
  spelling and does not change the verdict.
- Reported, not gated: phases (`disc`, rank build, wavefront, spelling+intern, rle write, `E`),
  counts (seeds, moves, `B_wave`, spelled steps, copied letters, `σ_D`, pieces), routing and full
  bytes, peak scratch.

## Budget and outputs

This session's lease (6 hours) for implementation, exactness and container development; one
workstation attempt (cap 20 minutes, `expect=10m`), one retry only under the validity rule above;
no spending change. Outputs: standalone `#![forbid(unsafe_code)]` crate here (copied modules pinned by
SHA-256 against `derived-column-rle-constructor` at `b0f25f8c`), append-only `INVESTIGATION.md`,
raw TSVs with a SHA-256 manifest, the workstation bundle on `evidence`, a constructor receipt, a
delta, and a `dead-ends.tsv` row on `SCOPED`/`STOP`.
