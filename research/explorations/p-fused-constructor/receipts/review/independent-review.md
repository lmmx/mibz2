# Independent Adversarial Safety, Correctness, Memory & Evidence Review: Z and Y

## Summary Verdicts

- **Z (front-only, `3fec90e8...`)**: **PASS WITH CAVEATS** — Zero memory-safety (B5), UB, or correctness defects found in `dense.rs`, `fast.rs`, `interval_rle.rs`, or `open.rs`. All model, allocation, guard-page, exactness, and MSRV gates clear. Caveats are evidence/test-hygiene items (no in-tree oracle unit test for `scan_long_word_flags`, inherited V6 `maximum_claim_after_shipped_reader` test defect, and unpersisted receipt logs—subsequently persisted in `receipts/{Z,Y}/{boundary,lib-tests,faults,frame-pointers,two-copies}.log`).
- **Y (position-composed, `7887d831...`)**: **PASS WITH CAVEATS** — Zero memory-safety (B5), UB, or correctness defects found in `dense.rs`, `fast.rs`, `open.rs`, or the `b2v9` position path (`retained.rs`, `out_scratch_flat.rs`, `interval_rle.rs`, `outq.rs`). All model, allocation, guard-page, exactness, and MSRV gates clear. Same inherited V6 test defect and attribution/rebasing caveats regarding `b2v9.patch` vs `origin/master`.

Verified that `receipts/review/G-to-Z.diff` and `receipts/review/G-to-Y.diff` match assembled trees line-for-line, tree identities match `{Z,ZA,Y,YA}.pin`, and `ZA`/`YA` differ from `Z`/`Y` solely by `if false &&` in `src/joined/front.rs:125`.

## 1. B5 / Memory Safety: `src/joined/dense.rs` (`cap` + `tighter`) — Z & Y

**Result: SOUND (proven safe against valid and malformed inputs).**

- **Bound (`dense.rs:323-337`)**: `strip_words(max_len) = 3 * min(by_rows, by_batches) + 2` where `by_rows = max_len / 17 + 4 + 512` and `by_batches = NARROW_STRIPS + 4 + 512 + 4 = 22,364` (`NARROW_STRIPS = 21,844` at `dense.rs:43`, `BATCH = 2048` at `dense.rs:56`). `front()` unconditionally reserves `strip_words(max_len)` after `clear()` (`dense.rs:652-654`), and `made_beside()` checks `has_room()` (`dense.rs:340-344, 556`).
- **Max strips emitted per batch = 410 (strictly `<= BATCH / 4 = 512`)**:
  - In `structure()` (`dense.rs:1201-1245`), `far = movemask(strip) & m` only sets a bit at a literal (`s[i] >= 2`) where `w > avg_epu8(min(2, s[i+5]), 29)`. If `s[i+5] >= 2`, `most = 16` (`w >= 17`); if `s[i+5] < 2`, `most = 15` (`w >= 16`). Because `<= 3` run digits produce at most `w = 1 + (2+4+8) = 15`, **every** strip bit in `far` requires `s[i] >= 2` followed by 4 consecutive run digits `s[i+1..=i+4] < 2`. None of `i+1..=i+4` can set a bit in `m`, so strip starts in any batch are strictly `>= 5` symbols apart.
  - On partial/final batches (`dense.rs:713-717`), `st.ends[left..]` is padded with literal `2`s, so no spurious strips are marked at `>= left`.
  - Therefore any single batch of `some <= 2048` symbols emits at most `ceil(2048 / 5) = 410` strips.
- **Primary-row replay (`dense.rs:762-835`)**:
  - Rewinds `sout` all the way back to `from` (`dense.rs:774-778`) before re-emitting `k` pre-cut strips, probing the cut strip at `sout` without advancing (`dense.rs:814`), overwriting it via `pieces()` (`<= 2` records, `dense.rs:821`), and emitting the remaining `K - k - 1` strips. Net peak is `R_before + K + 1 <= R_before + 411`.
  - `[row0, row1)` intervals are disjoint across batches and after the initial run (`dense.rs:678-690, 761-762`), so `pieces()` executes at most once in the entire block.
