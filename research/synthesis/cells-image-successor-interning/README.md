# Image-Successor Zero-Hash Live-Twin Interning and Sharing-Aware One-Scan Writing in W16 Cells

Investigation: `grothendieckian-synthesis--cells-image-successor-interning`
Mechanism: `cells-image-successor-live-twin-interning`
Programme: `grothendieckian-synthesis`
Branch / checkpoint: `research/cells-image-successor-interning`
Status: **Complete — frozen verdict: `SCOPED`** (pre-data protocol §1–§7 frozen at `601cdcfd`)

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

---

## 8. Proofs of Propositions 1 and 2 (Standing: **Proved** + **Checked**)

*Frozen pre-data protocol pin:* `601cdcfd` (§1–§7 above, untouched). Every statement below carries its standing (`Proved`, `Checked`, `Measured`).

### Proposition 1 (Marked-split refinement of the image-successor live-twin theorem) — **Proved** & **Checked**

**Statement.** In production W16 `Cells` (where `slots()` cuts the run containing primary row `p` into up to three letters: prefix before `p`, single row `p` bearing `MARK`, suffix after `p`), at every induction step with prefix `[0, m)`:

1. All live letters (marked or unmarked) carrying the same byte word `w` form one contiguous interval in the bottom (image) order.
2. When a step lowers the active endpoint from `m` to `m'` and creates a new unmarked cell `C` with word `w = u · v`, `C`'s bottom interval lies strictly to the left of every pre-existing live letter carrying `w`.
3. Because `p` is a single row of width `1`, at most one live letter in the entire induction bears `MARK`. Consequently, if any pre-existing live unmarked twin of `C` exists, it is either `s1 = succ(C)` (if `s1` is unmarked) or `s2 = succ(s1)` (if `s1` bears `MARK`, skipping the unique marked letter in `O(1)`).

**Proof.**
1. Splitting a single BWT run into adjacent sub-intervals preserves the invariant `rotation(y) = w_α · rotation(x)` for every `x ∈ I_α` and `y = LF_m(x) ∈ J_α` (with `rank(x) < m` and all intermediate excursion rows having `rank >= m`). By the contiguity proof of `2026-11-15-equal-words.md` §1 (which depends only on `rank(x) < m <= rank(interior)` and lexicographic suffix order, not on run maximality), any live letter `β` with `w_β != w` has `J_β` wholly before (if `w_β < w` or `w_β` is a proper prefix of `w`) or wholly after (if `w < w_β` or `w` is a proper prefix of `w_β`) every `J_α` with `w_α = w`. Thus equal-word live letters remain a single contiguous block in bottom order even after the primary-row split.
2. By the midpoint inequality (`0212-chatgpt.md` §1): for any `y ∈ J_C` (newly born `w = u · v`), stripping prefix `u` lands on the midpoint row just removed, whose rank lies in `[m', m)`. For any `y' ∈ J_D` of a pre-existing live letter `D` with `w_D = w`, stripping `u` lands on a strictly internal excursion row of `D`, whose rank is `>= m`. Since stripping a common prefix preserves lexicographic order, `y < y'`, so `J_C` sits strictly to the left of `J_D` inside the contiguous `w`-block.
3. Because `MARK` originates on the unique width-1 letter `{p}` and each cut involving a marked letter produces exactly one marked cell (`ra == 1` or `rb == 1`), there is at most one live `MARK`-bearing letter at any step. If `C` has any pre-existing live unmarked twin `D`, then `J_C` is the leftmost interval of the `w`-block and `J_D` lies immediately to its right unless the unique `MARK`-bearing letter also carries `w` and sits between them—in which case `s1 = succ(C)` is `MARK`-bearing and `s2 = succ(s1)` is `D`. ∎

**Checked:** Exhaustively on 8,030 primitive binary blocks (`2 <= n <= 12`, every `p`), 3,222 primitive ternary blocks (`2 <= n <= 7`, every `p`), 1,000 random + 4 long witness blocks, and all 431 Wikidata blocks (198 small + 233 standard). `MARK`-skip recovery triggered **630 times** on binary, **16 times** on ternary, **33 times** on random, and **102 times** on the 233 standard Wikidata blocks (56 held-out, 46 train), with **0 mismatches** across all arms.

