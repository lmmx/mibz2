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