- **Inherited strips `R_before` entering any batch**:
  - Batch 0: `<= 2` records from initial run (`dense.rs:684, 688`, only when `first >= 17`, so also `<= floor(max_len / 17) + 1`).
  - Batch `b >= 1`: guarded at end of batch `b - 1` by BOTH `sout - sout0 <= 3 * (NARROW_STRIPS + 4)` (`dense.rs:838`, so `R_before <= 21,848`) AND `m1 + rows <= max_len` (`dense.rs:839`, where every uncut strip has `w >= 17` and at most one primary-cut strip adds `+1`, so `R_before <= floor(max_len / 17) + 1`).
- **Peak records & asm overstore**:
  - Peak records before returning `None`: `R_max <= min(floor(max_len / 17) + 1, NARROW_STRIPS + 4) + 411`, leaving **104 records of margin** under `by_rows` and **105 records** under `by_batches`.
  - In `strips()` asm (`dense.rs:2028`), `mov dword ptr [{out} + 9], {w:e}` overstores 1 byte into word `3 * R`. Capacity `3 * min(by_rows, by_batches) + 2` has `>= 314` spare `u32` words beyond `3 * R_max + 1`.
  - Malformed inputs: out-of-chunks (`(*st).failed`) skips replay (`dense.rs:762`) and exits at `dense.rs:839`; runs with `> 21` digits abort `strips()` immediately (`ja 3f`, `dense.rs:2006-2007`); 21-digit runs emit 1 record and exit at `dense.rs:839` (`m1 + rows > max_len`).
- **`plain()` fallback (`dense.rs:931-937`)**:
  - Uses safe `Vec::extend` and returns `None` if `self.strips.len() > 3 * (NARROW_STRIPS + 4)`.
  - `Block::long_runs()` (`dense.rs:401-411`) misses at most initial run (`+1`), final run (`+1`), and one primary-row split (`+1`), so `strips <= long_runs() + 3`. Thus `strips > NARROW_STRIPS + 4` guarantees `long_runs() >= NARROW_STRIPS + 2 > NARROW_STRIPS >= most`, which `takes()` (`dense.rs:586`) and the shipped front unconditionally decline.
- *Minor hygiene*: Stale comment at `dense.rs:651` still says `"room for the strips of max_len rows and a batch more"`.

## 2. B5 / Memory Safety: `src/joined/fast.rs` (`tails` + `skip`) — Z & Y

**Result: SOUND (proven safe and canonically exact).**

- **`tails` (`fast.rs:455-499`)**:
  - Preconditions enforced prior to entry: `3 <= alpha <= 258` (`fast.rs:130`), every `z.lens[0..alpha]` is in `1..=20` (`fast.rs:403-405, 447-449`), and `upper[l] = at[l + 1]` (`fast.rs:457`) equals `at[l] + count(l)` for all `l in 1..=20`.
  - Loop invariant: `upper[l] == at[l] + count_in_0_to_remaining(l)`. Inside `while remaining >= 11`, `f = remaining - 8 >= 3`, and `z.lens[f..remaining] == [l; 8]` proves at least 8 symbols of length `l` lie in `0..remaining`, so `end = upper[l] >= at[l] + 8 >= 8`: `start = end - 8` cannot underflow, and `end <= alpha <= 258 < 336 = z.keys.len()`.
  - Each written key matches the scalar loop (`fast.rs:487-493`) and places `f..f+8` in ascending order at the top of bucket `l`.
  - Stopping at `remaining >= 11` guarantees `remaining >= 3` entering `while f <= g` (`fast.rs:486-498`), ensuring `g.sub(1)` on the final iteration is always `>= len` (never steps before `z.lens`, avoiding pointer-arithmetic UB). Odd `remaining` meets at `f == g` with `x == y`, identical to baseline.
- **`skip` (`fast.rs:658-706`)**:
  - When `r == w` (no root closed, or cell-budget truncation to 0 roots), `from = to; continue;` (`fast.rs:661-664`) yields the exact same `(w, used, i, o, from)` state as baseline G.
  - After `next > L::CELLS` triggers at length `l_1`, `L::CELLS - used_new < 2^{d_1} < 2^{d_2}`, so every later length `l > l_1` also truncates to `r == w` and skips. Over-subscribed trees (`cut()`, `fast.rs:534-538`) hit `w == 1024 == r` for `l > max_cut` and skip cleanly.
  - Whenever `r > w`, `r >= w + 1`, so `(r << 10) >= (w + 1) << 10 > to_prev = from` and `to >= from`; hence `(((r as u32) << 10).min(to) - from)` (`fast.rs:692`) cannot underflow.
  - In `while i < stop` (`stop = at[l]`, `fast.rs:684-690`), every `i < at[l]` has length `k & 31` strictly in `11..l` (`layout.rs:29-30`), so `l - (k & 31) in 1..=9`. Total cells written reach `o <= next <= L::CELLS`; `fill()` (+15) and the 48-cell copy loop (`fast.rs:694-703`) stay within `SPARE = 64 >= 48` (`layout.rs:8`) and `z.keys.len() = 336 >= 258 + 48`.