### Proposition 2 (Exactness, in-place buffer bound, and command shift of `write_owned_shared`) — **Proved** & **Checked**

**Statement.** For any reachable full-period binary W16 DAG (`p == n`, root at rule `nr - 1`, children strictly lower-indexed than parents, unmarked rules never wrapping across `p`):

1. Replacing `w == later` with `pos[ci] != NIL` in `owned_scan` maintains `commands = scanned + 1 - frontier - arena_slots` after every rule `j` (`scanned = nr - j`, `frontier = assigned - scanned`).
2. For every `j > 0`, reachability implies `frontier >= 1`, so `commands <= scanned` and `tail = nr - commands >= j`; at `j == 0`, rule `0` has two arena children (`arena_slots += 2`, 0 commands queued), so `tail >= 0`. Therefore `tail > j` holds before every push and no unread rule `0..j` is ever overwritten (zero extra command-buffer allocation).
3. Executing `owned_copies` in increasing parent order (`tail..nr`) fills every rule `r`'s owned slice `out[pos[r]..pos[r]+len[r]]` before any command copies from it, with strictly disjoint `src` and `dst` intervals.
4. Eliminating duplicate unmarked `> 16 B` rule definitions shifts the deferred copy command count by exactly `Delta_cmd = D_0 - D_2`, where `D_d` is the count of eliminated `> 16 B` rule definitions having `d ∈ {0, 1, 2}` long (`> 16 B`) children.

**Proof.**
1. Each of the `scanned` visited rules has 2 child slots (`2 * scanned` slots total). Each slot is either an arena write (`arena_slots`), a first-seen rule assignment (`assigned - 1`, excluding the root pre-assigned before the loop), or a queued copy command (`commands`). Hence `2 * scanned = arena_slots + (assigned - 1) + commands`, giving `commands = scanned + 1 - (assigned - scanned) - arena_slots = scanned + 1 - frontier - arena_slots`.
2. Since every rule `0..j-1` is reachable from `j..nr-1` and children have strictly smaller indices than parents, for any `j > 0` at least one rule in `0..j-1` has already been assigned a position (`frontier >= 1`), so `commands <= scanned` and `tail = nr - commands >= j`. Because rule `j` is read into registers at the start of iteration `j`, pushing up to two commands from rule `j` writes only into `tail >= j`, never overwriting `0..j-1`. At `j == 0`, both children must be arena words (no rule `< 0` exists), so 0 commands are pushed at `j == 0`.
3. By strong induction on rule index `k = 0..nr-1`: after all commands queued by parents `<= k` have run, every rule `r <= k` has its complete expansion in `out[pos[r]..pos[r]+len[r]]`. Base case `r = 0`: both children are arena words written during the scan. Inductive step for `r`: arena children were written during the scan; owned rule children `x < r` sit inside `pos[r]`'s slice and are complete by induction after commands `<= x < r`; shared rule children `x < r` already had `pos[x]` filled by induction before parent `r`'s command copies `out[pos[x]..pos[x]+len[x]]` into `pos[r]`'s slice. Distinct rule occurrences partition the unmarked output intervals, so `src` and `dst` are strictly disjoint.
4. In any full-period reachable binary DAG with `G` rules and `A` arena child dispatches across all rules, the identity at `j = 0` (`scanned = G`, `frontier = 0`) gives `commands = G + 1 - A`. Eliminating one duplicate rule with `d ∈ {0, 1, 2}` long children (hence `2 - d` arena children) reduces `G` by `1` and reduces `A` by `2 - d`, changing `commands = G + 1 - A` by `-1 - (-(2 - d)) = 1 - d`, which is `+1` for `d = 0`, `0` for `d = 1`, and `-1` for `d = 2`. Summing over all eliminated definitions gives `Delta_cmd = D_0 - D_2`. ∎

**Checked:** Asserted on every step of 3,000 random reachable binary DAGs (214 double-command parents), all 12,256 E0 blocks, and all 233/233 full-period standard Wikidata blocks (`Delta_cmd == D_0 - D_2` exact on 233/233 blocks, 0 mismatches, 0 overlapping copies).

---

## 9. E0 and E1 Results (All 431 Wikidata Blocks; 233 Standard Blocks `n >= 65,536`)

