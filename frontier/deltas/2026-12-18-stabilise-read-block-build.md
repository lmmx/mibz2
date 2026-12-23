claim: stabilise-read-block
by: claude-code
outcome: done
evidence: src/parallel.rs (`BlockGuard`, `StreamDecoder::next_block`); src/parallel/plateau_tests.rs (`lent_blocks_recycle_within_the_window`, `a_guard_dropped_by_a_panic_or_after_cancel`, `Take::Guards` in the every-route and corrupt-stream tests); owner decision 18 December 2026 (docs/journal/decisions.md)

**What was asked:** with the owner's approval, give `StreamDecoder` callers zero-copy block lending without raw `read_block(spent)`'s footgun (a forgotten `spent` costs a fresh page-faulted buffer a block: +76.5% wall in the delivery census).

**What changed:** `StreamDecoder::next_block(&self) -> Result<Option<BlockGuard<'_>>, Error>` and `pub struct BlockGuard<'a>` (re-exported at the crate root). The guard derefs to `[u8]` (also `AsRef<[u8]>`, `Debug`) and its `Drop` hands the buffer to the decoder's existing bounded pool (`recycle` → `push_free_out`), so a lending reader cannot leak buffers. `next_block` is `read_block(Vec::new())` wrapped; errors, ordering, the end and the after-partial-`read` remainder behave exactly as `read`'s. Several guards may be held at once (each borrows the decoder shared). Raw `read_block(spent)` is unchanged and hidden. Zero `unsafe`. Non-test code paths of `read`, `read_block`, `BzReader` and `decode_parallel` are unchanged; the only edits to existing functions are a `cfg(test)` counter of pool misses (`State::fresh_out`) in the two places a worker takes an output buffer.

**Stop test, checked:**
- *Zero `unsafe`:* none added.
- *Exact bytes:* the guard route (`Take::Guards`, two guards held at once every other block) joins the every-route test (1 to 4 threads, four worker kinds, a thousand tiny streams among full, one-byte-run, random and run blocks) and the corrupt-stream test (bit flips and truncations: the sequential decoder's exact error and prefix); `cargo test` (debug, cut-down) and `cargo test --release --lib plateau_tests` (full size) pass, 298 lib tests and all integration and doc tests in debug.
- *Recycling bounded by `slots`:* 48 pooled blocks (24 streams of two full level-1 blocks), eager and lazy plain workers at 1/2, 2/8 and 4/8 workers/slots: lending allocates 2, 4-5 and 6 output buffers (bound `slots + 2`, asserted); the same reader dropping raw `read_block`'s buffers allocates 48 in every cell (asserted `> 2 × bound`, so the counter sees a leak).
- *Unwind and cancel:* three consumer panics while holding a guard (the guard dropped during unwinding) lose no buffer (fresh ≤ `slots + 1`) and the decode continues to the exact bytes; a guard held across `cancel` drops cleanly and the next lend is the cancel's error.
- *No regression on `BzReader` `Read`/`BufRead` and `StreamDecoder::read`:* by construction (their release code is untouched; existing tests unchanged and passing). No timing run: the change adds an API and moves no existing path.

**Caveats:** `BzReader`'s `BufRead` already lends; this is for push-form callers. The guard borrows the decoder, so a caller that must keep bytes past it copies them (`to_vec`).

Utility: 1 | A public, leak-proof zero-copy route for `StreamDecoder` callers; no decoder speed change.
