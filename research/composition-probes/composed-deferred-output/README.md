# Composing `#4252` and `#4250`: Deferred Output Inside `ComposedStream`

Investigation: `decoder-composition--composed-deferred-output`  
Base release: `0.5.43` (`1da4e7955de70fcdbbe2e39356bdfddb2004a7ea`)  
Upstream PRs (both unshipped, physical i9 PASS):
- `#4252` (`decoder-composition--safe-deferred-runs`): `d7b9d22d27a2efeaddbdb4d78809c6951e17dc7f`
- `#4250` (`decoder-composition--sparse-block-open-route`): `b2053ff8ef34bebf832a781b0c306a3eefb18adf`

Candidate head (`both`): `f23deaf2cef0fb2f09a37fbd381c59414094124f`

> **Scope boundary:** This investigation is strictly distinct from `#4250` §8's long-stream memory
> investigation (allocator/pool RSS on long `text`, `records`, and `random`). All timings below are
> from a 4-vCPU Linux VM screen (`nproc = 4`, `rustc 1.99.1`), never physical i9-10900K qualification
> claims. `10T` and `20T` runs use `parallel::with_machine` (`sim_cores = 10` / `20`) and run
> oversubscribed on 4 vCPUs for route reachability, scheduling, peak RSS, and relative ratios only.

## 1. Diagnosis: Clean Text Merge, Silent Semantic Regression

Applying `#4250` and `#4252` onto `0.5.43` produces **zero git text conflicts** (`both-naive`), yet
leaves `#4252`'s `DeferredRle` **100% unreachable** on every eligible `ComposedStream` route.

### Exact Reachable Routes (1–20 Workers)

Verified across `0.5.43`, `pr4252`, `pr4250`, `both-naive`, and `both-compact` in
[`route_matrix.txt`](route_matrix.txt):

| Public entry / condition | `0.5.43` / `pr4252` | `pr4250` / `both-naive` | `both-compact` |
|---|---|---|---|
| `BzReader::new` (`1T`) | `Inner::Seq` | `Inner::Seq` (`SeqRouted`, `Cap::SPARSE`) | `Inner::Seq` + `DeferredRle` |
| `BzReader::parallel(_, 2..=3)` (or `<4` phys cores, missing AVX2/PCLMULQDQ, quota-limited, forced) | `Inner::Par` (`StreamDecoder`) | `Inner::Par` (`decode_owned_output` in `both-naive`) | `Inner::Par` + `BlockOutput` / `DeferredRle` |
| `BzReader::parallel(_, 4..=20)` (`threads >= 4`, `phys >= 4`, AVX2+PCLMULQDQ, `Quota::Unlimited`, `!FORCED`) | `Inner::Par` | `Inner::Composed(ComposedStream)`: **all 4 internal paths** call `decode_owned` and store `Done { bytes: Vec<u8> }` | `Inner::Composed(ComposedStream)` + `BlockOutput` / `DeferredRle` |
| `BzReader::parallel_in_memory` | `Inner::Pool` (`par_fused`, `decode_owned`, untouched by both PRs) | `Inner::Pool` when `pool_workers` is `Some`; falls back to `Inner::Composed` at `4..=7T` on `>=8c` shared affinity and `4+T` on `4..=7c` | Same routing; composed fallback carries `BlockOutput` / `DeferredRle` |
| `decode_parallel` | `whole::assemble` / `pooled::par_fused` | `whole::assemble` updated by `#4252` | Same |

In `both-naive`, all four `ComposedStream` paths — sync bypass `repair_item`, step 1 `front_ok`
`RetryFromRuns` fallback, step 1 non-`front_ok` (including all `Cap::SPARSE` blocks), and step 2
`<4096`-bit / `all_bytes` / fallback — call `decode_owned` and materialize full output bytes.

## 2. Compact Ownership & Charging Design (`both-compact`)

Changes are minimal and isolated to `src/lib.rs` (two small `BlockOutput` helpers) and
`src/stream_composed.rs` (`#![forbid(unsafe_code)]` intact; **0** new/changed `unsafe` lines in
`4f039ccc9..HEAD -- src/`; **0** CPU/workload identity gates):

- **`src/lib.rs`**: added `BlockOutput::expanded_len(&self) -> usize` and
  `BlockOutput::into_recyclable_buf(self) -> Vec<u8>`.
