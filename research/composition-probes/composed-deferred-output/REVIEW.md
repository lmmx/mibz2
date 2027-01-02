# Independent Cold Adversarial Review

Reviewer: fresh independent subagent (read-only audit, no edits, no builds/tests executed).
Reviewed ref: `research/composed-deferred-output` at `91f9e561f` (diffs `4f039ccc9..91f9e561f` and
`1da4e7955..91f9e561f` against `0.5.43`).

## Verdict

**`APPROVE_WITH_NOTES`** — zero `CRITICAL` and zero `MAJOR` defects.

## Invariant Audit

| Invariant | Status | Summary |
|---|---|---|
| Memory safety / `unsafe` | PASS | `4f039ccc9..HEAD -- src/` adds/changes **0** `unsafe` lines. `#![forbid(unsafe_code)]` preserved at `src/stream_composed.rs:29`. Full `1da4e7955..HEAD -- src/` diff only moves existing `self.dense.beside` call in `src/open.rs`. |
| No identity gates | PASS | `composed_workers` gates strictly on `cfg!` research features, `forced_plan`, `threads >= 4`, `general_kernels(k)` (AVX2 + PCLMULQDQ), `Quota::Unlimited`, and `phys >= 4`. Zero CPU/vendor/corpus/workload identity checks. |
| Verification before delivery | PASS | Every path (`decode_candidate` step 1 `front_ok`, step 1 non-`front_ok`, step 2 fallback, and `repair_item`) verifies CRC before returning any byte or `DeferredRle`. Failed CRCs drop `out` (zero bytes delivered) and `repair_item` records the error and halts workers. |
| `ready_bytes` accounting & wake-ups | PASS | Init `0`; charged only on in-bounds `publish` (late/out-of-bounds recycles without charging); subtracted with exact immutable `d.output.mem_bytes()` at all four removal sites (false-magic discard, delivery pop, wrong-level pop, `try_next_ready_block`). `wakes(&st, charged, delivered)` uses `delivered >= COALESCE_MIN` (64 KiB) and `saturating_add(charged) >= cap`. Every departing `DeferredRle` (>= 256 KiB) wakes waiting workers immediately at <= 1 wake-all per >= 256 KiB output. |
| Buffer recycling & ownership | PASS | `into_recyclable_buf()` recovers `Vec<u8>` or `d.into_parts().0`; `recycle_out_locked` preserves `POOLED_FROM..=MAX_POOLED_CAP`, `free_out_cap`, and `free_out_bytes_cap`. `read_to_end` swaps `self.cur` only when `buf.is_empty() && buf.capacity() == 0 && self.at == 0`, drains `self.deferred` after `self.cur`, and hands `d.into_parts().0` back via `spent`. |
| Partial `read`/`fill_buf`/`consume`/`read_to_end` & error replay | PASS | `read` drains `self.cur` before `self.deferred`, skips coalescing whenever `!self.cur.is_empty() || self.deferred.is_some()`, checks `replay_failed()` before `buf.is_empty()`. `fill_buf` drains `self.deferred` before fetching the next block. |
| Benchmark validity & honesty | PASS | `disasm_parity.txt` confirms `rustc 1.99.1` (LLVM 23.1.1) and identical SIMD instruction counts between `both-naive` and `both-compact`. `BzReader::parallel` never routes to `Inner::Pool`. |

## Minor Findings & Disposition

1. **`src/stream_composed.rs:1695` — unchecked addition in `consume(amt)`** (matches pre-existing `Inner::Seq`/`Inner::Par` at `src/read.rs:580-581`).
   - **Fixed post-review:** changed to `self.at.saturating_add(amt).min(self.cur.len())`, with a unit test covering `consume(usize::MAX)` and `fill_buf()` error replay.
2. **`src/stream_composed.rs:1665` — per-block `fill_buf` zero-fill of `self.cur` and unpooled `Vec<Run>`** (matches `Inner::Par`).
   - Deferred as safe minor overhead; not changed in this minimal composition.
3. **`CONTRACT.md` hash wording** — timed runs use `FastHash` (64-bit multiply-rotate, matching `examples/ab.rs`), while SHA-256 is used for corpus pinning and untimed `dump` checks.
   - **Fixed post-review:** clarified in `CONTRACT.md`, and untimed SHA-256 `dump` parity verified on key corpora.
4. **Duplicate corpus (`pattern.bz2` == `pattern-gen.bz2`)** — byte-identical (`322d378980...`); `pattern-gen` was dropped from timed runs before execution so it is not double-counted.

## Notes

- `10T sim_cores=10` and `20T sim_cores=20` run oversubscribed on a 4-vCPU VM (`nproc = 4`): valid for route reachability, scheduling, peak RSS, and relative ratios only, never physical 10-core or 20-core wall claims.
- `joined600 T=1` (`both-compact` 55.40 ms vs `both-naive` 49.06 ms) executes untouched `Inner::Seq` code identical between both arms; attributed to VM/code-layout jitter across 20,000 tiny streams and included in the i9 qualification recipe.
- `DeferredRle::mem_bytes()` tracks logical `len` rather than `capacity` (`src/rle.rs`), matching `#4252` and `Expanded`.
- With 5 arms and 12 rounds, rounds `0..9` form two complete balanced forward/reverse cycles plus 2 rotated rounds (`10..11`).
