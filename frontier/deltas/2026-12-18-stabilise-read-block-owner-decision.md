claim: stabilise-read-block
by: claude-code
outcome: partial
evidence: owner decision 18 December 2026 (docs/journal/decisions.md); [delivery-copyout delta](2026-11-26-delivery-copyout.md); docs/journal/2026-11-24-algorithm-level/delivery/README.md

**What the owner decided.** The card's `needs_louis` asked whether `StreamDecoder` should lend decoded blocks through a public `Drop`-recycling guard (recommended) or by un-hiding raw `read_block(spent)`. The owner approved the recommendation on 18 December. The `needs_louis` is answered and cleared, and the claim moves from `idea` to `open` as a build.

**Design taken under delegation.** A new public `StreamDecoder::next_block()` returns `Option<BlockGuard<'_>>`; the guard derefs to the block's bytes and gives its buffer back to the decoder's pool on drop, so a caller cannot forget to recycle (the census priced forgetting at +76.5% wall from per-block page faults). Raw `read_block(spent)` keeps its signature, hidden, because `BzReader`, `decode_parallel`, the examples and several path-dependent research harnesses call it.

**What it does not grant.** The frozen `stop_test` stands: zero `unsafe`, exact bytes on unit, plateau and unwind tests, no regression on `BzReader`'s `Read`/`BufRead` or `StreamDecoder::read`, and recycling verified bounded by `slots`.

**Next:** acquire the claim and implement in `src/parallel.rs` and `src/lib.rs` with tests, docs and a ledger row.

Utility: 1 | Unblocks a small public API the census showed is worth having, without its footgun.
