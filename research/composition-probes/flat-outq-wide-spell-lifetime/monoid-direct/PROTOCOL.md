# Prospective Protocol: Word-Monoid Deferred Direct-Spell on 0.5.31 (`monoid-direct`)

**Investigation:** `decoder-composition--flat-outq-wide-spell-lifetime` (PR #3503 follow-up)
**Status:** Prospective pre-data registration (frozen before any timed call in this follow-up).
**Preservation of prior #3503 dispositions:**
- The December 15 lent i9 plan (`../withdrawn.json`, digest `242ba8d385c5a3c279c0451508086e2e9be8ee7930b554fb11bd61ac40dc9cab`) remains **withdrawn**.
- The December 16 55-call VM direct screen (`../results/direct-invalidation.txt`) remains **invalidated** — not rescored, not rehabilitated, not retried unchanged.
- `../B5.md` and `../RECOVERY.md` remain untouched.

## 1. Scientific Question

On shipped 0.5.31 direct-placement `decode_parallel(&data, threads)` returning a fresh contiguous `Vec<u8>`:
Can **Word-Monoid RLE1 Length & Single-Word Count-Byte Projection on Sealed OSF Dictionaries** (`#![forbid(unsafe_code)]`) eliminate the entire per-block pre-output representation (`buf.pre`, 900 KiB × pending window, 838.8 MB written/scanned/re-read/copied on Wikidata ×4) and out-tail evacuation on accepted Open blocks — spelling each block ONCE directly into its disjoint final output slice `dst` with L1-hot 32 KiB tiled CRC32 and same-worker fast handoff — and deliver a material, clean VM improvement over stock 0.5.31, `#3567` `SelfDesc16` (`B3_movups`), and `#3503`'s earlier relocation-only `project` arm without regressing native 4-thread or guard-corpus workloads?

### Distinction from Prior Work
- **Distinct from `#3503` `project` (`5da98e37`):** `project` materialized all 838.8 MB into `buf.pre` and copied all 838.8 MB into `dst`, only relocating late RLE1 scan + CRC earlier into hot spelling pages. `monoid-direct` never allocates, writes, scans, or copies `buf.pre` on accepted Open blocks, and eliminates `u16` out-tail evacuation into `edges`.
- **Distinct from `#3481` (`bwt-rank-interval-rle1-tilecrc-bitmask-spell`):** `#3481` uses BWT rank-interval RLE1 certification during BWT construction. `monoid-direct` operates purely on the sealed OSF dictionary + native `Vec<u16>` tour pages via a word-level RLE1 monoid (`strictly-inert` 4-wide batching + single-word count-byte replacement theorem) with zero BWT rank-interval coupling and 100% generality across all Open blocks.

## 2. Mechanism (100% Safe Rust, `#![forbid(unsafe_code)]`)

1. **Worker-local scratch (`Decoder::scratch_out`):** Each worker keeps one private, permanently L2/L3-warm `Vec<u8>` for OSF `OutQ` + `FlatSlice` construction; it never crosses `st.pending`.
2. **Direct native `Vec<u16>` tour pages (`run_u16_pages`):** Phase 1 writes 32-code `u16` quanta straight into recycled `tour.pages: Vec<u16>` (~400 KiB vs 900 KiB `buf.pre`), eliminating `to_le_bytes`/`from_le_bytes`, `out.resize(n + INLINE, 0)`, and `evacuate_to_edges`.
3. **Word-Monoid RLE1 Projection (`monoid_project`):**
   - Classifies each dictionary word `w` once into a compact `u16` summary:
     * `STRICTLY_INERT` (`(meta & 0xE000) == 0`): `2 <= len <= 16`, `w[0] != w[1]`, `w[len-2] != w[len-1]`, no internal 4-equal-byte run. Stores `(len << 8) | last_byte`.
     * `SINGLE_LITERAL` (`(meta & 0xE000) == 0x2000`): `len == 1`, stores `byte`.
     * `COMPLEX` (`meta == 0x8000`): `LONG`, `prefix_run >= 2`, `suffix_run >= 2`, or internal quartet.
   - Walks the `u16` tour in `path` order in 4-wide batches: whenever `prev_run <= 2` and all 4 words are `STRICTLY_INERT`, advances `raw_len` in 5 instructions with zero dictionary byte loads and exits with `(last_byte(c3), 1)`.
   - On `COMPLEX` or `prev_run >= 3`, runs the exact byte-level RLE1 automaton over the word's bytes.
   - **Single-Word Count-Byte Replacement Theorem:** In bzip2 RLE1, raw bytes `b, b, b, b` are emitted verbatim; only the 5th byte (`count`) is replaced by `count` copies of `b`. That single byte always lies inside one single word `(code_idx, off)`. Recording `CodeEdit { code_idx: u32, off: u32, byte: u8, count: u8 }` handles edits spanning 1..5 words, multiple edits inside one `LONG` word, `count == 0`, `count == 255`, and `count == byte`.
   - Short cycles (`raw_len != n`) or unfinished terminal quartets (`prev_run == 4` at EOF) return `None` and fall back cleanly to ordinary `spell` + `rle::plan` into `Payload::Raw` for exact public error/repeat parity.
4. **Direct-to-`dst` Spelling + L1-Hot 32 KiB Tiled CRC32 (`spell_direct_dst`):**
   - Clean 256-code pages (no `CodeEdit` in `[code_idx..code_idx + cnt)`) spell directly into `dst` with zero RLE1 checks (`monoid`: hoisted `inline16`; `monoid_sd`: single-`movups` `SelfDesc16` `[u8; 4112]` window with safe tail for the final `< 4112` bytes of `dst`).
   - Edit-containing pages apply exact single-word count-byte replacement at `code_idx == next_edit_code` and spell clean spans at full speed.
   - 32 KiB L1-hot tiled `crc::update_with` checksums newly spelled `dst` pages immediately after each page.
5. **Recycled tour/dict buffers + Same-worker fast handoff:**
   - `Buffer` recycles `pages`, `next_page`, `edits`, and swapped dictionary vectors through `st.free` (zero per-block allocation churn) plus small/large raw buffer separation for non-Open fallback blocks.
   - When a worker completes `Work::Plan(i, buf)` and `i == st.front && plan.len <= st.tail.len() && !st.failed && st.need == 0`, it immediately peels `dst` and executes `Finish` on the same core while `pages` and `dict` are L2-hot.

## 3. Matched Arms (All on clean 0.5.31 `src/` = `a264d6e96`, opt-level 3, fat LTO, 1 CGU, `out-scratch-flat`)

1. **`stock`**: Unmodified 0.5.31 `src/`.
2. **`spell`**: Unmodified 0.5.31 + `#3567` `SelfDesc16` (`B3_movups`, SHA-256 `8d4b9feb2b62e34ce643db0aef153a123dfca806b9360b4f9b3b43e16ab28fdc`) spelling into `buf.pre`.
3. **`project`**: `#3503` relocation control (retains `buf.pre` + final copy; relocates RLE1+CRC to hot spelling pages; includes `C1+C2+E_wide+lifetime`).
4. **`monoid`**: 100% safe Word-Monoid Deferred Direct-Spell on stock `inline16`/`lens`/`spelling` + same-worker fast handoff.
5. **`monoid_sd`**: 100% safe Word-Monoid Deferred Direct-Spell + `SelfDesc16` (`B3_movups`) direct-to-`dst` speller + same-worker fast handoff.

Zero edits to root `src/`, `Cargo.toml`, `Cargo.lock`, or `bench/workstation-queue.txt`. All builds staged privately under `target/monoid-direct/`.

## 4. Mandatory Pre-Timing Gates (ALL must pass BEFORE any timed call)

1. **Topology & Quota Control:** Verify `taskset -pc $$` (`0-3`), `nproc == 4`, cgroup quota, and **PASS** of stock `parallel::plan_tests::the_policy_here` under exact measurement affinity `taskset -c 0-3`.
2. **Unit & Exhaustive Proof Suite:** Run `taskset -c 0-3 cargo test --release --locked --lib --features out-scratch-flat` on staged `monoid_sd` (must pass with **0 failures** across all tests, including exhaustive binary word-partition RLE1 proof tests for all `n <= 13`, multi-word quartets, multi-edit words, `count=0/255/b`, unfinished quartets, short cycles, and `dst` tail boundaries).
3. **Differential Correctness & Error Parity:** All 5 arms match exact output SHA-256 (`02949df2...` on `wikidata_x4.bz2`, `3f075e30...` on `wikidata.bz2`, `bz2.decompress` on all guard/synthetic/positive-growth/multi-stream fixtures) and exact `ErrorKind`/block/bit on all malformed inputs (including `dangling` `RunUnfinished`, `BlockCrc`, `StreamCrc`, truncated, junk, bad `orig_ptr`, second-member corruption) on both `service` (10W) and `native` (4T) routes.
4. **Structural Witness & Allocation Trace:** Separate instrumented build verifies `width == 10`, `plans == 1,724`, `osf == 932`, exact deferred block count, `buf.pre` bytes eliminated, `u16` page bytes transferred, monoid fast-path vs literal vs slow-path code counts, exact `edits == 48,116`, same-worker fast handoff rate, and untimed `strace` `mmap`/`mremap`/`munmap` comparison vs `stock`.
5. **Deterministic Callgrind:** Under `MIBZ2_HEAVY_LOCK`, run `valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --LL=2M` on a representative Wikidata slice (`w00` / 37 blocks, ~19.8 MB) comparing `stock`, `spell`, `monoid`, and `monoid_sd` on complete `decode_parallel` direct placement (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bcm`).

## 5. Frozen Timing Grids & Budget (Exclusive `MIBZ2_HEAVY_LOCK`, `taskset -c 0-3`)

Every timed grid runs inside ONE exclusive `flock -x -w 900 /tmp/mibz2-antigravity-1001-heavy.lock` acquisition, recording UTC start/finish, CPU affinity, cgroup quota, available CPUs, load average before/after, exercised decoder width, exact output length and folding checksum, and binary SHA-256. No selective discarding of unfavorable rounds; no retries.

- **Grid 1 — Primary Wikidata ×4 (`service` emulated 10-worker direct-placement route on 4-core VM):**
  * 5 arms (`stock`, `spell`, `project`, `monoid`, `monoid_sd`) × 8 rotated/reversed paired rounds = **40 timed calls** (+ 1 untimed warm-up per arm inside the same lock window).
  * Reports: `api_ns`, `wall_ns`, `user_ns`, `sys_ns`, `cpu_ns`, `maxrss_kb`, `minflt`, `majflt`, `nvcsw`, `nivcsw`.
  * Explicitly distinguishes emulated 10-worker VM route from physical 10-core i9-10900K.
- **Grid 2 — Native Wikidata ×1 (`native` unforced 4-thread route on 4-core VM):**
  * 5 arms × 4 rotated/reversed paired rounds = **20 timed calls**.
- **Grid 3 — Guard Corpora (`text-x8.bz2`, `runs.bz2`, `records.bz2`, `random.bz2`, `service` 10W route):**
  * 4 arms (`stock`, `spell`, `monoid`, `monoid_sd`) × 4 paired rounds × 4 corpora = **64 fast timed calls**.

**Total timed budget:** 124 calls (strictly capped; no silent reruns).

## 6. Frozen Decision Rule (VM Screen Only — Never Substitutes for Physical i9 Qualification)

- **ADVANCE-TO-I9-CANDIDATE** (earns a reviewable physical i9 cooperative recipe, subject to fresh independent exact-head review; never auto-queued):
  1. Zero topology, library-test, differential-output, or malformed-error failures across all arms.
  2. Structural witness proves `>= 90%` of Wikidata ×4 bytes bypass `buf.pre` materialization and final copy.
  3. On Grid 1 (Wikidata ×4, 10W emulated route, 8 paired rounds, two-sided 95% Student log-ratio CIs):
     - `monoid_sd / stock` API ratio `<= 0.95` with 95% CI upper bound `< 1.00`,
     - `monoid_sd / spell` API ratio `< 0.97` with 95% CI upper bound `< 1.00`,
     - `monoid_sd / project` API point ratio `< 1.00`,
     - `monoid_sd / stock` API CPU ratio `<= 0.95`,
     - `monoid_sd / stock` Peak RSS ratio `<= 1.02`.
  4. On Grid 2 (Native 4T Wikidata ×1): `monoid_sd / stock` CPU ratio `<= 1.02`.
  5. On Grid 3 (Guard corpora): no established CPU or API regression `> 1.03` (95% CI lower bound `> 1.03`) and Peak RSS `<= 1.03` vs `stock`.
- **HOLD** otherwise: preserve all raw measurements, attribute API vs wall vs user/system CPU vs faults vs Callgrind honestly, and do not request workstation queueing.
