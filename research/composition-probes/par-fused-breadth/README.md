# `par_fused` Production Breadth Screen (`bench-par-fused-breadth-i9`)

- **Claim / investigation:** `decoder-composition--par-fused-10t` (owner direction, 19 December 2026: read back and take `10t_par_fused` to production after verifying breadth per `docs/team/PERFORMANCE-POLICY.md`).
- **Predecessor evidence:** `bench-par-fused-i9` (`par-fused-i9/run-20261219T211146Z`, `origin/evidence fb1a3524`, PR `#3762`): `10t_par_fused` measured `109.08 ms` (`7.69 GB/s`, `86.2 MiB` RSS) vs `150.13 ms` stream (`0.7232 [0.7164, 0.7301]`, RSS `0.8716x`) and `124.45 ms` inmem (`0.8790 [0.8754, 0.8827]`, RSS `0.6156x`) on Wikidata ×4 at 10T unpinned (`jcc32` agrees: `109.46 ms`, `7.66 GB/s`, `MATCH_WITHIN_2PP`).
- **Baseline pin (`BASE_SHA`):** `1bc7994bbf8d980a720881b25e911754998373e9` built with default features (feature `par-fused` off; default-compiled `src/` is identical to pre-`#3762` master).
- **Candidate build:** pinned recipe `HEAD` built with `--features par-fused` (`src/pooled/par_fused.rs`, `#![forbid(unsafe_code)]`, zero new or changed `unsafe`).

## 1. Frozen Question

Does `par_fused` (`pooled::par_fused::decode_into` and `BzReader::parallel_in_memory` backed by `par_fused::Lent`) satisfy `docs/team/PERFORMANCE-POLICY.md` across the policy's primary and secondary corpora (`text`, `runs`, `pattern`, `wikidata` ×1, `wikidata` ×4) and thread counts covering low-thread paths (`1c_1t`, `2c_2t`), 4 cores (`4c_4t` pinned and `all_4t` unpinned), 6 cores (`6c_6t` pinned), 8 cores (`all_8t` unpinned), and 10 cores (`all_10t` unpinned) in both `default` and `jcc32` builds, compared against shipped `stream_default` (`StreamDecoder::new`) and shipped `inmem_default` (`BzReader::parallel_in_memory`) — and at which thread counts should `par_fused` become the default versus keeping the shipped fallback?

## 2. Corpora & Exact Pins

Every corpus is verified by SHA-256 before any measurement. `wikidata_x4` is joined once outside any timed region so every arm reads the identical single file (`fs::read` once into `Arc<[u8]>` before timing starts, eliminating input-duplication RSS skew).

| Corpus | Class (`PERFORMANCE-POLICY.md`) | Source | Compressed SHA-256 | Decoded bytes |
|---|---|---|---|---:|
| `wikidata` | primary | `corpora/wikidata.bz2` | `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` | 209,700,196 |
| `wikidata_x4` | primary | 4× concat of `corpora/wikidata.bz2` | `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e` | 838,800,784 |
| `text` | primary | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2` | `ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed` | 7,937,675 |
| `runs` | secondary | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2` | `24141e111ba46d81122e4186124595690944c27ee40f31cc7c4aca52efd451ec` | 2,500,444 |
| `pattern` | secondary | `research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2` | `bc2b45e48ffe998c4bd21a1a1aa653e27a96f7db55fafe26a8296d14da4acfd3` | 4,900,000 |

## 3. Placements & Arms

Physical core lists are discovered dynamically from `lscpu -e` (one CPU per distinct physical core, zero CPU-model checks):

- `1c_1t`: 1 thread pinned to 1 physical core (low-thread sequential/1T path)
- `2c_2t`: 2 threads pinned to 2 physical cores (low-thread 2T parallel path)
- `4c_4t`: 4 threads pinned to 4 physical cores (4-core pinned / shipped `TRIMMED_AT_FOUR = 3` lazy workers)
- `all_4t`: 4 threads unpinned (4-thread unpinned / shipped eager workers)
- `6c_6t`: 6 threads pinned to 6 physical cores (6-core pinned / shipped `TRIMMED_AT_SIX = 5` lazy workers)
- `all_8t`: 8 threads unpinned (8-core boundary)
- `all_10t`: 10 threads unpinned (10-core peak throughput regime)

`text`, `runs`, `pattern`, and `wikidata` (×1) run on all 7 placements; `wikidata_x4` runs on `4c_4t`, `all_4t`, `6c_6t`, `all_8t`, and `all_10t` (33 cells total).

Four arms per `(build, corpus, placement)` cell, Williams-balanced rotated interleaved order across `ROUNDS=12` paired rounds (+1 warmup), fresh process per sample for exact `VmHWM` peak RSS, in both `default` and `jcc32` (`-C llvm-args=-x86-branches-within-32B-boundaries`) builds:

