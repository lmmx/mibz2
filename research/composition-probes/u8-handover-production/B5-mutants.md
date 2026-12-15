# B5: mutation testing of the compact kernels (cloud container, 15 December 2026)

[`mutants.py`](mutants.py) applies one mutation at a time to the new or changed code, runs
`cargo test --release [--features mtf-fold] --lib -- compact runs:: mtf:: block:: fold`, and
records whether any test fails (or the build breaks). Each mutant targets a bound, an index or a
mask that a safety or exactness argument in [`B5.md`](B5.md) relies on.

| mutant | site | change | round 1 | after the test additions |
|---|---|---|---|---|
| `front8-andnot` | `runs::front_avx2_u8` Pass 1 | `andnot` → `and` in the run test | caught | |
| `front8-hi-lanes` | same | upper lanes' `one` bits from the lower lanes | caught | |
| `front8-eob-bit` | same | implicit end-of-block bit dropped | caught | |
| `front8-tail-lit` | same, tail | `s > 1` → `s > 2` | caught | |
| `front8-second` | Pass 2 | `second(tail, s - 33)` → `s - 32` | caught | |
| `front8-slack` | Pass 1 | `lit`'s first slack word `0` → `u64::MAX` | survived | **equivalent**: `seek!` never reads `lit` past `last`; only `one`'s slack words are read (`count!`) |
| `front8-gate` | `runs::front_compact_with_syms` | the AVX2 front taken with symbol 256 present | caught | |
| `mtf8-second256` | `mtf::mtf_avx2_compact` | symbol 256's index `223` → `222` | caught | |
| `mtf8-second` | same | `nn - 32` → `nn - 31` | caught | |
| `mtf8-steps` | same | `nn < 32` → `nn < 31` | survived | caught |
| `mtf8-order` | same | `pi >= len` → `pi > len` | survived | caught |
| `mtf8-runwide` | same | wide store for `run <= 65` (a row left unwritten) | survived | caught |
| `mtf8-tooLong` | same | run bound `> max` → `> max + 1` (a row past the bound) | survived | caught |
| `sink-pos` | `SymBuf::append_chunk` | symbol-256 position off by one | caught | |
| `fold8-tail` | `fold::build_bitmaps_avx2_u8` | implicit end bit dropped | caught | |
| `fold8-scalar256` | `fold::front_scalar_compact_u8` | symbol 256's index `255` → `254` | caught | |

**Round 1 found four real test gaps in the compact MTF**, all in `mtf_avx2_compact`, whose only
tests were hand-written edge cases. The two that matter for memory safety are `mtf8-runwide`,
which leaves a row inside `set_len` unwritten, and `mtf8-tooLong`, which writes a row past
`max_len`. Both were also invisible to a test that reused its output buffer, because the scalar
kernel had just written the right bytes there. `976d0850` adds:
- `compact_mtf_random_parity`: random blocks against the `u16` MTF on both kernel sets, each call
  into a fresh output buffer with poisoned spare capacity. It covers every list index (31/32
  included), symbol 256 and runs of 1..=70 rows and longer, plus deterministic blocks ending at
  `max_len - 1 ..= max_len + 2` by a run mid-block or at the end, and asserts that no row is ever
  written past `max_len`.
- `compact_mtf_avx2_refuses_bad_pos256`.

After it, every non-equivalent mutant is caught (15 of 16; the 16th is equivalent).