## 3. Correctness & Edge Cases: `src/open/interval_rle.rs` (`flags`) — Z only

**Result: SOUND on all `len >= 17`; two caveats noted.**

- `Z/src/open/interval_rle.rs:128-179` scans `body = &bytes[..len - 1]`, `n = body.len() - 3 = len - 4` starts `k in 0..len - 4`, matching G's `check16` union `[0, len - 17) U [len - 17, len - 4) = [0, len - 4)`.
- `(x0 == x1) & (x2 == x3) & (x0 == x2)` is equivalent to `x0 == x1 == x2 == x3`. `chunks_exact(16)` + `remainder().chunks_exact(8)` + `remainder()` partition `0..n` completely; an early `break` sets `hit = true` and bypasses all `.remainder()` blocks.
- All call sites (`out_scratch_flat.rs:808, 826`) only pass `LONG` words (`len >= 17`).
- **Caveats (Z)**:
  1. **Missing in-tree unit test**: `G-to-Z.diff` adds no unit test for `scan_long_word_flags`; any production port of Z must add a direct naive-window oracle unit test in `src/open/interval_rle.rs`.
  2. **Stale doc comment**: `Z/src/open/interval_rle.rs:110` still says `"Fast SWAR-u128 13-byte-stride scan"`.

## 4. Memory Growth (`src/open.rs`) & Y's `PROJECT_WORDS` / `b2v9` Interaction

**Result: SOUND.**

- **Growth rule (`Z/src/open.rs:765-774`, `Y/src/open.rs:768-777`)**: `cap + cap / 8` cannot overflow (`Vec<u32>` cap `<= usize::MAX / 8`); `target - self.edges.len()` cannot underflow because `len <= cap < need <= target`; `reserve_exact(target - self.edges.len())` guarantees capacity `>= target >= need`, preventing doubling.
- **Y's `PROJECT_WORDS` + `b2v9` interaction**: `need = need.max(5 * ns + endpoint::PROJECT_WORDS)` ensures `arena.len() >= PROJECT_WORDS = 98,304`, satisfying `project_gaps`'s `split_first_chunk_mut::<65536>()`, `<16384>()`, `<16384>()`. `most = 3 * ns + 3 > 16383` declines (`ns <= 5460`), so `2 * (ns + 2) <= 10,924 < 16,384` and index masks never wrap valid indices. `self.rle_meta.enabled = false` before `wire_fwd_edges` and `collect_flags = collect_meta && !rle_meta.positioned` keep positioned and fallback paths aligned.

## 5. Gate & Evidence Audit (`P-guarded.md` & `JOURNAL.md`)

