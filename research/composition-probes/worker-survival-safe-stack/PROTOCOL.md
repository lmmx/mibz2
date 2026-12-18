# Protocol: Safe Worker Stack Survival Across Pooled Scheduling and Contiguous Whole Output

**Investigation:** `decoder-composition--worker-survival-safe-stack`
**Mechanism:** `safe-huff-regword-widespell-delivery-survival`
**Baseline pin:** `9a8eecd7db23414e8abb05f2669be5d58621fcd5` (`origin/master`, post-`#3468` OpenCells 4–7 workers)
**Status:** Frozen before any timed run.

## 1. Question

Which 100%-safe-core independent worker improvements across three completely disjoint decoder pipeline stages:

1. **`H` (`#3475 D11g` — Entropy Acquisition):** Per-group selector-usage-gated Huffman table build (`pair_sel = 16`, `triple_sel = 128`, `sublut_sel = 8`) plus regime-adaptive `!multi`-majority direct-window 1-lane BMI2/scalar decoding (`Fixed7x4`/`Fixed8x4` Kraft-gated speculative quad chains when `mass >= 900/1024`, else 5-step direct-window single-symbol leaf into `&mut [u8; 4112]` inside `SymBuf.bytes`, eliminating `chunk`/`Patches::flush` double-write; `multi`-majority blocks stay on stock `decode_runs`). Source: `3ad476d6154e599949e57eb6d2db51d6202daafa`.
2. **`I` (`#3487 ord_regw_pre` — Induced Dictionary Construction):** Single-pass `ordered_lists_narrow` (§248) + register-cached `(word_x, word_y)` across endpoint-reuse steps (`ordered_reduce_regword`) + branchless `put_short` + `long_hash_plus` pre-copy `LONG` dedup in `src/open/endpoint/out_scratch_flat.rs`. Source: `9a8eecd7db23414e8abb05f2669be5d58621fcd5:research/composition-probes/inline-monoid-flat-elim/standalone_confirm.py`.
3. **`S` (`#3481 W_SPELL_V4` — OSF Tour Spelling & Evacuation):** Zero-copy 16-code register-packed wide-bitmask collective spelling (`spell_out_wide_u16::<false>`) + packed-`u16` dead-`edges` evacuation (`evacuate_packed_from_out`, `spell_evac_wide_packed::<false>`, `spell_evac_tail_packed::<false>`) in `src/open/out_tail_tour.rs`. Source: `7f060e134ec598cdba43ac40e6d804cee27eca76`.

survive and compose cleanly across four public/delivery contracts:

1. **`bz_pool`**: `mibz2::BzReader::parallel_in_memory_as(Arc::clone(&data), threads, Some(workers))` (borrowed pool, read through EOF + full LE64 consumption fold).
2. **`decode_parallel`**: `mibz2::decode_parallel(&data, threads)` (shipped post-`#3468` OpenCells complete contiguous `Vec<u8>`, API return + full LE64 consumption fold).
3. **`placed_budget`**: `#3486` guarded bounded direct placement (`67301659ea3f2f39b25122a3136ba24f2d9f2e5e:research/composition-probes/prefix-budget-placement/budget.rs`, mounted read-only at stage time as a delivery-contract probe — never duplicated in committed probe files and never a competing placement design), charging discovery, allocation, placement, verification, shrinking, and full LE64 consumption fold.
4. **`seq`**: `mibz2::decode(&data)` (single-thread sequential baseline isolating pure worker CPU).

Plus a `#3479` page-fault sensitivity check (`default 4 KiB` vs `GLIBC_TUNABLES=glibc.malloc.hugetlb=1`) on `decode_parallel` and `placed_budget` (`wikidata_x4.bz2`) to separate real worker survival from 4 KiB kernel minor-fault dilution.

## 2. Arms & Build Matrix

Every arm is built as a separate, zero-dispatch release binary (`target/worker-survival/`) with compile-time `--cfg` selection (zero runtime arm dispatch branches, zero edits to root `src/`):

| Arm | Stages enabled | Safety invariant |
|---|---|---|
| `stock` | None (unmodified `9a8eecd7d`) | Production control |
| `huff` | `H` (`#3475 D11g`) | `#![deny(unsafe_op_in_unsafe_fn)]`, zero unsafe ops in body (BMI2 target-feature leaf matching `src/block.rs:255`) |
| `ind` | `I` (`#3487 ord_regw_pre`) | `#![forbid(unsafe_code)]` |
| `wspell` | `S` (`#3481 W_SPELL_V4`) | `#![forbid(unsafe_code)]` |
| `ind_wspell` | `I + S` | `#![forbid(unsafe_code)]` |
| `full_safe` | `H + I + S` | Zero unsafe ops in body; zero new unsafe blocks |

Dual-build JCC-erratum control on all key confirmation pairs:
- **`default`**: standard `cargo build --release`
- **`JCC-32B`**: `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`

## 3. Pinned Corpora

- **Primary:** `wikidata_x4.bz2` (4× concatenation of pinned `wikidata.bz2`, compressed `47,419,732 B`, SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, decoded `838,800,784 B`, `1,724` blocks).
- **Single-copy exactness & screen:** `wikidata.bz2` (`11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, decoded `209,700,196 B`, `431` blocks).
- **Contrasting guard corpora** (`ab gen` scale 1 + `text_x8`): `text.bz2`, `text_x8.bz2`, `runs.bz2`, `records.bz2`, `pattern.bz2`, `random.bz2`, `onebyte.bz2`.

## 4. Verification & Decision Rules

### Rule 0 (Mandatory Pre-Timing Gate)
1. `cargo test --lib` on staged `full_safe` (with `--features pooled-division`): `0` failures.
2. Exact byte-for-byte / SHA-256 / LE64-fold parity on `wikidata.bz2`, `wikidata_x4.bz2`, and all guard corpora across all 4 delivery contracts.
3. Exact `ErrorKind` parity on malformed streams (truncated stream, corrupted block CRC, bad block magic, bad selector, bad code length, oversized `orig_ptr`, trailing garbage) across `decode`, `BzReader`, and `decode_parallel`.

### Rule 1 (VM Clearing Threshold for Physical i9 Cooperative Registration)
- Measured in fresh processes per arm per round, randomized arm order per round, recording wall ms, API ms, full-consumed ms, user+sys CPU ms (`os.wait4`), minor/major page faults, and peak RSS (`VmHWM`).
- Candidate clears for i9-10900K cooperative registration (`bench/cooperative/bench-worker-survival-safe-stack-i9.json`) iff:
  - Rule 0 PASS.
  - On `wikidata_x4.bz2` `bz_pool`, composed arm geometric-mean CPU ratio `<= 0.96` with 95% CI upper bound `< 1.00` on BOTH `default` and `JCC-32B`, and peak RSS `<= 1.01x`.
  - No contrasting guard corpus (`text`, `runs`, `records`, `pattern`, `random`) regresses beyond `1.03x` CPU on the composed arm.
- All constituent ablations (`huff`, `ind`, `wspell`, `ind_wspell`, `full_safe`), negative or neutral findings, and any delivery-contract dilution (`decode_parallel` vs `placed_budget` vs `hugetlb=1`) are preserved verbatim.

## 5. Budget

- Local 2-vCPU VM build and measurement only. Zero workstation queue spend; zero production `src/` edits on this branch.
- If Rule 1 clears, prepare a schema-2 cooperative i9-10900K recipe (`bench/cooperative/bench-worker-survival-safe-stack-i9.json`, bounded `<= 1800 s` total) with `transfer.py`, `child.sh`, `score.py`, and `test_score.py` ready for independent review and normal queue authority.
