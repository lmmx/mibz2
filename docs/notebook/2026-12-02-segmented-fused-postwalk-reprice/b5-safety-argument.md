# B5 safety argument: the fused Segmented post-walk (implementer's statement)

*2 December 2026. Head: `origin/build/segmented-fused-postwalk-powered` (df4f0bbd's commit diff on master `b7f148af`, then `36539bf2`). This is the implementer's written argument that RULES B5 asks for. It is not the independent adversarial review, which must come from an agent other than the implementer. Line numbers drift on rebase; the sites are named by function.*

## Scope

The diff adds `unsafe` only in `src/bwt.rs`. `src/rle.rs` adds safe code (`decode_chunk_scalar`, and `TILE` made `pub(crate)`). `src/lib.rs` adds safe callers. The `unsafe` sites, by function:

| # | site | kind |
|---|---|---|
| U1 | `Segmented::invert_runs`, `FusedState::Append` arm: `&mut *dst_ptr` | raw-pointer reborrow through thread-local state |
| U2 | `SegScratch::assemble_reversed_rle_crc`: three calls into `#[target_feature]` functions | target-feature precondition |
| U3 | `assemble_reversed_rle_crc`, short-cycle branch: `reverse_copy_scalar` into `cyc` | pointer copy |
| U4 | `fused_rev_rle_crc_buf_avx2`: `bufs.get_unchecked`, the inline AVX2 32-byte reverse, `reverse_copy_scalar` | unchecked index, raw loads/stores |
| U5 | `decode_rev_buf_avx2!` (both AVX2 kernels): 32-byte loads from `rev_buf`, 32-byte and `write_bytes` stores into `out`'s spare capacity, `set_len` | raw loads/stores, length |
| U6 | `grow_out`: `out.set_len(cur_len)` | length |
| U7 | `fused_rev_rle_crc_{buf,cycle}_avx2` epilogue: `out.set_len(out_len)` | length |
| U8 | `fused_rev_rle_crc_buf_scalar`: `reverse_copy_scalar` | pointer copy |

`reverse_copy_scalar` itself predates this diff (master's `assemble_reversed`); its contract is two disjoint valid `len`-byte ranges.

## U1: the pointer in thread-local state

**Mechanism.** `decode_block` calls `FusedPostwalk::enter_append(out, k)`, which stores `out as *mut Vec<u8>` in the thread-local `FUSED_POSTWALK`, then calls `s.inverse.invert_runs(.., &mut s.ll, k)`. If that reaches `Segmented::invert_runs`, it `take()`s the state (leaving `Idle`) and, on `Append`, reborrows the pointer as `&mut Vec<u8>` to append the decoded bytes. `guard.take()` then restores the previous state and returns the CRC result.

**Validity.** `enter_append(out: &'a mut Vec<u8>, ..) -> FusedPostwalk<'a>` ties the guard to the mutable borrow of `out` through `PhantomData<&'a mut Vec<u8>>`. While the guard lives, the caller cannot name `out`, so the pointer is valid and unaliased by the caller. `out` is a different object from `s` (and so from `s.ll`, the `out` argument `invert_runs` receives, and from `&mut self`): `decode_block` takes `out` as its own parameter, and `decode_owned` uses `Owned` mode, which stores no pointer.

**Single use.** `invert_runs` removes the pointer from TLS (`take`) before dereferencing it, so a second `Segmented::invert_runs` on the same thread within the same scope sees `Idle` and takes the unfused path. No path re-installs the pointer except `enter_append`.

**Unwinding.** `FusedPostwalk::drop` restores the previous state when `take()` was not reached, so a panic inside `invert_runs` cannot leave a pointer behind for a later call.

**The invariant the argument rests on: the guard is never leaked.** If a guard were `mem::forget`-ed (or kept alive in an `Rc` cycle) after `out` was freed, the TLS would hold a dangling pointer and the next `Segmented::invert_runs` on that thread would write through it. This is the classic leak-amplification hazard. It does not arise because `FusedPostwalk` is `pub(crate)`, and its only constructions are the two in `src/lib.rs` (`decode_block`, `decode_owned`) and the tests in `bwt::tests`, each consumed by `take()` in the same expression or held to scope end; none forgets or stores it. A reviewer should confirm this, and any future use must keep it. A cheap hardening, if the reviewer wants one: make `enter_append` `unsafe fn` with "the guard must not be leaked" as its contract, or replace the stored pointer with a closure-scoped API (`with_fused_append(out, |..| invert_runs(..))`) so the guard cannot escape.

**Threads.** The state is thread-local; worker threads use `Owned` mode (no pointer). A pointer stored on one thread is never read on another.

## U2: target features

The three `unsafe` calls (`fused_rev_rle_crc_buf_avx2::<_, _, u16>`, `::<_, _, usize>`, `fused_rev_rle_crc_cycle_avx2`) sit inside `#[cfg(target_arch = "x86_64")] if k.avx2`. `Kernels::avx2` is set only after runtime detection of AVX2 and BMI1 (the crate's existing `Kernels` invariant, which every other AVX2 kernel relies on). Their other preconditions: segment indices in range (U4) and a non-empty cycle (U3).

## U3: the short-cycle copy

`m = total` is the sum of `blen = self.bufs[seg].len().min(n - total)` over the chain, and `assert!(total > 0)` holds before this branch, so `cyc` is non-empty. For each chain entry, `len = b.len()` (the whole buffer) is copied into `cyc[off..off + len]`. **Check for the reviewer:** the chain loop sums `blen`, which may be less than `b.len()` for the last segment, while this loop copies `b.len()`. They agree only if a short cycle (`total < n`) never ends on a truncated segment, which holds because the loop breaks on returning to `self.first` while `total < n`, so every `blen` in a short cycle is the full `b.len()`. Then `off` reaches exactly `m`, as the `debug_assert_eq!(off, m)` states, and every copy is within `cyc`. A release-mode `assert!` there would make the argument local rather than dependent on the chain loop; it costs one compare per block.

## U4: the full-cycle reverse into `rev_buf`

- `get_unchecked(sg)`: each index in `stack_chain`/`heap_chain` was produced by the chain loop, which indexes `self.bufs[seg]` with a checked index before pushing `seg`, so every index is `< bufs.len()`. The `u16` chain is filled only when `seg <= u16::MAX`, so the narrowing is exact.
- Ranges: `seg_take = b.len().min(rem_n)`; `pos` starts at `seg_take` and `chunk = pos.min(BUF_CAP - buf_len)`, so `src = b[pos..pos + chunk]` with `pos + chunk <= seg_take <= b.len()`, and `dst = rev_buf[buf_len..buf_len + chunk]` with `buf_len + chunk <= BUF_CAP`. The AVX2 loop loads `src[ri..ri + 32]` and stores `dst[chunk - ri - 32..chunk - ri]` only while `ri + 32 <= chunk`; the remainder goes to `reverse_copy_scalar` with length `chunk - ri`. `b` is a segment buffer and `rev_buf` a stack array: disjoint.

## U5: the RLE1 decode body

Loads are from `rev_buf[..avail]`, all initialised (the array is zero-initialised, and `[..avail]` was written). The fast loop runs while `i + 36 <= avail`; it reads `p[i..i + 33]` (two 32-byte loads) and at most `p[i + 34]`, and a run found at `j = i + tz` with `tz <= 31` reads its count at `j + 4 <= i + 35 < avail`. The scalar tail reads `p[i + 1..i + 4]` only under `i + 3 < avail` and the count only after checking `i + 4 < avail` (else `RunUnfinished`).

Stores go into `out`'s buffer at `out_p + out_len`. The invariant is `out_len + (avail - i) + 32 <= out_cap`, established at the top of the body by `grow_out` when needed. Each step keeps it:

- literal step: the 32-byte store at `out_len` needs `out_len + 32 <= out_cap`, implied by the invariant since `avail - i >= 36`; `out_len` and `i` both advance by 32 (or by `tz`), preserving it;
- run step: before writing, `need = run + (avail - (j + 5)) + 32` is checked against `out_cap` and `grow_out` is called if short; this covers the 32-byte fill (`run <= 32`) or `write_bytes(run)`, and re-establishes the invariant for `i = j + 5`;
- scalar tail: a literal writes one byte, within the invariant; a run re-checks `need` as above.

Bytes stored past the final `out_len` (the slack of a 32-byte literal or fill store) lie inside capacity and are overwritten before `out_len` passes them; they are never exposed, because only `set_len(out_len)` publishes length. `out_p`/`out_cap` are refreshed from every `grow_out`, so no stale pointer is used after reallocation. The CRC tile step calls `set_len(out_len)` before slicing `out[crc_at..crc_at + take]`: every byte below `out_len` has been written. On `RunUnfinished` the body sets `set_len(start)`, a shrink to the caller's original length.

## U6, U7: lengths

`grow_out` calls `set_len(cur_len)` with `cur_len` the count of written bytes and `cur_len <= capacity` (the invariant), then `reserve`/`reserve_exact`, which preserve `[..len]`. If `reserve` panics on capacity overflow, the vector's length is already consistent and the guard's `Drop` resets the TLS. The epilogue `set_len(out_len)` publishes exactly the bytes written in `[start..out_len]`, with `[..start]` the caller's prefix (`start = out.len()` at entry; `out.reserve` does not change it).

## U8: the scalar reverse

Same ranges as U4, with `reverse_copy_scalar` for the whole chunk.

## Failure behaviour

On a malformed block (a run with no count byte at end of block) every fused path returns `RunUnfinished` with `out` truncated to `start`, matching `finish`'s contract (`finish_fused` in `src/lib.rs` also truncates on a CRC mismatch). The libbzip2-parity tests in `tests/` and `bwt::tests::miri_fused_postwalk_edges_and_parity` cover the exact error and the untouched prefix (`untouched` in the test).

## Testing state on this head

Miri (`miri_fused_postwalk_edges_and_parity`, `miri_decode_chunk_scalar_splits`) passes; parity with libbzip2 is 18/18 on six corpora at 1, 2 and 4 threads (`build-checks.md`). Miri does not execute the AVX2 kernels with full fidelity, so U4/U5's AVX2 paths rest on the argument above, the differential tests and fuzzing. Fuzz-smoke and mutation testing are still to run, and the independent adversarial review is outstanding.

## Points for the independent reviewer

1. U1's no-leak invariant, and whether to harden it (closure-scoped API or `unsafe fn` contract).
2. U3's dependence on the chain loop for `off == m`, and whether to make it a release `assert!`.
3. The fast loop's run detection at `tz = 30, 31`, which reads `p[i + 32..i + 35]` (bounds) and must find the earliest run start (correctness, covered by parity).
4. The chain loop's termination when a segment is empty and `self.next` never returns to `self.first` (liveness, relying on `room_segments`'s invariants; not memory safety).
