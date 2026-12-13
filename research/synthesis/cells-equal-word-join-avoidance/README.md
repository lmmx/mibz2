# Equal-word joins in W16 Cells: duplicate origins, join-skipping obstruction, and zero-hash streak invariants

- **Investigation:** `grothendieckian-synthesis--cells-equal-word-join-avoidance`
- **Mechanism:** `cells-equal-word-construction-avoidance`
- **Protocol frozen** on 9 December 2026 at base `origin/master` `3dd30bf6cbc01769aedbeb2078431d3e58de52e7`, before any checker code or corpus measurement.

---

## Frozen pre-data protocol

### 1. Question

The 9 December 2026 01:26Z and 01:52Z journal entries (`docs/journal/2026-12-08-routing-and-spelling/README.md`, `0126-claude.md` §3) ask whether duplicate canonical rule names in right-end Rauzy–Veech (`Cells`) induction can avoid **construction work** rather than only change emission:

1. **Structural origin of duplicate names in W16 Cells.** In production W16 Cells (`src/cells.rs`: primary-row split, inline `SMALL = 16` byte arena, binary `> 16 B` rules), every step joins the rightmost top letter `A` and rightmost bottom letter `B` into a cell `C = A · B`. Partition every duplicate cell creation (`W(C)` equal to an earlier cell's exact byte string) into five mutually exclusive structural classes, separately for inline `<= 16 B` cells and `> 16 B` rule cells:
   - **S1a (Zero-hash bottom-streak cascade):** `A` is unchanged from the immediately preceding step (`A == prev_A`) AND `B` carries the exact same 64-bit descriptor `bw == prev_bw` purely from initial same-byte slots (`1 | (first + c) << 32`) plus prior S1a handle reuse (`cw = prev_cw`), requiring zero hash table and zero memory probe.
   - **S1b (Cross-streak bottom-adjacent equal word):** `A == prev_A` and `W(B) == W(prev_B)`, yet `bw != prev_bw` under streak-only propagation (adjacent equal-word bottom bands born from distinct earlier streaks).
   - **S2 (Bottom-wins top-adjacent duplicate):** `B == prev_B` and `W(A) == W(prev_A)` (from consecutive top-adjacent letters carrying the same word).
   - **S3a (Non-local same-pair duplicate):** not immediate (`A != prev_A` or `W(B) != W(prev_B)`), `W(C) == W(C_0)` for an earlier cell `C_0`, and the canonical child-word pair `(W(A), W(B))` equals `(W(A_0), W(B_0))`.
   - **S3b (Different-factorisation collision):** `W(C) == W(C_0)` with `(W(A), W(B)) != (W(A_0), W(B_0))`.

   Also quantify the **W16 child-visibility gap**: how many `> 16 B` rule duplicates are seen if interning keys only `> 16 B` rules by raw `(aw, bw)` descriptors (without canonicalising `<= 16 B` arena children), versus with S1a arena dedup, versus full canonical interning of all lengths.

2. **Can equal-word bands skip or replay construction joins?** Test two distinct construction-avoidance mechanisms:
   - **(H1) Merging equal-word bands or replaying future joins:** Determine mathematically whether two bands carrying the same word `w` can be merged in the interval exchange without altering the induced permutation, and measure empirically across all 233 Wikidata blocks how often a duplicate-word band's subsequent join (immediate next partner/width, or full remaining join transcript until termination) repeats an earlier equal-word band's join transcript.
   - **(H2) Zero-hash streak deduplication (`bw == prev_bw`) and writer compatibility:** Quantify how much arena materialisation (`copy16` pairs, arena bytes) and rule creation (`> 16 B` rule records) is eliminated purely by the single-register check `A == prev_A && bw == prev_bw`, test whether arena-only (`<= 16 B`) S1a reuse is drop-in compatible with the completely unchanged one-scan writer (`src/cells_owned.rs`), and determine whether `> 16 B` rule sharing breaks `write_owned`'s invariants.

3. **Are there cheaper/free Cells invariants that decide global whole-word equality?** Test whether local register-resident invariants already available at a strict cut—`(len, width)`, `(len, la, lb)`, `(len, first_byte, last_byte)`—decide whole-word equality, or produce exact counterexamples and false-positive rates on all 233 Wikidata blocks.

### 2. Material drawn on (exact paths and pins)

All at `origin/master` commit `3dd30bf6cbc01769aedbeb2078431d3e58de52e7`:
- `docs/journal/2026-12-08-routing-and-spelling/README.md` (01:26Z and 01:52Z entries; T91 framing and open construction questions).
- `docs/journal/2026-12-08-exchange/0126-claude.md` (§3 questions 1 and 2: structural origin of duplicate names, skipping/replaying joins, free Cells invariants).
- `docs/journal/2026-12-08-exchange/0126-chatgpt.md` (§1–2: Lyndon-tree canonical interning, W16 bundling).
- `docs/journal/monodromy/2026-11-10-rauzy-veech.md` (§5.5–5.6: Theorems 1–4, unbundled duplicate census `0.470 S` distinct, `0.224 S` immediate repeats, `0.306 S` earlier repeats, proof that two top-adjacent letters never carry one word).
- `src/cells.rs` (`slots`, `induce_cells`, `write_cells`: exact W16 layout, primary-row split, `SMALL = 16`, slot reuse).
- `src/cells_owned.rs` (`write_owned`, `owned_scan`, `owned_copies`: one-scan writer ownership test `w == later` and in-place `tail > j` command buffer).
- `research/synthesis/cells-step-counters/README.md` (exact step count `27,439,756` on unsplit Wikidata x1; block loader pattern).
- `bench/wikidata.json` (`wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks, 117 train / 116 held-out).

### 3. Form of result sought

Type **(b) Bridge + (c) Precise Obstruction + (d) Reformulation**:
- A proved obstruction with minimal witnesses and 233-block measurements for band-merging / future-join replay (H1), for local register-only global equality tests, and for sharing `> 16 B` rule IDs inside unchanged `write_owned`.
- An exact structural decomposition of duplicate origins in W16 Cells, proving that cascading zero-hash bottom-streak reuse (`bw == prev_bw`) is a zero-false-positive, zero-probe invariant already in registers whose `<= 16 B` arena form is 100% compatible with unchanged `write_owned`, together with exact construction-work counts and standalone indicative prototype measurements (zero edits to `src/`, `bench/`, or root `Cargo.toml`).

### 4. Checks

- **E0 (Exhaustive and adversarial small-case checks, 0 mismatches required):**
  - All primitive binary blocks with `2 <= n <= 12` (every primary index `p in 0..n`) and all primitive ternary blocks with `2 <= n <= 7` (every primary index `p in 0..n`), plus 1,000 seeded random blocks (`n <= 64`, alphabet size 2..16):
    1. Pure-Rust W16 `slots` + `induce_cells` + `write_owned`/`write_cells` matches direct LF BWT inversion byte-for-byte on every block.
    2. Zero-hash S1a arena dedup (`<= 16 B`) through unchanged `write_owned`/`write_cells` matches byte-for-byte on every block.
    3. Proposition 1 (`S2 == 0` identically, even with primary-row split) holds on every block.
    4. Proposition 3 (`S3b == 0` for all unmarked W16 cells) holds on every block.
    5. Constructive witnesses pass explicit assertions for:
       - Proposition 2 (two equal-word bands with non-adjacent top positions and diverging future joins);
       - Proposition 3 (false-positive witnesses for `(len, width)`, `(len, la, lb)`, `(len, first_byte, last_byte)`);
       - Proposition 4 (minimal full-period block where global `> 16 B` rule interning causes unchanged `owned_scan` to produce wrong bytes via both `w == later` ownership overwrite and `tail > j` command drop).
- **E1 (Wikidata parity, 233 blocks, SHA-256 `82f65ace…`):**
  - Input stream SHA-256 equals `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (233 blocks: 117 train, 116 held-out).
  - Baseline W16 Cells and S1a-arena-dedup W16 Cells both reproduce the exact BWT-inverted bytes of all 233 blocks through unchanged `write_owned`/`write_cells` with 0 mismatches.
  - Report both all 233 blocks (held-out 116 as verdict split, train 117 alongside) AND the Cells-admitted subset (`10 * recs < n && 64 * recs >= n`).
- **E2 (Census and standalone prototype measurements on all 233 Wikidata blocks):**
  - Full S1a / S1b / S2 / S3a / S3b decomposition for `<= 16 B` cells, `> 16 B` rules, and all cells combined, broken down by step kind (`ra > rb`, `ra == rb`, `ra < rb`).
  - W16 visibility comparison: raw `(aw, bw)` interning of `> 16 B` only vs S1a-only vs full canonical interning (all lengths).
  - Equal-word future-join replay census: immediate next-join match rate (partner word; partner word + step kind; partner word + width) and full remaining join-transcript exact-match rate across equal-word bands.
  - Local register-invariant false-positive census on all 233 blocks.
  - Exact operation-count ledger for construction work removed by S1a zero-hash dedup (skipped `copy16` pairs, arena bytes saved, rule records saved, peak arena/rule footprint) plus container-only indicative timing of standalone baseline vs S1a-arena-dedup kernels (explicitly labelled indicative, not workstation pricing).

### 5. Propositions to be proved (stated before data)

- **Proposition 1 (No bottom-wins streak duplicates, `S2 == 0`).** In production W16 right-end Cells induction (including `slots()`'s primary-row split), no two top-adjacent letters ever carry the same unmarked word. Consequently, `S2 == 0` identically: no `ra < rb` continuation step (`B == prev_B`) ever repeats the immediately preceding cell's word. Every immediate duplicate (`A == prev_A` or `B == prev_B`) arises from a top-wins streak (`A == prev_A`, `W(B) == W(prev_B)`), including the streak's terminal `ra == rb` or `ra < rb` step.
- **Proposition 2 (Interval-exchange obstruction to band merging and join replay).** Two distinct bands `X_1, X_2` carrying the same word `w` occupy non-adjacent intervals in the top order with distinct displacements `delta_1 != delta_2` in the induced interval exchange `E_m`. Merging them alters the permutation `pi_m` and corrupts subsequent cut boundaries. Furthermore, word equality does not determine future joins: `X_1` and `X_2` can have arbitrary distinct widths and meet unrelated opposite-front partners (explicit witness family).
- **Proposition 3 (Canonical pair completeness, W16 visibility gap, and free-invariant dichotomy).** For unmarked W16 cells (even with primary-row split), canonical child-pair equality `(canon(A), canon(B))` is equivalent to exact whole-word byte equality (`S3b == 0`) because the right-end induction computes the Lyndon standard factorisation on every unmarked interval. However, keying `> 16 B` rules by raw `(aw, bw)` without canonicalising `<= 16 B` arena children is incomplete whenever an equal `<= 16 B` child occupies two arena offsets. No local numeric register tuple (`(len, width)`, `(len, la, lb)`, `(len, first_byte, last_byte)`) decides whole-word equality (explicit witnesses). Conversely, `A == prev_A && bw == prev_bw` is an exact, zero-false-positive, zero-hash register test whose handle reuse (`cw = prev_cw`) propagates bit-identity to bottom-adjacent descendants across rounds.
- **Proposition 4 (Asymmetry of `write_owned` compatibility).** Reusing `cw = prev_cw` for inline `<= 16 B` arena words (`r < ro`) is unconditionally sound with the unchanged one-scan writer (`src/cells_owned.rs`), which copies arena leaves directly from `base.add(r)` without touching `pos` or `w == later`. Reusing `> 16 B` rule offsets (`r >= ro`) across non-adjacent parents violates both `owned_scan`'s single-streak ownership test (`w == later`) and its at-most-one-command-per-parent in-place buffer bound (`tail > j`), producing silent byte corruption on an explicit minimal full-period block.

### 6. Frozen decision rule (held-out 116 Wikidata blocks)

- **On join-skipping / replay (H1):**
  - **OBSTRUCTION** if Proposition 2 is proved with explicit witnesses AND the held-out fraction of equal-word bands whose full remaining join sequence matches any earlier equal-word band's exact `(partner_word, cut_width)` transcript is `< 10%` (and top-slot rewiring cannot be omitted without altering `pi_m`).
  - **BRIDGE** otherwise, with a paper estimate of skipped steps against Cells' step cost.
- **On zero-hash S1a construction avoidance (H2):**
  - **BRIDGE** if S1a (`bw == prev_bw`, zero hash table) removes `>= 30%` of all W16 duplicate cell creations (or `>= 25%` of all `<= 16 B` arena materialisations) on held-out Wikidata with `0` byte mismatches through unchanged `write_owned`, and achieves positive net indicative speed-up on the standalone container benchmark. If BRIDGE, open an `idea` claim for a bounded i9 probe of zero-hash S1a arena dedup in `src/cells.rs`.
  - **SCOPED** if S1a removes `10%..30%` of duplicate cell creations (quantifying the exact free ceiling vs hash-table interning).
  - **OBSTRUCTION** if S1a removes `< 10%` of duplicate cell creations.

### 7. Budget

One bounded working session on one cloud host (at most 2 hours wall time for checker, exhaustive tests, 233-block Wikidata census, standalone indicative timing, and PR integration). Zero edits to `src/`, `bench/`, or root `Cargo.toml`. No workstation queue run in this investigation.

---

## Results (after the freeze; protocol commit `de167f21f5`)

Checker: `checker/` (`#![forbid(unsafe_code)]`, `cargo clippy -- -D warnings` clean). All raw tables and logs are in `data/` and verified by `data/SHA256SUMS`. Corpus: pinned `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 full blocks with `n >= 65,536`, 117 train / 116 held-out, 209,697,662 rows, 27,439,756 W16 Cells steps — exact step-count parity with `cells-step-counters`).

### 1. Verification (E0 and E1)

- **E0 passed with 0 mismatches across 12,252 blocks (127,302 cells):**
  - All 8,030 primitive binary strings with `2 <= n <= 12` (exhausting every cyclic BWT column and every primary index `p in 0..n`), all 3,222 primitive ternary strings with `2 <= n <= 7`, and 1,000 seeded random blocks (`17 <= n <= 64`, alphabet 2..16).
  - Byte-for-byte parity against direct LF BWT inversion for: (1) Baseline W16 Cells + unchanged `write_owned`, (2) `S1aArenaOnly` + unchanged `write_owned`, (3) `induce_fast(s1a=true, defer_streak_stores=true)` + unchanged `write_owned`, and (4) `S1aAllLengths` + two-pass `write_cells`.
  - `S2 = 0` and `S3b = 0` across all 12,252 blocks (`S1a = 3,877`, `S1b = 321`, `S3a = 9,922`).
  - All constructive witnesses passed:
    - **Witness 2 (Prop. 2):** `"abacabdbabacaeabfb"` (`dup_bands = 1`, `full_exact_replay = 0/1`).
    - **Witness 3A (Prop. 3, local register collisions):** `"!zabbbbbbbbcbbbbbbbzabbbbbbbbcbbbbbbbzabbbbbbbbdbbbbbbbzabbbbbbbbdbbbbbbbz"` (`n = 74`, 4 colliding `> 16 B` words on `(len, width)`, `(len, la, lb)`, and `(len, first_byte, last_byte)`).
    - **Witness 3B (Prop. 3, W16 visibility gap):** `trial 0` (`n = 78`, 23 `> 16 B` rules, `full_canon_dups = 2`, `raw_aw_bw_dups = 0`, `s1a_arena+raw_dups = 1`).
    - **Witness 4A (Prop. 4, unchanged `write_owned` corruption under `> 16 B` global interning):** `trial 95` (`n = 185`, two-pass `write_cells` exact, unchanged `write_owned` corrupts `22/185` bytes with `pos_overwrites = 1`).
- **E1 parity passed with 0 mismatches on all 233 Wikidata blocks:**
  - Baseline W16 Cells, `S1aArenaOnly`, and `S1aArenaOnly + defer_streak_stores` decode all 233/233 Wikidata blocks byte-for-byte identically to `mibz2::bwt::Segmented` through **completely unchanged `write_owned`** (`owned_taken = 233/233`, exact same `2,528,876` copy commands).
  - `S2 = 0` and `S3b = 0` across all 27,439,756 Wikidata cells.

### 2. Proofs of Propositions 1–4

**Proposition 1 (No bottom-wins streak duplicates, `S2 == 0`; proved, checked on 12,252 E0 blocks + 233 Wikidata blocks).**
*Proof.* At initialisation (`src/cells.rs::slots`), every maximal run of identical bytes in `L` forms one top letter, except the run containing the primary row `p`, which is split into at most three top letters: `[start, p)` (unmarked), `{p}` (marked with `MARK`), and `(p, end)` (unmarked). No two top-adjacent letters share an unmarked byte: any two adjacent unmarked letters belong to distinct runs of `L`, and `{p}` carries `MARK` so its word never matches an unmarked neighbour. By induction on right-end cuts (MONODROMY 1 §5.6), suppose two top-adjacent unmarked letters `X, Y` ever carried the same word `w` at prefix `[0, m)`. Their top boundary `x` separates two suffixes starting with `w` whose LF orbits stay adjacent at every step through `w`, so neither their common first byte nor any interior step could have been cut at a run start of `L` or at `{p}` — contradicting that `x` was an initial top boundary. Consequently, during any bottom-wins continuation (`ra < rb`, `B` fixed while `A` advances along top-adjacent letters), `W(A') != W(A)`, hence `W(A'·B) != W(A·B)` and `S2 == 0` identically. Every immediate duplicate therefore comes exclusively from top-wins streaks (`A == prev_A`, `W(B) == W(prev_B)`), including the streak's terminal `ra == rb` or `ra < rb` step. ∎

**Proposition 2 (Interval-exchange obstruction to band merging and join replay; proved + witnessed).**
*Proof.* Let `X_1, X_2` be two distinct unmarked bands in the induced interval exchange `E_m` carrying the same word `w`. By Proposition 1, `X_1` and `X_2` cannot be adjacent on the top order. Write `I_1 = [t_1, t_1 + w_1)` and `I_2 = [t_2, t_2 + w_2)` for their top intervals (with `t_1 + w_1 < t_2`) and `J_1 = [b_1, b_1 + w_1)`, `J_2 = [b_2, b_2 + w_2)` for their bottom images. Even if `J_1` and `J_2` are adjacent on the bottom order (`b_2 = b_1 + w_1`, as created by an `S1a` top-wins streak), their translation displacements `delta_1 = b_1 - t_1` and `delta_2 = b_2 - t_2` satisfy `delta_1 - delta_2 = (t_2 - t_1) - w_1 > 0`, so `delta_1 != delta_2`. Any representation that merges `X_1` and `X_2` into one band destroys the intervening top interval `[t_1 + w_1, t_2)` and alters `pi_m`. Therefore `X_1` and `X_2` must keep distinct top slots `ts_1 != ts_2` and distinct bottom-to-top links. Moreover, their future joins are determined by their geometric widths `w_1, w_2` and the unrelated opposite-front partners they meet when `t_1 + w_1` and `t_2 + w_2` reach the front, not by `w` (Witness 2; quantified in §4 below). ∎

**Proposition 3 (Canonical completeness, W16 visibility gap, and free-invariant dichotomy; proved + witnessed).**
*Proof.* On any unmarked interval of `E_m`, the primary-row split adds no boundary inside an unmarked band (every unmarked split piece of `p`'s run keeps the exact same rotation-rank order relative to all other rows), so right-end induction removes interior cuts in decreasing suffix-rank order and produces the unique right Lyndon standard factorisation `w = u · v` (MONODROMY 1 §5.6 Theorems 1–2). Thus canonical `(canon(A), canon(B))` equality is equivalent to whole-word byte equality on all unmarked cells (`S3b == 0` verified across all 12,252 E0 blocks and all 27,439,756 Wikidata cells). However, in W16 Cells (`SMALL = 16`), each `<= 16 B` cell copies its bytes to a fresh arena offset `top`, so two equal `<= 16 B` children hold different 64-bit descriptors `aw_1 != aw_2`; keying `> 16 B` rules by raw `(aw, bw)` therefore misses every duplicate whose `<= 16 B` child occupies two arena offsets (Witness 3B; 99.75% missed on held-out Wikidata). No local register tuple `(len, width)`, `(len, la, lb)`, or `(len, first_byte, last_byte)` decides equality (Witness 3A; 84%–99% colliding words on Wikidata). Conversely, `A == prev_A && bw == prev_bw` is exact by construction (zero false positives, zero hash probes), and reusing `cw = prev_cw` preserves descriptor bit-identity across all consecutive bottom-adjacent cells born in that streak, enabling multi-round `S1a` cascades. ∎

**Proposition 4 (Asymmetry of `write_owned` compatibility; proved + witnessed across 233/233 blocks).**
*Proof.* In `src/cells_owned.rs::owned_scan`, any child with `r < ro` (an inline `<= 16 B` arena word) is emitted directly by `copy_small(dst + d, base + r, len)` without reading or writing `pos` or checking `w == later`. Sharing arena offsets (`S1aArenaOnly`) is therefore unconditionally sound with unchanged `write_owned` (233/233 Wikidata blocks and 12,252/12,252 E0 blocks byte-exact). Conversely, any child with `r >= ro` (a `> 16 B` rule) relies on two invariants of uninterned induction: (i) all parents referencing rule `r` form one contiguous suffix of rule indices (checked by `w == later`), and (ii) each parent emits at most one command (ensuring `tail > j` in the in-place command buffer). Sharing a `> 16 B` rule across non-adjacent parents violates (i): unchanged `write_owned` overwrites `pos[r]` on the earlier parent without emitting a copy command for the later parent's destination, silently corrupting output bytes. On `S1aAllLengths` (sharing `> 16 B` rules even on `S1a` streaks alone), two-pass `write_cells` is **233/233 byte-exact**, while **unchanged `write_owned` corrupts all 233/233 Wikidata blocks** (`11,347,765` wrong bytes, `107,820` `pos` overwrites; `data/replay_anatomy.txt`). Furthermore, naively replacing `w == later` with `pos[r] != NIL` breaks (ii) whenever both children of one parent already have owners, requiring an external command buffer or a two-pass writer. ∎

### 3. Structural Origin of Duplicate Names & the W16 Visibility Gap (E2)

| Metric | Held-out (116 blks, verdict) | Train (117 blks) | All 233 blks | Cells-admitted held-out (96 blks) |
|---|---:|---:|---:|---:|
| Rows `n` | 104,398,845 | 105,298,817 | 209,697,662 | 86,399,484 |
| Total cells (`marked`) | 13,656,952 (4,141) | 13,782,804 (3,945) | 27,439,756 (8,086) | 9,919,785 (3,458) |
| `<= 16 B` inline cells | 9,535,748 (69.82%) | 9,727,695 (70.58%) | 19,263,443 (70.20%) | 6,788,036 (68.43%) |
| `> 16 B` rule cells (unmarked) | 4,117,063 (30.18%) | 4,051,164 (29.42%) | 8,168,227 (29.80%) | 3,128,291 (31.57%) |
| Distinct canonical words (unmarked) | 6,432,039 | 6,464,741 | 12,896,780 | 4,690,854 |
| Total unmarked duplicates | 7,220,772 (52.89%) | 7,314,118 (53.08%) | 14,534,890 (52.99%) | 5,225,473 (52.70%) |
| **S1a** (zero-hash streak cascade) | **1,748,263 (24.21% dups)** | 1,793,492 (24.52%) | 3,541,755 (24.37%) | 1,311,522 (25.10%) |
| — S1a `<= 16 B` (% of `<= 16 B`) | **1,591,282 (16.69%)** | 1,640,292 (16.86%) | 3,231,574 (16.78%) | 1,176,764 (17.34%) |
| — S1a `> 16 B` (% of `> 16 B` dups) | 156,981 (12.79%) | 153,200 (12.96%) | 310,181 (12.88%) | 134,758 (13.49%) |
| — S1a cascade: `len=2` / `len>=3` | 37.74% / **62.26%** | 37.41% / 62.59% | 37.58% / 62.42% | 36.83% / 63.17% |
| — S1a step kind: top / eq / bot | 75.20% / 22.37% / 2.44% | 76.14% / 21.43% / 2.44% | 75.67% / 21.89% / 2.44% | 75.74% / 21.91% / 2.35% |
| **S1b** (cross-streak bot-adj) | **1,309,674 (18.14% dups)** | 1,291,542 (17.66%) | 2,601,216 (17.90%) | 955,212 (18.28%) |
| **S2** (bot-wins top-adjacent) | **0 (0.00%)** | 0 (0.00%) | 0 (0.00%) | 0 (0.00%) |
| **S3a** (non-local same-pair) | **4,162,835 (57.65% dups)** | 4,229,084 (57.82%) | 8,391,919 (57.74%) | 2,958,739 (56.62%) |
| **S3b** (diff-factor collision) | **0** | 0 | 0 | 0 |
| Arena bytes: base → S1a → full | 48.29 → 41.41 (**−14.25%**) → 24.44 MB | 49.61 → 42.43 (−14.48%) → 24.88 MB | 97.90 → 83.84 (−14.37%) → 49.32 MB | 34.48 → 29.37 (−14.82%) → 17.56 MB |
| Top-wins streak cont. steps | 3,054,629 (22.37% cells) | 3,098,173 (22.48%) | 6,152,802 (22.42%) | 2,261,582 (22.80%) |

**Key structural finding — the W16 child-visibility gap (directly constrains T91):**
On held-out Wikidata, `> 16 B` unmarked rules contain `1,227,001` canonical duplicates (`29.80%` of `4,117,063` unmarked `> 16 B` rules).
- Keying `> 16 B` rules by raw `(aw, bw)` descriptors alone (without interning `<= 16 B` arena children) catches only **`3,112 / 1,227,001` = `0.25%`** of `> 16 B` duplicates (`0.21%` across all 233 blocks)!
- Even zero-hash `S1a` alone catches `156,981` (`12.79%`) — **50.4× more** than raw `(aw, bw)` hashing — and `S1aArenaOnly` + raw `(aw, bw)` catches `121,585` (`9.91%`).
- **Implication:** Any full canonical rule-interning scheme in W16 Cells (T91) **cannot** probe only the `30%` of cells that are `> 16 B` rules; it must canonicalise the `70%` `<= 16 B` inline cells too, multiplying the hash-probe count by **3.3×** (all 27.4M cells instead of 8.2M rules).

### 4. Equal-Word Future-Join Replay Anatomy & Local Invariants (E2)

| Replay / Invariant Metric | Held-out (116 blks) | All 233 blks |
|---|---:|---:|
| Duplicate created bands (`>= 1` join) | 7,220,772 | 14,534,890 |
| — Transcript length `== 1` (dies on 1st join) | **6,773,022 (93.80%)** | 13,647,178 (93.89%) |
| — Transcript length `== 2` | 227,543 (3.15%) | 457,708 (3.15%) |
| — Transcript length `>= 3` | 220,207 (3.05%) | 430,004 (2.96%) |
| Any-earlier-band exact set-match (all lengths) | 3,083,208 (42.70%) | 6,317,008 (43.46%) |
| — of which **multi-step (`len >= 2`)** | **30,647 (0.42% of dup bands; 6.84% of `len >= 2`)** | 68,009 (0.47%; 7.66%) |
| — of which `len >= 3` | 4,555 (0.06% of dup bands; 2.07% of `len >= 3`) | 8,937 (0.06%; 2.08%) |
| Determinism by `canon_id` alone (unique transcript) | 456,498 / 8,126,658 bands (**5.62%**) | 862,545 / 16,297,512 (5.29%) |
| Determinism by `(canon_id, birth_width)` | 1,394,073 / 7,189,926 bands (**19.39%**) | 2,788,297 / 14,528,534 (19.19%) |
| — of which **deterministic AND multi-step (`len >= 2`)** | **8,200 / 7,189,926 (0.11%)** | 16,937 / 14,528,534 (0.12%) |
| Local invariant collisions on 2,890,062 distinct `> 16 B` words: | | |
| — `(len, width)` colliding words | **2,861,192 (99.00%)** (384,981 buckets) | 5,698,026 (98.94%) |
| — `(len, la, lb)` colliding words | **2,525,100 (87.37%)** (564,338 buckets) | 5,066,716 (87.97%) |
| — `(len, first_byte, last_byte)` colliding words | **2,431,688 (84.14%)** (712,332 buckets) | 4,895,256 (85.00%) |

Why the raw set-match rate (`42.70%`) is an illusion for replay: **93.80%** of duplicate bands die in a single join, where a "match" merely means some earlier band of the same common word met the same common partner for 1 step. Multi-step duplicate bands (`len >= 2`) are only **6.20%** of duplicate bands, only **0.42%** match *any* earlier equal-word band's full transcript, and only **0.11%** are deterministically predictable from `(canon_id, birth_width)` at birth — and by Proposition 2, none of them can skip top-slot rewiring without corrupting `pi_m`.

### 5. Standalone Indicative Container Timing (NOT workstation pricing)

Pure safe Rust harness (`checker/src/main.rs::run_bench`, 7 alternating rounds across all 233 Wikidata blocks, 2-vCPU cloud container, `data/indicative_bench.txt`; byte-exact through unchanged `write_owned`):

| Arm | `induce` median (ms) | Δ vs A | `slots + induce + write_owned` (ms) | Δ vs A |
|---|---:|---:|---:|---:|
| `A_baseline` | 4,836.55 | +0.00% | 6,859.51 | +0.00% |
| `B_s1a_arena` (`bw == prev_bw`, `<= 16 B` only) | 4,607.65 | −4.73% | 6,680.90 | −2.60% |
| `C_defer_streak` (defer `ts+4` & `bb[fb].prev`) | 4,847.96 | +0.24% | 6,943.19 | +1.22% |
| `D_s1a_plus_defer` | 4,494.64 | −7.07% | 6,551.62 | −4.49% |

*Caveat:* Safe Rust's `Vec::resize` + `copy_within` is heavier than `src/cells.rs`'s two unaligned 16-byte stores, so `B_s1a_arena`'s percentage saving here overstates the wall saving in `src/cells.rs` (where `cells-step-counters` will measure whether the induction is memory-latency-bound or instruction-bound). The exact operation saving is invariant: `S1aArenaOnly` eliminates **3,231,574 `copy16` pairs** (`16.78%` of `<= 16 B` cells) and **14.07 MB of arena writes** (`14.37%`) across the 233 blocks for one register compare and zero hash table, with 100% compatibility with unchanged `write_owned`.

### 6. Frozen Verdicts

- **H1 (Merging equal-word bands / replaying future joins): `OBSTRUCTION`.** Proved geometrically by Proposition 2 (non-adjacent top intervals carry distinct displacements `delta_1 != delta_2`, so merging corrupts `pi_m` and top-slot rewiring cannot be skipped) and empirically closed on held-out Wikidata: 93.80% of duplicate bands die in 1 step, only 0.42% are multi-step exact set-matches, and only 0.11% are deterministic multi-step `(word, width)` bands.
- **H2 (Zero-hash S1a construction avoidance & free Cells invariants): `SCOPED`.** Under the frozen rule (`BRIDGE` requires `>= 30%` of all duplicates or `>= 25%` of `<= 16 B` materialisations), held-out `S1a` reaches **24.21%** of all duplicates (`25.10%` Cells-admitted) and **16.69%** of `<= 16 B` materialisations (`17.34%` Cells-admitted), removing `14.25%` of arena bytes at zero hash cost and 100% unchanged `write_owned` compatibility. No separate production claim is opened here; the result bounds what is free (`24.2%` of duplicates via `bw == prev_bw`) against what requires a global hash table (`75.8%`: `18.1%` `S1b` + `57.7%` `S3a`), and exposes the **W16 child-visibility gap** (`0.25%` vs `100%`) and **`write_owned` incompatibility** (`233/233` blocks corrupted on `> 16 B` sharing) that directly govern T91.

### 7. What this changes in the programme's picture

1. **Equal-word band replay is closed** as a Cells construction-avoidance mechanism (both geometrically by distinct displacements and empirically by 93.8% 1-step lifetimes and 0.11% deterministic multi-step rate).
2. **T91's true construction cost is 3.3× larger than a `> 16 B`-only estimate** unless it accepts catching only `0.25%` of `> 16 B` rule duplicates (or `9.91%` with S1a arena dedup), and any `> 16 B` rule sharing requires replacing `write_owned`'s `w == later` + in-place `tail > j` assumption.
3. **The exact free invariant ceiling in W16 Cells is now quantified:** no local numeric register tuple avoids 84–99% false positives; only `A == prev_A && bw == prev_bw` (`S1a`) is exact and zero-hash, capturing 24.2% of all duplicates (62.3% via multi-round cascades) and 16.7% of `<= 16 B` arena writes with unchanged `write_owned`.