- **`src/stream_composed.rs`**:
  - Replaced `Done.bytes: Vec<u8>` with `Done.output: BlockOutput`.
  - Added `DEFERRED_CHUNK: usize = 256 << 10` and `deferred: Option<DeferredRle>` on
    `ComposedStream`.
  - `publish` charges `d.output.mem_bytes()` only on in-bounds insert; out-of-bounds/late outputs
    recycle `d.output.into_recyclable_buf()` without charging.
  - All four removal sites (false-magic discard `front.bit < self.bit`, delivery pop, wrong-level
    pop `c.bit == self.bit`, and `try_next_ready_block`) subtract the exact immutable
    `d.output.mem_bytes()`.
  - `Shared::wakes(&self, st: &State, charged: usize, delivered: usize)` and `wake_after_locked`
    wake waiting workers on `delivered >= COALESCE_MIN`, `ahead * 2 <= self.window`,
    `(st.ready_bytes < cap && st.ready_bytes.saturating_add(charged) >= cap)`, or
    `(self.should_pull(st) && !self.pulling.load(Ordering::Acquire))`. Every departing deferred
    block (`>= 256 KiB`) wakes waiting workers immediately at `<= 1` wake-all per `>= 256 KiB`.
  - `decode_candidate` step 1 `front_ok` wraps verified `out` in `BlockOutput::Expanded(out)`; step
    1 non-`front_ok`, step 2 fallback, and `repair_item` all call `decode_owned_output`. Every path
    verifies CRC before delivering any byte or `DeferredRle`.
  - `read`, `fill_buf`, `consume`, and `read_to_end` drain `self.cur` before expanding
    `self.deferred` directly into caller buffers; coalescing is skipped whenever
    `!self.cur.is_empty() || self.deferred.is_some()`. `replay_failed()` is checked before
    `buf.is_empty()` in `read` and at entry of `read_to_end`.
  - Post-review fix (`f23deaf2c`): `self.at = self.at.saturating_add(amt).min(self.cur.len())` in
    `consume`, plus unit assertions for `fill_buf()` error replay and `consume(usize::MAX)`.

## 3. Five-Arm VM Screen Results (12 Interleaved Rounds/Cell)

All 68 fast cells × 12 rounds and 6 slow cells × 2 rounds completed with **zero hash mismatches**.
Timed runs use `FastHash` (matching `examples/ab.rs`); corpus pinning and untimed `dump` checks use
SHA-256. Disassembly parity ([`disasm_parity.txt`](disasm_parity.txt)) confirms `rustc 1.99.1`
(LLVM 23.1.1) and identical SIMD instruction counts between `both-naive` and `both-compact`
(`%ymm 4962, vpshufb 61, pclmul 36, pext 95, vpmovmskb 97, shlx 189`).

### Real 4-Core `BzReader::parallel(4)` (`read` 64 KiB, vs `0.5.43`)

| Corpus | `0.5.43` wall / RSS | `pr4252` ratio / RSS | `pr4250` ratio / RSS | `both-naive` ratio / RSS | **`both-compact` wall / ratio [95% CI] / RSS (ratio)** |
|---|---:|---:|---:|---:|---:|
| `onebyte` | 63.96 ms / 50.1 MiB | 0.247 / 10.6 MiB | 0.829 / 43.3 MiB | 0.761 / 43.4 MiB | **8.24 ms / 0.123 [0.113, 0.133] / 10.6 MiB (0.212)** |
| `onebyte-x8` | 182.35 ms / 301.9 MiB | 0.240 / 30.7 MiB | 0.838 / 192.6 MiB | 0.877 / 173.6 MiB | **42.98 ms / 0.224 [0.181, 0.278] / 20.4 MiB (0.067)** |
| `runs` | 41.72 ms / 29.9 MiB | 0.424 / 10.6 MiB | 0.809 / 26.4 MiB | 0.794 / 26.4 MiB | **15.20 ms / 0.381 [0.323, 0.450] / 10.6 MiB (0.355)** |
| `runs4k` | 26.36 ms / 16.3 MiB | 0.540 / 10.6 MiB | 0.852 / 13.4 MiB | 0.835 / 13.5 MiB | **12.73 ms / 0.500 [0.428, 0.583] / 10.6 MiB (0.650)** |
| `mixed-text-runs` | 63.29 ms / 43.3 MiB | 0.620 / 18.3 MiB | 0.834 / 35.0 MiB | 0.790 / 33.6 MiB | **32.50 ms / 0.519 [0.477, 0.565] / 20.6 MiB (0.414)** |
| `mixed-intrablock` | 7.85 ms / 10.7 MiB | 0.718 / 10.6 MiB | 1.146 / 12.3 MiB | 1.013 / 11.9 MiB | **4.26 ms / 0.560 [0.514, 0.610] / 10.6 MiB (0.984)** |
| `wikidata` | 156.93 ms / 32.4 MiB | 1.075 / 32.5 MiB | 0.736 / 34.0 MiB | 0.729 / 32.7 MiB | **121.21 ms / 0.745 [0.674, 0.822] / 33.9 MiB (1.046)** |
| `text` | 101.56 ms / 49.0 MiB | 0.940 / 48.0 MiB | 0.787 / 51.5 MiB | 0.762 / 50.3 MiB | **80.97 ms / 0.775 [0.730, 0.824] / 51.2 MiB (1.045)** |
| `pattern` | 46.61 ms / 26.0 MiB | 1.030 / 25.9 MiB | 0.300 / 17.9 MiB | 0.299 / 17.6 MiB | **14.24 ms / 0.299 [0.276, 0.325] / 18.0 MiB (0.700)** |
| `joined600` | 220.91 ms / 10.6 MiB | 1.123 / 10.6 MiB | 0.576 / 10.6 MiB | 0.561 / 10.6 MiB | **134.68 ms / 0.581 [0.529, 0.638] / 10.6 MiB (1.000)** |
| `short63` | 39.71 ms / 26.6 MiB | 1.030 / 26.5 MiB | 0.845 / 23.6 MiB | 0.844 / 23.7 MiB | **33.18 ms / 0.849 [0.784, 0.919] / 23.7 MiB (0.894)** |

