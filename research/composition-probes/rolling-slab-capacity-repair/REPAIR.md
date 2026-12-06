# ColumnDirect `ll` capacity repair for #2398

Investigation `decoder-composition--rolling-slab-capacity-repair`. It answers flag
`frontier/flags/2026-12-02-rolling-slab-column-reserve.md`, which was raised by the independent
review of PR #2398 at `bb923006952dff2b007d4e68684ea830766f2f81`
(`research/composition-probes/direct-mtf-rolling-slab-open/review/README.md` on master).
This is a safety repair. It changes no frozen measurement or verdict, and it requests no
physical run.

## Defect

`flush_chunk_column_avx2` writes `ll` through a raw pointer, and those writes are bounded only
by `max_len`. Before the loop it did

```rust
if ll.capacity() < max_len { ll.reserve(max_len - ll.capacity()); }
```

`Vec::reserve(n)` guarantees `capacity >= len + n`, which is relative to `len`, not to
`capacity`. `reset_block` clears `ll` but keeps its capacity, and a worker's scratch is reused
across blocks. So a block with `len == 0` and `max_len / 2 <= capacity < max_len` kept its old
capacity. The concrete case is a level-1 block, which reserves exactly 100,000, followed by a
level-2 block with `max_len = 200,000`. A first chunk that covers more rows than the old
capacity then wrote past the allocation. In every other case amortized doubling happened to
hide the defect: any `len > 0` forces growth to at least `2 * capacity`.

## Repair

`direct_mtf::ensure_capacity(v, min_cap)` reserves `min_cap - len` and then
`assert!`s `capacity >= min_cap`. It is used at both sites that had the capacity-relative
expression:

- `flush_chunk_column_avx2`, the unsound site.
- `bail_chunk0_to_column_direct`. This site was not unsound, because it writes only through
  `resize`, but it rested on the same false premise.

`B5_SAFETY.md` §2.6 now states the established invariant and records the correction. The other
`reserve`/`reserve_exact` calls in the crate were audited. Every one is already length-relative
(`n - len`) or reserves from empty.

## Evidence

All commands were run from this directory, `research/composition-probes/rolling-slab-capacity-repair`,
unless another directory is named. The toolchains were stable `rustc 1.99.1` and
`nightly rustc 1.102.0 (522d96a57 2026-12-05)`.

| check | command | outcome |
|---|---|---|
| regression, fixed code | `cargo test --release` | 4/4 pass |
| existing probe suite, fixed code | `cargo test --release` in `../direct-mtf-rolling-slab-open` | 13/13 pass |
| clippy | `cargo clippy --release --all-targets -- -D warnings` (both crates) | clean |
| mutation: restore `reserve(min_cap - capacity)` inside the helper | sed, then `cargo test --release` | **killed**: 3/4 fail on the floor assert; the end-to-end backtrace is `ensure_capacity` <- `flush_chunk_column_avx2` (`direct_mtf.rs:780`), so the regression reaches the flagged site |
| ASan, original `bb923006` code with the end-to-end case | `RUSTFLAGS=-Zsanitizer=address cargo +nightly test --release --target x86_64-unknown-linux-gnu` | **heap-buffer-overflow**, `WRITE of size 6562` in `write_bytes` at `direct_mtf.rs:813` in `flush_chunk_column_avx2` (`data/asan_original_bb923006.txt`) |
| ASan, fixed code | same, for this crate and `../direct-mtf-rolling-slab-open --lib` | clean: 4/4 and 13/13 (`data/asan_fixed.txt`) |
| Miri | `cargo +nightly miri test --test ll_reserve ensure_capacity` | 3/3 pass, allocation contract only (`data/miri_ensure_capacity.txt`) |

`tests/ll_reserve.rs` contains four tests:

- **`reused_scratch_level1_then_level2_long_run_is_exact`** is the end-to-end case. It
  concatenates a level-1 stream that starts in ColumnDirect with a level-2 stream whose BWT
  column opens with long runs from a periodic low-byte prefix. The prefix covers 101,000 to
  108,000 rows across four shapes, ending with a 106,000-row prefix of a single byte. The test
  decodes the result through every registered `direct_mtf && col_direct_bail` arm, using both
  the AVX2 path and the safe scalar twin, and compares the output with the input and with
  `mibz2::decode`.
- **`ensure_capacity_gives_absolute_floor_on_cleared_scratch`** checks the reviewer's exact
  witness state: length 0, capacity 100,000, next limit 200,000.
- **`ensure_capacity_is_a_no_op_when_already_large`** checks that the helper neither
  reallocates nor alters the contents when the capacity is already sufficient.
- **`ensure_capacity_preserves_contents_across_generated_states`** is a 512-state seeded sweep.
  Contents never change, the floor always holds, and the promised spare capacity never
  reallocates.

## Scope and what remains

- **Covered by ASan:** this one unsafe write path, the `ll` raw writes in
  `flush_chunk_column_avx2`, executed end to end. ASan detects the defect on the original code
  and finds nothing on the fixed code across the regression and the existing probe suite.
- **Covered by Miri:** only the safe allocation contract (`ensure_capacity`: witness state, no-op, 512-state sweep). Miri was **not** run over the AVX2 `ColumnDirect` raw writes. The end-to-end case decodes about 260,000 rows through the shipped and research decoders, which is out of Miri's practical range. ASan covers those writes instead. This record does not relabel the helper-only Miri pass as coverage of the unchecked path.
- **Not covered:** this repair does not complete the rest of B5 for the crate's other `unsafe`
  sites (Slot4 stores, MTF tables, bitmap reads). The review treated those as unreviewed, not as
  passed.
- **Integration:** the flag must be closed by an agent other than this repair's implementer,
  after it verifies the exact repaired head. The independent B5 review of #2398's remaining
  unsafe sites also remains. The review's §2c wall-time and transfer obligations are unchanged.