| Gate | Requirement (`P-guarded.md` / `JOURNAL.md`) | Z (receipts verified) | Y (receipts verified) |
|---|---|---|---|
| Model: Wikidata saved | `>= 600,000` / full block (15 pairs, rustc 1.99.1) | **PASS** — 773,430.3 sample / 753,165.2 file (`vsG -23,809.4`) | **PASS** — 904,996.2 sample / 888,070.2 file (`vsG -155,375.4`) |
| Model: own-apart loop | `>= 140,000` at file mean (OLS literals + symbols) | **PASS** — 176,723.6 (`ZA - Z`) | **PASS** — 171,901.6 (`YA - Y`) |
| Model: worst later stage | `<= +15,000` vs S on Wikidata | **PASS** — `+2,251.0` (stage 4) | **PASS** — `+1,118.6` (stage 6) |
| Model: h06 & meter hygiene | Separate 17-pair report; identical marks & unmeasured | **PASS** — 1,280,824.7 / 1,272,749.8, loop 342,652.2; 4 identical unmeasured ops | **PASS** — 1,407,720.0 / 1,401,189.5, loop 329,609.8; 4 identical unmeasured ops |
| Alloc: 1-worker (429 files) | `<= +5%` on every input (`one.tsv`) | **PASS** — 0 > +5%, max `+3.403864%` (`empty.bz2`), `witness` `+0.141406%` | **PASS** — 0 > +5%, max `+3.403864%` (`empty.bz2`), `witness` `+0.141406%` |
| Alloc: 129 refusals isolated | Separate refusal/retained check (`isolated.tsv`) | **PASS** — 0 S/S drift, 0 held mismatches, max `+3.403864%` | **PASS** — 0 S/S drift, 0 held mismatches, max `+3.403864%` |
| Alloc: retained idle (300 ok) | Compare retained bytes (`idle.txt` vs G) | **PASS** — 0 higher, 84 lower (Wikidata `-847 KiB`, h06 `-1,105 KiB`) | **PASS** — 0 higher, 84 lower (Wikidata `-856 KiB`, h06 `-1,115 KiB`) |
| Alloc: 573 standalone blocks | `singles.txt` vs S | **PASS** — 0 > 0%, max `-14.5350%`, sum `-613.0 MB` | **PASS** — 0 > 0%, max `-14.5350%`, sum `-604.9 MB` |
| Alloc: 2/4/10w x 31 runs | `<= +5%` med (or max vs S max + overlap check) | **PASS** — non-handoff `<= +2.0986%`; `handoff` d=0 med `+22.31%`, max `+0.0807%`; `overlap{2,4,10}` med `+0.0807%`, max `+0.0797%..+0.0834%` | **PASS** — non-handoff `<= +0.2504%`; `handoff` d=0 w=2 max `+22.31%` matched by S2 control `+22.21%`; `overlap{2,4,10}` med/max `+0.0807%` |
| Exactness & guard pages | Bit-exact bytes/errors/positions, start & end guards | **PASS** — `exact-suite.sha256` (all 7 files) & `exact.txt` match S | **PASS** — `exact-suite.sha256` (all 7 files) & `exact.txt` match S |
| MSRV 1.80.0 | Locked build (`msrv.log`) | **PASS** (`msrv.log` saved) | **PASS** (`msrv.log` saved) |
| Boundary, lib tests, faults, FP, 2-copy | `P-guarded.md:53-57` | **PASS WITH CAVEATS** (logs persisted; V6 `made.rs` test defect and Z in-tree oracle test noted below) | **PASS WITH CAVEATS** (logs persisted; V6 `made.rs` test defect noted below) |

### Specific Caveats to Resolve Before Any Production Proposal

1. **Inherited V6 unit test defect (`src/joined/made.rs:659-688`, Z & Y)**: `maximum_claim_after_shipped_reader` asserts `syms.bytes.capacity() == room(18_002)` (`900,119`), which is unreachable because `src/joined/head.rs:173-174` soundly clamps `groups` to `(900_000 + 1).div_ceil(50) = 18_001` (`room(18_001) = 900,069 <= 900,100`). Any production port must fix this assertion so `cargo test` runs cleanly with zero skipped tests.
2. **In-tree oracle test for `scan_long_word_flags` (Z only)**: Must add the naive-window oracle unit test into `src/open/interval_rle.rs` (and update the stale doc comment at `Z/src/open/interval_rle.rs:110`).
3. **`b2v9` attribution & `origin/master` divergence (Y only)**:
   - Of Y's `-155.4k` Wikidata cycles vs G (`-147.7k` h06), `~144.0k` Wikidata (`~132.8k` h06) is from `b2v9` (`Y - K`), while the new front-end/constructor changes (`K - G`) contribute `-11.4k` Wikidata (`-14.9k` h06) plus `-856 KiB` / `-1,115 KiB` retained memory (`growth`+`cap`+`tighter`).
   - `b2v9.patch` (`95076854...`) differs from `origin/master`'s `src/open/endpoint/out_scratch_flat/retained.rs` (`origin/master` has the older monolithic `project_gaps` without `PROJECT_WORDS`, `domain_nodes`, `image_links`, `merge_gaps`). Porting Y onto `origin/master` requires consciously deciding whether to carry `b2v9.patch`'s refactored `project_gaps` + `PROJECT_WORDS` or adapt `growth` to `origin/master`'s `retained.rs`.
4. **Minor / already-disclosed items**: Missing historical generated fixtures from the earlier campaign remain openly noted (`JOURNAL.md:109`, `P-guarded.md:51`); stale comment at `src/joined/dense.rs:651`.