`fill_buf` at `T=4` matches: `onebyte-x8` drops from `169.61 ms / 295.9 MiB` (`0.5.43`) and
`139.00 ms / 167.6 MiB` (`both-naive`) to **`40.48 ms (0.238) / 20.6 MiB (0.070)`** (`both-compact`),
while `wikidata` holds **`113.52 ms / 0.761 [0.686, 0.845]`**. Oversubscribed `T=10 sim` `read` on
`wikidata` is **`0.929 [0.874, 0.988]`**, `joined600` **`0.404 [0.369, 0.442]`**, `onebyte-x8`
**`0.223 [0.193, 0.258]` / `24.4 MiB (0.072)`**. Full 68-cell tables are in
[`summary_vs_0543.md`](summary_vs_0543.md), [`summary_vs_4252.md`](summary_vs_4252.md),
[`summary_vs_4250.md`](summary_vs_4250.md), and [`summary_vs_naive.md`](summary_vs_naive.md).

### Slow Reader Pacing (`64 KiB + 1 ms sleep`, `n = 2`)

On `onebyte-x8` (320 MB decoded; [`summary_slow_vs_0543.md`](summary_slow_vs_0543.md)):

| Threads | `0.5.43` RSS / CPU | `both-naive` RSS / CPU | `pr4252` RSS / CPU | **`both-compact` RSS (ratio) / CPU (ratio)** |
|---|---:|---:|---:|---:|
| `T=4` (real 4c) | 295.2 MiB / 768.81 ms | 279.3 MiB / 702.28 ms | 32.8 MiB / 344.28 ms | **21.6 MiB (0.073) / 305.27 ms (0.398)** |
| `T=10` (oversub. sim) | 358.5 MiB / 788.99 ms | 313.4 MiB / 676.29 ms | 47.8 MiB / 350.90 ms | **22.1 MiB (0.062) / 314.95 ms (0.399)** |
| `T=20` (oversub. sim) | 329.6 MiB / 822.56 ms | 314.3 MiB / 717.09 ms | 37.9 MiB / 343.14 ms | **25.1 MiB (0.076) / 323.37 ms (0.394)** |

### Cross-Arm Regression Scan (All 68 Fast Cells)

- vs `pr4250`: **34 faster** beyond 95% CI; **1 slower** (`joined600 T=1 read`, `1.086 [1.031, 1.143]`,
  untouched `Inner::Seq` code across 20,000 tiny streams — included in the i9 recipe).
- vs `pr4252`: **32 faster** beyond 95% CI; **2 slower** at oversubscribed `T=10 sim` (`records`
  `1.080 [1.007, 1.159]`, `text` `1.125 [1.056, 1.198]`), both still slightly faster than `pr4250`
  itself (`records` 170.34 vs 173.86 ms; `text` 110.46 vs 115.09 ms).