1. `stream_default` (`BASE_BIN`): `StreamDecoder::new(threads, 4 * threads, Kernels::detect())` drained via `read_block(spent)` (shipped default parallel path).
2. `inmem_default` (`BASE_BIN`): `BzReader::parallel_in_memory(Arc<[u8]>, threads)` drained via `BufRead::fill_buf` (shipped `inmem` path: `pooled::Lent` at 10T unpinned, `BzReader::parallel` elsewhere).
3. `par_fused_into` (`CAND_BIN`, `--features par-fused`): `pooled::par_fused::decode_into(&data, threads, sink)`.
4. `par_fused_inmem` (`CAND_BIN`, `--features par-fused`): `BzReader::parallel_in_memory_as(Arc<[u8]>, threads, Some(threads.saturating_sub(1)))` drained via `BufRead::fill_buf` (`par_fused::Lent` across all `threads` cores including calling thread).

## 4. Frozen Correctness, Malformed-Input & Acceptance Rule (`score_breadth.py`)

Frozen before data under `docs/team/PERFORMANCE-POLICY.md` (§1, §2 rules 1–4 including the 2026-12-14 Wikidata-precedence & RSS rules, §2c, §2d):

1. **§1 Hard correctness gates (any failure → `FAIL`):**
   - Byte-identical SHA-256 on every `(build, corpus, placement, arm)` pre-timing check against `stream_default`, and exact decoded byte count on every timed row.
   - Deterministic malformed-input error parity suite (`--malformed-suite`) run on both `default` and `jcc32` candidate binaries across `text`, `runs`, `pattern`, and `wikidata` at threads `1, 2, 4, 6, 8, 10`: empty input, header/mid-block truncations, bit-flips (header, Huffman, payload, block CRC, combined CRC, EOS magic), trailing garbage, dense false magics (`> MAX_BLOCKS`), and multi-stream corruption (valid stream 1 + corrupt stream 2). Both `par_fused::decode_into` (`Error { kind, block, bit }`) and `par_fused` `BzReader::parallel_in_memory_as` (`io::ErrorKind::InvalidData` + inner `Error` + exact delivered prefix) must match shipped `StreamDecoder` / `decode_parallel` / `BzReader::parallel` 100%.
2. **§2 Performance & RSS scoring (geometric mean of paired ratios + 95% Student-t CI; assessed separately for `par_fused_into` vs `stream_default`, `par_fused_inmem` vs `inmem_default`, and `par_fused_inmem` vs `stream_default`, in both `default` and `jcc32`):**
   - **Rule 1 (Primary gain):** at least one primary cell (`wikidata`, `wikidata_x4`, `text`) has wall 95% CI upper bound `< 1.000`.
   - **Rule 2 (Primary losses, Wikidata first):** no `wikidata` or `wikidata_x4` cell has wall 95% CI lower bound `> 1.000`. Any `text` wall loss beyond noise (`CI_lo > 1.000`) is accepted by rule iff within §2 rule 2's delegated envelope (no Wikidata loss anywhere in the promoted regime, every `text` point estimate `<= 1.05`, some Wikidata cell `>= 5%` faster beyond noise, and its conservative gain `1 - CI_hi >= 3 * max(text_ratio - 1)`).
   - **Rule 3 (Secondary `runs`, `pattern`):** wall point estimate `<= 1.05` accepted; `(1.05, 1.10]` accepted iff a primary gain at that placement is `>= 2×` the loss; `> 1.10` blocks promotion in that regime (keep fallback or escalate to `needs_louis`).
   - **Rule 4 (Peak RSS):** `<= 1.10x` accepted everywhere; `> 1.10x` accepted by rule iff substantial primary gain (`>= 5%` beyond noise), bounded allocation (verified in code: `READY_BYTE_CAP = 32 MiB`, `MAX_POOLED_CAP = 4 MiB`, `free_cap = 4 * cores`), and absolute growth `<= 64 MiB`; otherwise flagged for weighing.
   - **§2d (CPU weighing):** aggregate CPU ratio with 95% CI reported per cell alongside wall ratio.
3. **Actionable promotion decision (emitted by `score_breadth.py`):**
   - `PROMOTE_ALL`: all §1 gates pass and every placement (`1c_1t` through `all_10t`) passes §2 in both `default` and `jcc32` builds.
   - `PROMOTE_SCOPED(<passing_placements>)`: all §1 gates pass and a contiguous high-core suffix (e.g. `>= 4` cores or `>= 2` cores) passes §2 in both builds while lower-thread placements regress; production promotes `par_fused` for the passing regimes and keeps the shipped fallback elsewhere per policy.
   - `HOLD`: §1 fails or primary/secondary regressions block promotion even at high core counts.

## 5. Recipe & Budget

- **Command:** `just bench-par-fused-breadth-i9` / `just submit bench-par-fused-breadth-i9` (`expect=25m`).
- **Validator:** `just validate-bench-par-fused-breadth-i9`.
- **Expected i9 runtime:** ~8–12 minutes (4 builds ~90s, malformed-input suite ~10s, exactness pre-check ~20s, 33 cells × 4 arms × (1 warmup + 12 rounds) × 2 builds ≈ ~5–7 min; well under `PERFORMANCE-POLICY.md` §4a's 30-minute threshold).