- **Corpus pin:** `wikidata.bz2`, `11,854,933` compressed bytes, `209,700,196` decoded bytes, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
- **Parity:** All 198 small blocks (`n < 65,536`) and all 233 standard blocks (`n >= 65,536`, `209,697,662` rows, all 233 full-period) reproduce `mibz2`'s `TVector` walk byte-for-byte across all 7 arms (**0 mismatches**). `ctrl` executes **27,439,756** Cells steps across the 233 blocks, matching `research/synthesis/cells-step-counters/` (`27,439,756`) to the single step.

### Held-out 116 Wikidata blocks (`104,398,791` rows, `13,600,499` cells, `7,521,120` letters)

Source: `data/summary.tsv` (SHA-256 `c13d7992…`) and `data/blocks.csv` (SHA-256 `231aaab9…`).

| Arm | `<=16B` dedup (recall vs `hash_full`) | `>16B` dedup (recall vs `hash_full`) | Within-streak / Cross-phase | `MARK` skips | Arena MB | Rules emitted | Word store MB (vs `ctrl`) | Writer arena disp | Writer cmds (`Delta_cmd`) | Output copy MB (mean B/cmd) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl` | 0 | 0 | 0 / 0 | 0 | 48.50 | 4,045,385 | 113.23 (`1.000x`) | 2,784,626 | 1,260,875 (`0`) | 80.67 (`64.0`) |
| `is_short` | 5,995,998 (`99.82%`) | 0 | 2,340,420 / 3,655,578 | 56 | 24.54 | 4,045,385 | 89.27 (`0.788x`) | 2,784,626 | 1,260,875 (`0`) | 80.67 (`64.0`) |
| `is_full_ptr` | 5,995,998 (`99.82%`) | **1,187,915 (`99.9993%`)** | 3,033,269 / 4,150,644 | 56 | 24.54 | **2,857,470** | **70.26 (`0.620x`)** | **1,842,741** | **1,014,845 (`-246,030`)** | 88.24 (`87.0`) |
| `is_full_exact` | 5,995,998 (`99.82%`) | **1,187,915 (`99.9993%`)** | 3,033,269 / 4,150,644 | 56 | 24.54 | **2,857,470** | **70.26 (`0.620x`)** | **1,842,741** | **1,014,845 (`-246,030`)** | 88.24 (`87.0`) |
| `is_full_opt` (R1) | 5,995,998 (`99.82%`) | **1,187,915 (`99.9993%`)** | 3,033,269 / 4,150,644 | 56 | 24.54 | **2,857,470** | **70.26 (`0.620x`)** | **1,842,741** | **1,014,845 (`-246,030`)** | 88.24 (`87.0`) |
| `is_streak_shared` (R2) | 1,600,002 (`26.64%`) | 154,620 (`13.02%`) | 1,754,622 / 0 | 0 | 41.55 | 3,890,765 | 103.80 (`0.917x`) | 2,630,866 | 1,260,015 (`-860`) | 81.89 (`65.0`) |
| `hash_full` | 6,006,714 (`100.0%`) | 1,187,923 (`100.0%`) | — | 0 | 24.51 | 2,857,462 | 70.23 (`0.620x`) | 1,842,726 | 1,014,852 (`-246,023`) | 88.24 (`87.0`) |

### Four structural findings from the 233-block census

1. **Zero-hash pointer-only recall is `99.9993%` (`long_byte_fb == 0` across all 233 blocks).** Deduplicating `<= 16 B` arena births via `succ(bs)` canonicalises `99.82%` of short duplicates (`12,104,504 / 12,126,015` across all 233 blocks). Not a single one of the remaining `21,511` dead-twin short words ever became a child of a live long twin: `is_full_ptr` (pure pointer equality `aw == s_aw && bw == s_bw`) matches `is_full_exact` to the exact rule on all 233 blocks, missing only **8 of 1,187,923** long duplicates on held-out 116 (**19 of 2,408,875 = `99.9992%`** across all 233 blocks).
2. **Real Wikidata flips the sign of `Delta_cmd = D_0 - D_2` relative to the 200 kB JSON proxy.** On the 200 kB proxy (`0212-chatgpt.md` §3), `D_0 = 2,257 > D_2 = 779` raised deferred commands by `+52.9%` (`2,796 -> 4,274`). On real 900 kB held-out Wikidata blocks, deep shared subtrees dominate: `elim_d0 = 210,711`, `elim_d1 = 520,463`, **`elim_d2 = 456,741`**, so `Delta_cmd = -246,030` (**-19.51% fewer deferred copy commands**, `-21.94%` on eager-admitted held-out). Every single writer work count improves simultaneously: rules scanned `-29.4%`, arena dispatches `-33.8%`, deferred commands `-19.5%`, mean copy length `+35.9%` (`64.0 B -> 87.0 B`).
3. **Cross-phase canonicalisation unlocks within-streak pointer equality.** Under `is_full_opt`, `3,033,269` hits (`692,849` long = `58.3%` of long dedup) occur during top-wins streaks. Removing cross-phase `succ` (`is_streak_shared`) collapses within-streak long hits from `692,849` to **`154,620` (`13.0%`)** because bottom-adjacent equal-word bands born in different earlier phases carry distinct physical handles unless cross-phase `succ` canonicalised them at birth.
4. **Admitted subsets agree:** On `heldout_eager` (99 blocks, `89.10 M` rows), `is_full_ptr`/`is_full_opt` cuts word-store bytes by **`-38.65%`** (`87.82 MB -> 53.88 MB`), rules by **`-31.15%`**, arena dispatches by **`-35.78%`**, and writer commands by **`-21.94%`**. On `heldout_lazy` (114 blocks, `102.60 M` rows): word-store **`-38.23%`**, rules **`-29.76%`**, arena dispatches **`-34.24%`**, commands **`-19.94%`**.

---

## 10. E2 Results: Callgrind (`Ir`/`D1`/`DL`/`Bcm`) and Container Timing (Including Rescue Arms R1 & R2)

### Callgrind `--cache-sim=yes --branch-sim=yes` on 29 held-out blocks (`26,099,568` rows, odd indices `1, 9, 17, ..., 225`)

Isolated to `callgrind_target` (`slots + induce + write`, steady-state pre-sized buffers, `COUNT = false`). Source: `data/callgrind_29.tsv` (SHA-256 `c722028c…`).

| Arm | Construct `Ir` | Writer `Ir` | **Total `Ir` (vs `ctrl`)** | Total `D1mr + D1mw` (vs `ctrl`) | Total `DLmr + DLmw` (vs `ctrl`) | Total `Bcm` (vs `ctrl`) |
|---|---:|---:|---:|---:|---:|---:|
| `ctrl` | 543.75 M | 87.30 M | **631.05 M (`1.000×`)** | 10.16 M (`1.000×`) | 193.65k (`1.000×`) | 2.65 M (`1.000×`) |
| `is_streak_shared` (R2) | 561.14 M (`1.032×`) | 79.26 M (`0.908×`) | **640.41 M (`1.015×`)** | **10.03 M (`0.987×`)** | **192.83k (`0.996×`)** | 2.91 M (`1.099×`) |
| `is_full_opt` (R1) | 661.71 M (`1.217×`) | **59.71 M (`0.684×`)** | **721.42 M (`1.143×`)** | 11.03 M (`1.085×`) | 251.35k (`1.298×`) | 3.37 M (`1.272×`) |
| `is_short` | 667.24 M (`1.227×`) | 86.92 M (`0.996×`) | **754.16 M (`1.195×`)** | 11.29 M (`1.111×`) | 190.69k (`0.985×`) | 3.73 M (`1.409×`) |
| `is_full_ptr` | 707.88 M (`1.302×`) | **59.71 M (`0.684×`)** | **767.59 M (`1.216×`)** | 11.19 M (`1.101×`) | **176.63k (`0.912×`)** | 3.56 M (`1.344×`) |
| `is_full_exact` | 731.12 M (`1.345×`) | **59.71 M (`0.684×`)** | **790.83 M (`1.253×`)** | 11.22 M (`1.105×`) | **176.63k (`0.912×`)** | 3.53 M (`1.332×`) |
| `hash_full` | 927.59 M (`1.706×`) | 60.79 M (`0.696×`) | **988.38 M (`1.566×`)** | 18.01 M (`1.772×`) | 3,824.38k (`19.749×`) | 4.33 M (`1.637×`) |

### Container indicative timing (5 paired interleaved rounds, rotating arm order)

Explicitly container-indicative (shared Linux x86-64 devbox, not i9 workstation pricing). Source: `data/bench_heldout.tsv` (`bdecd90e…`) and `data/bench_heldout_eager.tsv` (`bfd4a707…`).

| Arm | Held-out 116: Construct med (IQR) | Writer med (IQR) | **Total med (IQR)** | Ratio vs `ctrl` | Eager 99: Total med (ratio) |
|---|---:|---:|---:|---:|---:|
| `ctrl` | 397.3 ms (17.7) | 68.1 ms (3.2) | **467.5 ms (18.8)** | `1.000×` | 345.8 ms (`1.000×`) |
| `is_streak_shared` (R2) | 414.6 ms (7.1) | 68.6 ms (0.9) | **483.2 ms (10.2)** | `1.034×` | 364.6 ms (`1.055×`) |
| `is_short` | 514.9 ms (3.5) | 71.8 ms (1.0) | **585.7 ms (3.6)** | `1.253×` | 423.9 ms (`1.226×`) |
| `is_full_opt` (R1) | 536.2 ms (15.6) | **60.2 ms (1.9)** | **595.1 ms (17.4)** | `1.273×` | 448.5 ms (`1.297×`) |
| `is_full_exact` | 538.3 ms (11.8) | **60.0 ms (1.0)** | **598.3 ms (12.8)** | `1.280×` | 451.2 ms (`1.305×`) |
| `is_full_ptr` | 557.5 ms (41.9) | **60.1 ms (3.3)** | **617.6 ms (45.3)** | `1.321×` | 466.1 ms (`1.348×`) |
| `hash_full` | 1,868.8 ms (4.0) | 76.1 ms (0.4) | **1,944.5 ms (4.1)** | `4.159×` | 1,376.8 ms (`3.982×`) |

### Why Rescue R1 and R2 settle the cost anatomy

1. **The writer budget is structurally tiny (`13.8%` of total `ctrl` `Ir`).** `write_owned_shared` delivers almost every conceivable win: `-31.6%` writer `Ir` (`87.30 M -> 59.71 M`), `-22.7%` writer `D1` misses, and `-99.97%` writer `DL` misses (`14,065 -> 4`), cutting container writer time by `-11.7%` (`68.1 ms -> 60.1 ms`). Yet `-27.59 M` saved writer `Ir` is only **4.37% of total `ctrl` `Ir` (`631.05 M`)**.
2. **Cross-phase `succ` dominates the construction penalty (`4.3×` the writer saving even after R1).** Rescue R1 (`is_full_opt`: 16-byte aligned `BotSlot16` caching `len | MARK?` + zero-memory top-wins streak fast path) cut construction overhead by `-28.1%` (`+164.1 M -> +118.0 M Ir`) and `D1mr` by `-0.70 M` while keeping `99.9993%` recall—yet still added `+118.0 M` construction `Ir` (`4.28×` the `-27.6 M` writer saving) and raised `DLmw` via the 16-byte `BotSlot16` footprint.
3. **Ablating `succ` (`is_streak_shared`, R2) isolates the exact floor.** Removing the doubly-linked `succ` list completely brings construction overhead down to `+17.4 M Ir` (`+3.2%`), cuts construction `Dr` (`-11.5%`) and `Dw` (`-4.5%`), and lowers total `D1` (`0.987×`) and `DL` (`0.996×`) misses—yet even a single register compare `bw == prev_bw` adds `+0.26 M` branch mispredictions and nets `+9.4 M Ir` (`1.015×`) and `1.034×` container time because removing cross-phase `succ` drops long-rule recall from `99.999%` to `13.0%` (`-8.0 M` writer `Ir` saved).
4. **Zero-hash `succ` crushes hash-table interning (`hash_full`) on every resource axis.** Compared to `hash_full`, `is_full_opt` achieves `99.9993%` long-rule recall with **`-27.0%` fewer `Ir`**, **`-38.8%` fewer `D1` misses**, **`15.2×` fewer `DL` misses** (`21.6×` fewer in 12-byte `is_full_ptr`), and **`3.27×` faster container time** (`595 ms` vs `1,945 ms`). Notably, `hash_full`'s hash tables also evict the arena and rules from L3 before writing starts (`40,517` writer `DL` misses vs `4` for `is_full_ptr`, turning a `-8 ms` writer win into a `+8 ms` writer regression!).

---

## 11. Frozen Verdict and What Changed in the Programme's Picture

- **Frozen verdict (per §6): `SCOPED`.**
  - **BRIDGE not met:** No zero-hash arm met `total Ir <= 0.98 * ctrl` or (`DL <= 0.90 * ctrl` and `Ir <= 1.02 * ctrl`). Best combined `Ir` is `1.015×` (`is_streak_shared`, `DL = 0.996×`); best `DL` is `0.912×` (`is_full_ptr`, `Ir = 1.216×`); best full-recall `Ir` is `1.143×` (`is_full_opt`).
  - **SCOPED clause 1 met decisively:** Zero-hash image-successor interning (`is_full_opt` / `is_full_ptr`) beats `hash_full` by `-27.0%` / `-22.3%` on combined `Ir`, `15.2×` / `21.6×` on `DL` misses, and `3.15–3.27×` on container time while recovering **`99.9993%` (`1,187,915 / 1,187,923`, bar `>= 98%`)** of global canonical `> 16 B` duplicates on held-out Wikidata.
  - **No `idea` claim opened for production `Cells`:** Single-core `Ir` (`1.143×–1.216×`) rules out a single-thread speedup against `ctrl`; the only remaining hypothetical upside is multi-thread L3/DRAM contention relief from `-38.0%` word-store bytes and `-8.8%` `DL` misses (`is_full_ptr`), which does not justify a workstation run while construction (`86.2%` of Cells `Ir`) remains unreduced by interning.

**What changed in `grothendieckian-synthesis`'s picture:**
1. **Closed the hash-vs-invariant question (01:26Z Q2) on real Wikidata:** Bottom-order image-successor `succ` (with 1-hop `MARK`-skip, Proposition 1) replaces a hash table for canonical W16 interning at `99.9993%` long-rule recall (`0` byte-fallback hits) and `15–22×` fewer LL misses than hash-consing.
2. **Reversed the 200 kB proxy's `write_owned_shared` command-count sign:** On real 900 kB Wikidata blocks, `D_2 > 2 D_0` so sharing cuts writer commands by `-19.5%` (not `+52.9%`) and cuts writer `Ir` by `-31.6%` (`0.684×`) with zero extra buffer allocation (Proposition 2).
3. **Quantified the single-core interning wall for W16 `Cells`:** Because `write_owned` is already only `13.8%` of `Cells` `Ir`, even a `-31.6%` writer win saves only `4.4%` of total `Cells` `Ir`—less than a quarter of the `+21.7%` construction cost of maintaining and querying `succ` (`is_full_opt`), and overwhelmed `14×` by hash-consing (`+70.6%` construction `Ir`, `19.7×` `DL` misses, plus L3 eviction of the writer's own rules). Birth-time interning in W16 `Cells` cannot pay back its construction cost through emission savings alone; construction savings must come from reducing elementary cuts or relinking/memory traffic themselves, not from deduplicating rule storage after the cut.

---

## 12. Reproduce

```bash
# 1. Exhaustive E0 checks (binary n<=12, ternary n<=7, 1000 random + 4 long witnesses, 3000 DAGs)
cd research/synthesis/cells-image-successor-interning/harness
cargo test --release -- --nocapture
cargo clippy --all-targets -- -D warnings

# 2. Full 431-block / 233-block Wikidata parity and census (requires pinned wikidata.bz2, SHA-256 82f65ace...)
cargo build --release
target/release/cells-image-successor-interning census /path/to/wikidata.bz2 ../data

# 3. 5-round paired interleaved container timing
target/release/cells-image-successor-interning bench /path/to/wikidata.bz2 5 heldout
target/release/cells-image-successor-interning bench /path/to/wikidata.bz2 5 heldout_eager

# 4. Callgrind cache+branch attribution on the 29-block deterministic held-out slice
for arm in ctrl is_short is_full_ptr is_full_exact is_full_opt is_streak_shared hash_full; do
  valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes \
    --toggle-collect='*callgrind_target*' \
    --callgrind-out-file="/tmp/cg_${arm}.out" \
    target/release/cells-image-successor-interning callgrind /path/to/wikidata.bz2 "$arm"
done
```