- vs `both-naive`: **25 faster** beyond 95% CI; **0** `ComposedStream` regressions.

## 4. Verification, Review & Reproducibility

- **Unit & integration tests:**
  - Pre-post-review (`91f9e561f`): `cargo test --lib` 431 passed, 0 failed, 7 ignored;
    `high_expansion` 5/5, `cpu_identity` 4/4, `reader_panic` 1/1, `service_default` 4/4;
    `cargo clippy --lib --tests -- -D warnings` clean.
  - Post-review (`f23deaf2c`): `stream_composed` 11/11, `high_expansion` 5/5, `cpu_identity` 4/4,
    `cargo clippy --lib --tests -- -D warnings` clean.
- **Full SHA-256 `dump` parity (`0.5.43` vs `both-compact` at `T=4`, [`sha256_dump_parity.txt`](sha256_dump_parity.txt)):**
  - `wikidata`: `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`
  - `onebyte-x8`: `b699bfba8e40814830797c68f3ea810e5d8346f8eb34e75dc0235560225d037c`
  - `runs4k`: `ea9295ba426fc6d362acd65b095544fabdf4a8a71d5e835078cb841c222d826f`
  - `mixed-text-runs`: `c417062c6a0403c799be71df59da84400e40a4e48172090d129230cdf1befb45`
  - `mixed-intrablock`: `2a3650165b359f32081c3c7bcdcf08869190d6891c7ca75c2e8e7185e4e0d531`
  - `pattern`: `a1aeba031f968749292b7d098939867e5274c0586becf6df286449981bca87ae`
- **Cold adversarial review ([`REVIEW.md`](REVIEW.md)):** **`APPROVE_WITH_NOTES`** (0 `CRITICAL`,
  0 `MAJOR`, 4 `MINOR`). Two minor items fixed (`consume` `saturating_add` + `fill_buf` error-replay
  assertions; `CONTRACT.md` hash wording). Two safe minor items deferred (matching `Inner::Par`):
  `fill_buf` zero-fill of `self.cur` (up to 256 KiB per new deferred block) and unpooled `Vec<Run>`.
- **Miri:** **not run** — only `stable` and `1.99.1` toolchains are installed in this VM (no nightly
  or Miri component).
- **Duplicate corpus note:** `pattern.bz2` and `pattern-gen.bz2` are byte-identical
  (`322d3789804a350f26b9c1f02b5f861fa04773dbd7f2b30f7b59b78ef9a5b7d1`); `pattern-gen` was excluded
  before timing to avoid double-counting.

## 5. Follow-On Finding: `Cap::SPARSE` Double Open Walk

`ranks::accept` (`src/runs/ranks.rs`) and `split16::try_front_split16_compact` (`src/runs/split16.rs`)
both reject `Cap::SPARSE`. On far-expanding `Cap::SPARSE` blocks, `OpenCells::invert_and_unrle_runs`
(`src/open.rs:2951`) hits `end + (raw_n - raw) > 2 * raw_n` in `PageSettlement::settle`
(`src/open/out_tail_tour.rs:289`) and returns `RetryFromRuns` -> `NotHandled`, so
`decode_owned_output` (`src/lib.rs:1200`) calls `invert_runs` (building and walking Open a **second**
time) before `unrle_in_place_or_defer`. Even with this double walk, `both-compact` beats `pr4252`'s
`Segmented` route on `onebyte` (`T=1`: `0.633 [0.539, 0.745]`; `T=4`: `0.496 [0.468, 0.526]`;
`T=10 sim`: `0.460 [0.432, 0.490]`). `src/open.rs` was left untouched to minimize change risk;
avoiding the second walk is a clean optional follow-on.

## 6. Prepared Qualification (Not Queued)

- Recipe: [`bench/cooperative/bench-composed-deferred-i9.json`](../../../bench/cooperative/bench-composed-deferred-i9.json) (`schema: 2`, `"queued": false`)
- Scorer / validator: [`i9/score.py`](i9/score.py), [`i9/validate.py`](i9/validate.py)
- Justfile helper: [`.just/composed-deferred-i9.just`](../../../.just/composed-deferred-i9.just)
- **Not appended to `bench/workstation-queue.txt`**, because both `#4252` (`d7b9d22d2`) and `#4250`
  (`b2053ff8e`) remain unshipped and `#4250` has open `needs_louis` decisions on CPU time (policy
  §2d) and long-stream peak RSS (§8).
