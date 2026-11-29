# Registration: keep the scanner's `syms` across a stream's end (allocator-fixed-threshold-buffers)

Claim `allocator-fixed-threshold-buffers`; frozen 29 November 2026 before any data (RULES C1a). C2 applies: nothing below changes after data is seen.

**Change.** `src/stream.rs` only, zero `unsafe`: `Scanner::next` peeks the 48-bit end magic with a probe `Bits` and hands `block::read_item_with_scratch` an empty `Vec` at a stream's end, so the caller's 1.80 MiB `syms` survives `Item::End` instead of being freed and regrown on the next stream's first block. Candidate: prototype `d6d53a37` cherry-picked onto master `5bd8e3b9` (branch `build/allocator-syms-end-peek`). Base: master `5bd8e3b9`.

**Prediction.** Under a fixed 128 KiB mmap threshold (the regime of the macOS wheels' allocator), multi-stream decode CPU falls (the explore measured −6.7..−8.6% at t=1 on the old variant); on default glibc it is neutral, since glibc's dynamic threshold already absorbs the free after stream 0. Single-stream inputs never reach the changed branch.

**Builds.** `cargo build --release --example bzcat` at each commit, same rustc (1.99.1), copied out as `bzcat-base` and `bzcat-cand`. Decode: `bzcat T < in > /dev/null` (the shipped `StreamDecoder`).

**Corpora** (built once, deterministically; text source T = `git ls-files '*.md' '*.rs' '*.py' '*.toml'` at `5bd8e3b9`, concatenated in that order, repeated to 51,200,000 bytes):
- `m_small_200`: 200 streams × 32 KiB of T, each `bzip2 -9`, concatenated.
- `m_256k_200`: 200 streams × 256 KiB of T.
- `m_pbzip2_56`: 56 streams × 900,000 B of T (one block per stream, pbzip2's shape).
- `s_text`: the same 51.2 MiB of T as one `bzip2 -9` stream (single-stream guard).
- `s_random`: 8 MiB of `random.Random(0).randbytes`, one stream (single-stream guard).

**Cells.** allocator (a) default glibc, (b) `MALLOC_MMAP_THRESHOLD_=131072`, × 5 corpora × threads t ∈ {1, 4}: 20 cells. (c) a macOS runner: CI has no macOS bench job and adding one is outside this claim; macOS gets correctness only, through CI's macOS build. (b) stands for it.

**Method.** Per cell, 1 discarded warm-up per build, then n = 15 paired rounds, order ABBA-alternating by round, fresh process each. Measure child CPU (`ru_utime + ru_stime` from `os.wait4`), wall and `ru_maxrss`. Output SHA-256 of each build checked once per corpus against `bzip2 -dc`.

**Statistic.** Per cell, CPU ratio cand/base = exp(mean of paired log ratios), with a Student-t interval on the paired log differences.

**Decision rule.** ADOPT iff all hold:
1. **Gain:** at least one (b) multi-stream cell (`m_*`, t = 1 or 4) has its 95% CPU interval wholly below 1.000.
2. **No default-glibc loss:** no (a) cell has a 99% CPU interval wholly above 1.000 (99% for the ten-cell guard family).
3. **Memory:** no cell's median peak-RSS ratio exceeds 1.01.
4. **Exactness:** every output byte-identical; `cargo test` and clippy (`-D warnings`) pass.
5. **CI:** CI's paired `Benchmark` on the PR shows no primary loss (PERFORMANCE-POLICY §2); its default-glibc runner is expected neutral, and is the no-loss guard, not the gain.

Otherwise STOP, with a `dead-ends.tsv` row scoped to the allocators tested.

**Merge timing.** `src/stream.rs` is a performance input of the pending 0.5.20 candidate (`513a321d`), so even on ADOPT the merge waits until `v0.5.20` is published (RELEASING §2a, stabilise the candidate).
