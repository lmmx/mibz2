# Image-Successor Zero-Hash Live-Twin Interning and Sharing-Aware One-Scan Writing in W16 Cells

Investigation: `grothendieckian-synthesis--cells-image-successor-interning`
Mechanism: `cells-image-successor-live-twin-interning`
Programme: `grothendieckian-synthesis`
Branch / checkpoint: `research/cells-image-successor-interning`
Status: **Frozen pre-data protocol** (no measurements recorded yet)

---

## 1. Question

In production W16 `Cells` right-end induction (including `slots()`'s primary-row split and `MARK` bit), can maintaining the bottom-order image successor (`succ`) perform **$O(1)$ zero-hash live-twin interning** across both within-phase and cross-phase births (`<= 16 B` arena words and `> 16 B` rules), paired with an **exact in-place sharing-aware one-scan writer (`write_owned_shared`)**?

Specifically, this investigation settles four linked questions:

1. **Marked-split refinement of the image-successor theorem (Proposition 1).** Does the left-of-live-twin property hold for all unmarked W16 births under production `slots()`'s primary-row split? In particular, when the single `MARK`-bearing letter separates two unmarked twins in bottom order, does skipping at most one `MARK`-bearing successor restore exact live-twin adjacency?
2. **W16 short-handle canonicalisation and zero-hash recall on real Wikidata.** On 200 kB proxies, ChatGPT (02:12Z §3) showed that keying `> 16 B` rules by uncanonicalised physical `(aw, bw)` recovered `0 / 5,158` long duplicates, whereas verifying short children at the single image successor recovered `5,137 / 5,158` (`99.59%`). If `<= 16 B` arena births are themselves deduplicated against `succ(bs)` (giving live short twins identical physical arena offsets with zero hash table), what fraction of global canonical `> 16 B` duplicates is recovered on all **233 real Wikidata blocks** by (a) pure pointer comparison `aw == s_aw && bw == s_bw` (`is_full_ptr`), and (b) short-content-verified comparison `eq_word(aw, s_aw) && eq_word(bw, s_bw)` (`is_full_exact`), versus the global hash-consing oracle (`hash_full`)?
3. **Exact in-place sharing-aware one-scan writer (Proposition 2).** Replacing `w == later` with `*pos.add(ci) != NIL` in `owned_scan` (`src/cells_owned.rs`): prove exactness and the in-place command-buffer invariant (`tail >= j`, zero extra buffer allocation, non-overlapping `copy_long`) on arbitrary reachable full-period binary DAGs, and measure the exact command-count shift `Delta_cmd = D_0 - D_2` (eliminated long rules with 0 vs 2 long children), arena-dispatch reduction, and output-sourced byte shift on all 233 Wikidata blocks.
4. **Full paid construction + writer cost (zero-hash `succ` vs unmodified W16 `Cells` vs hash-consing).** In a matched `#![forbid(unsafe_code)]` Rust standalone crate (zero edits to `src/`, `bench/`, or root `Cargo.toml`), measure exact operation counts, Callgrind `Ir`/`D1`/`DL` counts split by construction vs writer, and indicative container wall/CPU times across five matched arms (`ctrl`, `is_short`, `is_full_ptr`, `is_full_exact`, `hash_full`).

---

## 2. Prior art and material drawn on (exact pins at `5a0146ee89a5`)

- `docs/journal/monodromy/2026-11-15-equal-words.md` (`5a0146ee89a5`): proved bottom-order contiguity of equal-word bands on unsplit, unbundled right-end induction and measured `99.852%` duplicate recall (`42.3%` step-before + `57.6%` bottom-successor), `38.1%` word-store bytes saved, and `29.5%` long rules saved on 233 Wikidata blocks; explicitly left Cells implementation as `Conj, not built`.
- `docs/journal/monodromy/2026-11-15-memory-lever.md` (`5a0146ee89a5`, §209–231): eager previous-pair register test raised induction from `115.5` to `163.2` Ir/letter (`+41%`) for `8.7%` word storage saved.
- `docs/journal/2026-12-08-exchange/0126-claude.md` (`5a0146ee89a5`): Q2 asking whether a cheaper exact invariant than a hash table exists in Cells; notes 8-entry lazy ring lost `3.0%` at 8 workers on i9.
- `docs/journal/2026-12-08-exchange/0212-chatgpt.md` (`5a0146ee89a5`, §1 & §3) and `docs/journal/2026-12-08-routing-and-spelling/cells_duplicate_birth_checks/canonical_owner_scan_check.py`: midpoint-inequality proof that new words are born immediately left of live twins, W16 proxy successor recall (`5,137/5,158` JSON, `100%` JSONL/Rust), and sharing-aware owner-scan check (`commands = scanned + 1 - frontier - arena_slots`).
- `src/cells.rs` (`5a0146ee89a5`): production `slots()`, `induce_cells()`, `write_cells()`, W16 `SMALL = 16`, `MARK = 1 << 31`, `SHIFT = 1`.
- `src/cells_owned.rs` (`5a0146ee89a5`): shipped one-scan writer `write_owned`, `owned_scan`, `owned_copies`.
- `bench/wikidata.json` (`5a0146ee89a5`): pinned corpus `wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 233 blocks (117 train = odd/first-half split matching existing census convention: indices `0, 2, ...` vs `1, 3, ...`, documented explicitly before data; specifically we use the repository's standard parity split: **train = even indices `0, 2, ..., 232` (117 blocks), held-out = odd indices `1, 3, ..., 231` (116 blocks)**, and also report the eager-admitted (`10 * recs < n && 64 * recs >= n`) and lazy-admitted (`20 * recs < 3 * n && 64 * recs >= n`) subsets).

**What is new since prior attempts:**
1. Exact theorem and exhaustive verification of the `MARK`-split boundary interaction in production W16 `Cells`.
2. First real-Wikidata (233 blocks) measurement of W16 `<= 16 B` image-successor canonicalisation and whether it closes the short-handle visibility gap for `> 16 B` pointer-only interning without a hash table.
3. First `#![forbid(unsafe_code)]` Rust implementation, exact proof, and 233-block Wikidata verification of `write_owned_shared` (including exact `Delta_cmd = D_0 - D_2` accounting).
4. First matched construction + writer instruction/cache-miss (`Ir`/`D1`/`DL`) and runtime comparison of zero-hash doubly-linked `succ` interning vs unmodified W16 `Cells` vs hash-table interning.

---

## 3. Form of result sought

Type **(b) Bridge** or **(c) Precise Obstruction** (decided by the frozen rule below), plus reusable `#![forbid(unsafe_code)]` exact Rust operations (`induce_cells_succ`, `write_owned_shared`) and exhaustive + 233-block checkers.

---

## 4. Propositions to be proved and verified (stated before data)

- **Proposition 1 (Marked-split image-successor live-twin theorem).** In production W16 `Cells` (after `slots()` splits the primary-row run into up to three letters, one bearing `MARK`), at every step:
  1. All live letters (marked or unmarked) carrying the same exact byte word `w` form one contiguous block in the bottom order.
  2. Every newly born unmarked cell `C` with word `w` is placed strictly to the left of every pre-existing live letter carrying `w` in the bottom order.
  3. Because at most one live letter in the entire induction bears `MARK` (the unique letter containing primary row `p`), if any pre-existing live unmarked twin of `C` exists, it is either `s1 = succ(C)` (if `s1` is unmarked) or `s2 = succ(s1)` (if `s1` bears `MARK`, skipping the unique marked letter in `O(1)`).
- **Proposition 2 (Exactness, in-place buffer bound, and command shift of `write_owned_shared`).** For any reachable full-period binary W16 DAG (`p == n`, root at rule `nr - 1`, unmarked rules never wrapping across `p`, children strictly lower-indexed than parents):
  1. Replacing `w == later` with `pos[ci] != NIL` in `owned_scan` maintains `commands = scanned + 1 - frontier - arena_slots` after every rule `j` (`scanned = nr - j`, `frontier = assigned - scanned`).
  2. For every `j > 0`, reachability implies `frontier >= 1`, hence `commands <= scanned` and `tail = nr - commands >= j`; at `j == 0`, rule `0` has two arena children (`arena_slots` increases by 2, 0 commands queued), so `tail >= 0` and no unread rule record `0..j` is ever overwritten (`tail > j` before every push).
  3. By strong induction on rule index `0..nr`, executing `owned_copies` on `tail..nr` (increasing parent order) fills every rule's owned slice before any command reads it, with strictly disjoint source and destination ranges (`src + len <= dst || dst + len <= src`), producing exact block bytes.
  4. Eliminating duplicate `> 16 B` definitions shifts the deferred command count by exactly `Delta_cmd = D_0 - D_2`, where `D_d` is the count of eliminated `> 16 B` rule definitions having `d in {0, 1, 2}` long (`> 16 B`) children.

---

## 5. Checks

- **E0 (Exhaustive small-case & adversarial checks, 0 mismatches required):**
  - All primitive binary blocks `2 <= n <= 12` (every `p in 0..n`) and all primitive ternary blocks `2 <= n <= 7` (every `p in 0..n`), plus 1,000 seeded random blocks (`n <= 64`, alphabet `2..=16`, seed `0x5EED_C311`):
    1. All five arms (`ctrl`, `is_short`, `is_full_ptr`, `is_full_exact`, `hash_full`) reproduce direct LF BWT inversion byte-for-byte.
    2. Explicit witness test where `MARK` sits between two unmarked live twins in bottom order (verifying `s1` marked -> `s2 = succ(s1)` recovers the twin).
    3. `write_owned_shared` asserts `commands == scanned + 1 - frontier - arena_slots`, `tail >= j`, and disjoint `copy_long` ranges at every step on every full-period block, plus 3,000 random reachable binary DAGs.
    4. Exact identity `cmds_shared - cmds_ctrl == D_0 - D_2` asserted on every full-period block under `is_full_ptr`, `is_full_exact`, and `hash_full`.
- **E1 (Wikidata 233-block parity and census):**
  - Verify `wikidata.bz2` SHA-256 == `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (233 blocks, 209,700,196 decoded bytes; 117 train even indices, 116 held-out odd indices).
  - Verify `ctrl` matches `mibz2`'s `TVector` walk byte-for-byte on all 233 blocks AND matches production `Cells` rule counts and `write_owned` command counts.
  - Verify all 5 arms (`ctrl`, `is_short`, `is_full_ptr`, `is_full_exact`, `hash_full`) match byte-for-byte on all 233 blocks with 0 mismatches, and assert `Delta_cmd == D_0 - D_2` on every full-period block.
  - Report full structural census on held-out 116, train 117, all 233, eager-admitted, and lazy-admitted splits:
    - Total cells, `<= 16 B` arena cells, `> 16 B` rules;
    - Duplicate breakdown: within-streak (`ra > rb` continuation) vs cross-phase `succ` vs `MARK`-skipped `succ` vs dead-twin misses;
    - W16 short-handle canonicalisation gap: `is_full_ptr` vs `is_full_exact` vs `hash_full` recall;
    - Writer metrics: arena dispatches, arena bytes, deferred commands, double-command parents, output-sourced copy bytes, `D_0 / D_1 / D_2`, peak buffer footprint.
- **E2 (Paid instruction, cache-miss, and container timing comparison):**
  - **Callgrind (`valgrind --tool=callgrind --cache-sim=yes`)** on every 4th held-out block (29 blocks: odd indices `1, 9, 17, ..., 225`), reporting exact `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw` separately for construction (`slots + induce`) and writing (`write_owned / write_owned_shared`) across all 5 arms.
  - **Container indicative timing**: 5 paired interleaved rounds (rotating arm order per round) across all 116 held-out blocks (and eager/lazy admitted subsets), reporting median and IQR of construction ms, writer ms, and combined ms per arm (explicitly labelled container-indicative, not workstation pricing).

---

## 6. Frozen decision rule (held-out 116 Wikidata blocks + 29-block Callgrind slice)

- **BRIDGE** if any zero-hash image-successor arm (`is_short`, `is_full_ptr`, or `is_full_exact`) passes E0+E1 with 0 mismatches AND either:
  - reduces combined construction + writer Callgrind `Ir` by `>= 2.0%` against `ctrl` while beating `hash_full` on combined `Ir` and container median time; OR
  - reduces combined Callgrind `DLmr + DLmw` by `>= 10%` against `ctrl` while keeping combined `Ir <= 1.02 * ctrl` and beating `hash_full` on combined `Ir`.
  If BRIDGE, open a concrete `idea` claim for a bounded i9 probe.
- **SCOPED** if zero-hash image-successor fails the BRIDGE bar, yet either:
  - beats `hash_full` on combined `Ir` while recovering `>= 98%` of global canonical `> 16 B` duplicates on held-out Wikidata (establishing zero-hash `succ` as strictly cheaper than hash-consing for canonical interning); OR
  - reduces total word-store bytes (`arena + rules`) by `>= 25%` with combined `Ir` in `[0.98, 1.05] * ctrl`.
- **OBSTRUCTION** if maintaining `succ` + live-twin checks + `write_owned_shared` adds `> 5%` combined Callgrind `Ir` over `ctrl` (exceeding writer savings even without a hash table) while failing to reduce `DLmr + DLmw` by `>= 10%`.

---

## 7. Effort budget

One bounded session on one cloud host (at most 2.5 hours wall time for standalone `#![forbid(unsafe_code)]` Rust crate, exhaustive tests, 233-block Wikidata parity/census, 29-block Callgrind run, 5-round container timing, delta, and PR integration). Zero edits to `src/`, `bench/`, or root `Cargo.toml`. No workstation queue submission in this investigation.
