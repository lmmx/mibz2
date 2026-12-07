claim: fused-mtf-column-capacity-floor
by: claude-code
outcome: done
evidence: PR #2720 at 4b5f1b7d0a016c036810e4d50a92abfa9fc9bd18 (research diff); research/fused-scan-mtf/src/fused_mtf.rs; research/fused-scan-mtf/tests/column_capacity_floor.rs

**What was asked:** an independent B5 adversarial review of #2720's capacity-floor repair (the implementer was another participant), and a lineage repair so it could integrate: `take-review` refused it because `fused-mtf-chunk-entry-soundness`'s reservation had closed terminally on #2643. #2721 registered this distinct card on master; #2720's head now declares it and leaves the chunk-entry card as on master.
**What I found:** the repair is sound. In both `flush_chunk_column_avx2` bodies (V1 and V2), `ensure_capacity(ll, max_len.saturating_add(16))` either asserts `capacity >= max_len + 16` without wrapping or panics in `reserve` (capacity overflow, or allocation failure) before any unchecked write; a saturated `usize::MAX` floor can never be satisfied, so it always panics. Given that, `ll_end = ll0.add(max_len)` lies inside the allocation, and every unchecked write is bounded below it: single bytes by `ll_ptr < ll_end`, runs by `cur + total <= max_len`. `cur + total` cannot wrap: `cur <= capacity <= isize::MAX` and `total < 2^22` (`span <= MAX_RUN_SYMS + 1 = 22`). A caller-grown public `ll` with `len > max_len` only makes both guards reject earlier. `ensure_capacity` runs after the pre-loop `emit_column_run` (which may reallocate), and nothing reallocates `ll` between it and taking `ll0`. The tail and carry paths use the checked `emit_column_run`. `counts[c] += total as u32` can wrap in release on absurd `max_len`, which is a wrong count, not memory unsafety.
**What I checked:** at the PR head, the crate's full `cargo test --release` passes and `cargo clippy --release --all-targets` is clean. Reverting only the two `saturating_add` lines, `tests/column_capacity_floor.rs` dies with `signal: 11, SIGSEGV`, so the test is a real witness.
**Not changed:** no code. The unaudited composition probes the producer listed (`direct_mtf.rs:475`, `stream_fix.rs:126`, `u128_mtf.rs:178`, `zvu_mtf.rs:386`, `avx2_rle2_mtf.rs:276`) remain unaudited here.
**What's next:** integrate #2720 under the merge gates; an audit of those probes' `max_len + 16` reachability is a separate contribution.
**Caveats:** research code only; nothing timed; Miri not run (the paths are AVX2 intrinsics).
**Incidents:** none new.
**Utility:** 2 | closes the deadlock and gives #2720 its independent B5 review.
