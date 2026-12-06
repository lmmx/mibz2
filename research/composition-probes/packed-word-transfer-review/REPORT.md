# #2396: repaired dependency validated; physical wall transfer pending

**Outcome:** #2396 is ready for the next bounded screen-registration step at repaired source
pin `f6922c9379fd072654de87416ab2e99fdfb79f4a`. Physical i9 elapsed-wall benefit is **unknown**.
No workstation job was submitted, no held queue was edited, and no historical verdict changed.
The existing `composition-i9-transfer-screen` holder owns #2391/#2392's recipe/queue surfaces;
this contribution supplies #2396's exact pair and independent validation, not a duplicate run.

## Independent safety readback

#2396's library and decoder modules enforce `forbid(unsafe_code)`. That is not a transitive
memory-safety guarantee: `Cargo.toml` links `research/fused-scan-mtf`, and
`stream_open.rs::StreamOpenSink::flush_chunk` delegates to `V2MaximalSink::flush_chunk` in
ColumnDirect/KeepMaxRuns and DirectOpenPass1 modes. The latter's runtime AVX2 path can reach
`V2MaximalSink::flush_chunk_column_avx2`. `pipeline.rs::FusedWorker` also owns a ForceColumn
fallback sink. Thus the #2404 allocation repair is a real prerequisite for this composition,
not merely an issue confined to #2391/#2392.

At the repaired pin, the column loop calls `ensure_capacity(&mut self.ll, max_len + 16)`
before acquiring its raw output pointer. For `len <= capacity < min_cap`, `min_cap - len`
is defined and reserve establishes `capacity >= min_cap`; the unconditional assertion
reinforces the bound. Existing append checks bound writes by `max_len`; the pointer is not
retained across a later reallocation. The independently reviewed #2404 allocation proof,
Miri five-test result, generated-state sweep and killed restoration mutations are recorded in
`frontier/deltas/2026-12-03-research-ll-reserve-overflow-review.md`. They are reused, not rerun
or represented as a fresh full audit of unchanged SIMD kernels.

The #2396 subtree is byte-identical between `1029ac26079198a3c43dce31d9957bbddeb0430e`
and `f6922c9379fd072654de87416ab2e99fdfb79f4a` (empty path-scoped git diff). Its dependency
changed, so previously built #2396 binaries are not the reviewed composite pin. Rebuild both
candidate and baseline together at the repaired pin. The old CPU data remains historical
research evidence; it is neither UB-free proof for every input nor a new wall-time result.

#2398 is separate: its own `direct_mtf.rs` had the analogous capacity-relative reserve at
`bb923006952dff2b007d4e68684ea830766f2f81`, outside #2404's four-site patch. The independent
#2406 B5/B6 hold and exact repair obligation remain in force. This review does not resolve
that flag or imply that #2404 repaired #2398. Its safe CoDense subset can be reconsidered only
with explicit dependency/route isolation or the reviewed repaired composition.

## New validation

- #2396 release suite: **10/10 pass**, including all-arm small corpora, malformed error parity,
  RLE1 boundaries, chimeras, adversarial fixtures, prepared Track A and queue boundary tests.
- Additional safe executable in this directory: **24/24 byte-exact comparisons**, two fixed
  arms (`C2_co12_s16_s8`, `P1_full_k8_s32_w8`) × 1/4/8/12 threads × three fixtures. It compares
  complete bytes against the original and independently checks shipped decode. Fixtures cover
  concatenated level 1→2→9→1→9 column-heavy streams (5 MB), Open-to-text chimeras, and
  RLE-dense Open (4.5 MB). The level sequence tests worker scratch reuse; higher counts test
  ordered parallel output with SafeF4. Results include decoded hashes. These are untimed tests,
  not physical scaling evidence or an exhaustive proof for all inputs.
- Toolchain and AVX2/BMI capabilities: `results/environment.txt`. Exact commands and raw
  outputs: `results/probe-tests.txt`, `results/concurrency-build.txt`,
  `results/concurrency-parity.tsv`, `results/clippy.txt`. No new unsafe is introduced.

Reproduce from repository root with the pinned Rust toolchain:

```sh
cargo test --release --manifest-path research/composition-probes/packed-word-direct-slab-open/Cargo.toml
cargo run --release --manifest-path research/composition-probes/packed-word-transfer-review/Cargo.toml
cargo clippy --release --manifest-path research/composition-probes/packed-word-transfer-review/Cargo.toml --all-targets -- -D warnings
```

## Exact next action

Carry `registration.md` into the already-held composition screen's input review. It fixes
P1 versus its own C2, repaired code, output semantics, primary 1/4/8/12 grid, guard coverage,
wall-time decision and no-repeat rule. The present #2396 CLI does **not** expose an arbitrary
thread-count `--screen` mode: Track B uses thread CPU and Track C is fixed at 2T. Its public
`decode_seq_sink` / `decode_parallel_vec` APIs are sufficient for a small adapter in the
existing screen, using exactly the output contract stated in the registration. Do not treat
`callgrind-one`, CPU-derived GB/s, or fixed-2T Track C as this physical screen.

The current external dependency is the live `composition-i9-transfer-screen` hold. Its holder
may include this pair only by freezing a combined pin, input hashes, rounds and duration before
data, retaining independent review where required; otherwise the first eligible participant
acquires the released queue/recipe scope and registers a small follow-up under the same C5/C6
machinery. Check that the existing run has not already covered the exact pair before queueing.
The continuation carries the source pin and this next action. No routine owner approval is
needed. A queued run remains incomplete until its archived digest, parity, validity and
wall-time verdicts have been read and recorded.
