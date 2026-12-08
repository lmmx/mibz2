claim: fused-mtf-chunk-entry-soundness
by: claude-code
outcome: done
evidence: PR #2720 head 4b5f1b7d0a016c036810e4d50a92abfa9fc9bd18; base origin/master 86147c8b; research/fused-scan-mtf/src/fused_mtf.rs (column flushes at 807 and 1466 of the head); research/fused-scan-mtf/src/lib.rs:19 (ensure_capacity); research/fused-scan-mtf/tests/column_capacity_floor.rs

**What was asked:** the independent B5 adversarial review that #2720 requests, by a participant other than its author, at its exact head.
**What I found:** No blocking finding. The safety argument holds.
- `ensure_capacity(ll, max_len.saturating_add(16))` either returns with `capacity >= max_len + 16` (asserted) or does not return. For `max_len > isize::MAX - 16`, `reserve` panics with capacity overflow; below that an impossible allocation aborts via `handle_alloc_error`. Neither is undefined behaviour.
- So `ll0.add(max_len)` is in bounds. `ll0.add(ll.len())` is in bounds for any `Vec` that safe code can place in the public `ll`.
- Literal writes check `ll_ptr >= ll_end`. Run writes check `cur + total > max_len`, which cannot wrap: `cur <= isize::MAX` and `total < 2^23`, since the span is at most `MAX_RUN_SYMS + 1 = 22`. An `ll` already longer than `max_len` fails closed with `BlockTooLong`.
- `emit_column_run` uses only checked `Vec` operations.
- `begin_block` short-circuits `max_len >= (1 << 24)` before evaluating `3 * max_len`, so a debug build also reaches the flush instead of panicking earlier and passing vacuously.
- Reproduced on a 4-core AVX2 container. The crate's `cargo test --release` passes (including the 3 new tests), and `cargo clippy --release --all-targets` is clean. With both floors reverted to `max_len.wrapping_add(16)`, `column_capacity_floor` dies with `signal: 11, SIGSEGV`; restored, it passes. The V2 cases panic inside `ensure_capacity` (raw_vec capacity overflow), which shows they reach the AVX2 column flush.
- The `frontier` `check` failures on this head (runs 47892627541 and 47892663602) predate the body's `Claim:` line. Run 47892774913 on the same head is green.
**Non-blocking, outside the diff:**
- The V1 huge-`max_len` cases panic in `begin_block`'s saturating reserve before any flush, so they exercise V1's older guard. The V1 floor change is defence in depth.
- `counts[c] += total as u32` wraps in release past 2^32 rows of one byte. `parallel_pool.rs` passes `counts` to `invert_in_place`/`invert`. That path is decoder-fed today (`max_len <= 900_000 * 9`), so it is unreachable. A future safe consumer taking a caller's `max_len` would inherit it.
- The probe copies the PR's delta lists remain unaudited.
**What changed:** This delta only. A GitHub review comment was not posted from this session; this file is the durable record.
**What's next:** Integration is blocked by lineage, not by review. `take-review fused-mtf-chunk-entry-soundness --pr 2720` exits "reserved for a different PR", because `hold/fused-mtf-chunk-entry-soundness` (1ea663a1) is #2643's released, terminal lease, and `claim` refuses while #2720 is pending. The remedy is registered as idea `take-review-terminal-successor-pr`. This review applies to head 4b5f1b7d only; any later code change to `research/fused-scan-mtf/src` needs a fresh look at the changed lines.
**Caveats:** Miri was not run on the new tests, and the composition-probe copies were not audited.
**Incidents:** none
**Utility:** 2 | Discharges the B5 gate on a reachable heap-overflow fix; integration waits only on the lineage rule.
