# 0.5.35 gate (b), second registration: every public decode API against 0.5.34, registered before data

Owner decision, 21 December 2026 (claim `release-0-5-35`, PR #3858), after the first gate (b)
run's VALID FAIL (`bench-release-0535-apis`, #3866,
`frontier/deltas/2026-12-21-release-0535-gate-b-readback.md`): take every speedup that measures as
one, route by route.

- **Pooled routes keep S\***: retained ranks (R), the AVX2 bm8 narrow elimination (B), the
  settle-v6 RLE1 and CRC settle (S) and the AVX2 magic block scan (M), on worker-kernel-stack.
  The lent in-memory reader gained 5.1% in the first run (x4 0.9493 [0.9099, 0.9904]).
- **`decode_parallel` gets its 0.5.34 direct route back**: every Open block is captured as a
  Program for the deferred interval tour. Replacing that with R+B+S cost 5.3% (x4 1.0533
  [1.0344, 1.0726]). `src/placed/contiguous.rs` and `src/open/out_tail_tour/program.rs` are again
  byte-identical to master's (0.5.34's route), and the test-only `witness::Forced` switch is gone.
- **What composes with the tour** (route check, `tests/kernel_routes.rs`, Wikidata x1 at the i9's
  10T cell): B builds all 233 Open blocks' inverse BWT (bm8 233) and M finds the block boundaries
  (190 AVX2 stripes). R is skipped on all 233 (`RankSkipProgram`): Program capture needs the
  run-length metadata that retained ranks replace. S does not run either: `Program::emit` checks
  its CRC per 32 KiB tile with `crc::update_with`, not the walk settle, so settle-v6 has nothing to
  settle there. Wiring settle-v6 into Program emit would be new, unmeasured code under B5, outside
  this release; it is recorded as a follow-up, not attempted.

The pooled and streaming routes are unchanged from the first run's head (8f0c0224): the decoder
tree differs only in the files above and `src/parallel.rs` (the `Forced` lines removed).

## Run

`bench-release-0535-apis-r2` (`.just/bench.just`): `bench-release-0535-apis` unchanged except for
its name, its work directory and the judge's required-gain list. The candidate is the recipe
checkout's own HEAD (the unpinned queue row on the release branch; the signal supplies the SHA).
The base is `v0.5.34` (`49ca845b67fec72065650803fb8a789e8b0ddab6`). The same eight arms, the same
eight corpora (Wikidata x1 and x4, text, records, random, pattern, onebyte, runs), 10 unrestricted
threads, 12 paired rounds of the release build, byte parity on every run, VOID for anything
missing.

## Frozen decision rule

`bench/release_apis.py judge --require-gain mibz2-inmem-lent`:

1. **Every API**, as in 0.5.34 and the first run: each API is judged by §3.5's rule
   (`release_preflight.judge_runs`) once on Wikidata x1, text and the secondary corpora, and once
   on Wikidata x4 alone as a primary. A Wikidata loss is a 95% interval wholly above 1. That is
   the owner's bar for `decode_parallel` (fresh buffers) and for the streaming reader: no
   regression beyond the CI. It also holds file to file through `decode_parallel`
   (`mibz2-file-whole`), which failed in the first run. Text, secondary and RSS trade-offs follow
   PERFORMANCE-POLICY §2 unchanged.
2. **Required gain (owner bar):** the lent in-memory reader (`mibz2-inmem-lent`,
   `BzReader::parallel_in_memory` through `fill_buf`) must show a Wikidata x4 paired wall ratio
   wholly below 1 (upper 95% bound < 1). A valid run without it is a FAIL naming the arm, never
   VOID. The streaming reader no longer needs a gain: it is bound by its sequential block scan, so
   worker kernels cannot show there.
3. **Verdicts:** PASS merges and publishes following RELEASING (the §5c sweep's readback, the
   §3.5 preflight, the release chain). FAIL is recorded and the release PR stays open with the
   reason. VOID is repaired under the existing rule. Nothing is re-run to chase a pass.

The changelog reports each route's measured Wikidata x4 figure from this run.

## What each route executes

| API | buffers | R | B | S | M |
|---|---|---|---|---|---|
| `BzReader::parallel_in_memory`, read and lent | recycled (`par_fused` pool) | yes | yes | yes | yes |
| `BzReader::parallel` (streaming) | recycled worker buffers | yes | yes | yes | not applicable (sequential scanner) |
| `decode_parallel` | **fresh** output per call | no (Program capture) | yes | no (Program emit's own CRC) | yes |

## Prediction, recorded before the data

- **Lent in-memory reader:** the same code as the first run's head. It should repeat about
  0.95 (0.94–0.97). Its first interval's upper bound was 0.9904, so a pass is likely but not
  certain.
- **Streaming reader:** the same code; read should again sit near 1.00 (0.98–1.02), inside the
  no-loss bar.
- **`decode_parallel`:** 0.5.34's route plus B, M and worker-kernel-stack on the Program blocks'
  construction. The prediction is 0.97–1.01: no loss, perhaps a small gain from bm8 and the magic
  scan. A loss beyond the CI would point at worker-kernel-stack or bm8 on the Program path, not at
  the tour.
- Byte parity on every corpus, and RSS within 0.5.34's envelope.
