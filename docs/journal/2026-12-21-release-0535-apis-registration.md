# 0.5.35 gate (b): every public decode API against 0.5.34, registered before data

Owner direction, 21 December 2026 (claim `release-0-5-35`, PR #3858). 0.5.35 makes S* (the
composition `bench-factorial-v5-i9` selected) the default decoder path:

- retained ranks (R);
- the AVX2 bm8 narrow elimination (B);
- the settle-v6 RLE1 and CRC settle (S);
- the AVX2 magic block scan (M);

all on worker-kernel-stack. Gate (a), the factorial's guardrails, is satisfied
(`bench-factorial-sstar-guardrail-followup-i9`, RESOLVED_PASS, #3863). This is gate (b): a paired
fresh-process run of each shipped API against 0.5.34 on the i9.

## Run

`bench-release-0535-apis` (`.just/bench.just`). It is 0.5.34's per-API comparison
(`2026-12-20-release-0534-apis-registration.md`) with only these changes:

- **Candidate:** the recipe checkout's own HEAD. The queue row pins the release branch head once its
  checks are green, and the recipe refuses a checkout whose `src`, `Cargo.toml` or `Cargo.lock`
  differ from HEAD.
- **Base:** `v0.5.34` (`49ca845b67fec72065650803fb8a789e8b0ddab6`), built from its own worktree
  under the candidate's harness. The 0.5.34 base-harness patch for `with_general_from` is not
  needed: v0.5.34 has the general dispatch.
- **The rest is unchanged:** the same arms, the eight registered corpora (Wikidata x1 and x4,
  text, records, random, pattern, onebyte and runs), 10 unrestricted threads, 12 paired rounds
  of the release build (no jcc32 build, as in 0.5.34), byte parity on every run, and VOID for anything missing.

## Frozen decision rule

`bench/release_apis.py judge --require-gain mibz2-inmem-lent,mibz2`:

1. **Every API, as in 0.5.34:** each API (`decode_parallel`, the in-memory reader read and lent,
   the streaming reader read and lent, and file to file on each route) is judged by §3.5's rule
   (`release_preflight.judge_runs`). It is judged once on Wikidata x1, text and the secondary
   corpora, and once on Wikidata x4 alone as a primary. A Wikidata loss is a 95% interval wholly
   above 1 (`primary_tradeoff`: `lo > 1`). That covers the owner's bar for `decode_parallel`
   (fresh buffers): no regression beyond the CI. Text, secondary and RSS trade-offs follow
   PERFORMANCE-POLICY §2 unchanged.
2. **Required gains (owner bar):** the lent in-memory reader (`mibz2-inmem-lent`,
   `BzReader::parallel_in_memory` through `fill_buf`) and the streaming reader (`mibz2`,
   `BzReader::parallel`, read: Python's `mibz2.open`) must each show a Wikidata x4 paired wall
   ratio wholly below 1 (upper 95% bound < 1). A valid run that lacks either gain is a FAIL that
   names the arm. It is never VOID.
3. **Verdicts:** PASS publishes, following RELEASING after the merge (the §5c sweep, then the
   §3.5 preflight and the release chain). FAIL is recorded, and the release PR stays open with the
   reason. VOID is repaired under the existing rule and never re-run to chase a pass.

The changelog reports each route's measured Wikidata x4 figure from this run.

## What each route executes (route check, `tests/kernel_routes.rs`)

| API | buffers | R | B | S | M |
|---|---|---|---|---|---|
| `BzReader::parallel_in_memory`, lent | recycled (`par_fused` pool) | yes | yes | yes | yes |
| `BzReader::parallel` (streaming) | recycled worker buffers | yes | yes | yes | not applicable (owner decision, 21 December 2026: the sequential scanner finds blocks, so there is no magic scan) |
| `decode_parallel` | **fresh** output per call | yes | yes | yes | yes |

## Prediction, recorded before the data

- **Lent in-memory reader:** this is the factorial's own engine, with the same recycled buffers. It
  should show close to the factorial's −4.1% (default) on Wikidata x4. The prediction is 0.955–0.975,
  a gain beyond noise.
- **Streaming reader:** R, B and S without M, on recycled worker buffers behind a sequential
  scanner. The prediction is a smaller gain, 0.97–0.99. It is the arm likeliest to miss its
  required gain, because the scanner, not the workers, can bound its wall time at 10 threads.
- **`decode_parallel`:** genuinely uncertain. The route gives up 0.5.33's deferred interval
  tour (about 9% of its API time then) for R and S, and writes into fresh buffers, where
  worker-kernel-stack's transfer test found no transfer (0.9933 [0.9809, 1.0059]). The
  prediction is 0.98–1.03. A loss wholly above 1 fails the release, and would point at restoring
  Program capture on that route rather than at the kernels.
- No change in byte parity, and RSS within 0.5.34's envelope.
