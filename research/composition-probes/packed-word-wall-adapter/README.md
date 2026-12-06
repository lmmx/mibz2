# Packed-word elapsed wall adapter

Physical i9 performance is **unknown**. This safe executable is the missing
#2396 P1/C2 adapter for the existing `bench-composition-transfer` machinery;
it changes no decoder and does not run or queue the held screen.

It accepts that driver's flag/value interface and emits the same `PARITY` and
`RUN` TSV rows. The fixed arms are `ship`, `pw:par:C2_co12_s16_s8` (matched
control), and `pw:par:P1_full_k8_s32_w8` (candidate). At 1 thread both research
arms use the sequential sink; above 1 they use the barrier pool and SafeF4
finder. Complete output is copied into the same reused vector, as in #2408.
`Instant` encloses decoder construction, scanner, workers, ordered delivery and
scratch destruction; file I/O, digest checks and reusable-output allocation and
destruction are outside the measurement. No CPU proxy is used for the samples.
See [registration.md](registration.md) for the exact contract and budget.

Build from this repository, with the root pinned toolchain:

```sh
cargo build --locked --release --manifest-path research/composition-probes/packed-word-wall-adapter/Cargo.toml
python3 research/composition-probes/packed-word-wall-adapter/test_cli.py research/composition-probes/packed-word-wall-adapter/target/release/packed-word-wall-adapter
```

The executable accepts `--corpus NAME --file INPUT.bz2 --sha256 RAW_SHA256
--raw-bytes N --threads T --rounds R --offset O --arms ARMS`. `--rounds 0`
performs only complete-output parity; `--settle-ms` optionally delays before
each timed sample, outside timing (default 0, must be frozen by the physical
registration). Offset rotates arm ordering; all arms are checked before any
RUN row. Input, decode or parity failure exits nonzero with no success verdict.
Each physical cell should be a fresh process as in the existing screen.

## Verified scope

The release executable passed 36 complete-output checks (ship/C2/P1, three
fixtures, 1/4/8/12 threads), 18 smoke-row/rotation checks and 13 fail-closed
checks, including truncated input and an incorrect oracle. The fixtures cover
text-like bytes, dense RLE1 and concatenated levels 1/2/9. The prior review's
24 mixed-level/chimeric/Open-RLE checks and #2396's full ten-test suite remain
separate evidence, not newly repeated here. New code forbids unsafe Rust;
#2404 remains the transitive allocation repair prerequisite. Clippy with
warnings denied, cargo fmt and Python ruff passed.

`results/cli.txt` retains the smoke rows explicitly as VM interface checks,
never target evidence. `results/MANIFEST.sha256` binds the adapter, checks and
record; `results/environment.txt` identifies source, toolchain and binary.

## Exact next action

The ordinary run holder can add this executable/pair to the existing screen,
or freeze a short follow-up if that screen's contract/budget is already full.
No additional production port is needed. Use the previous
`packed-word-transfer-review/registration.md` prospective primary/guard grid
with 8/10T knee coverage, #2408's input materialisation and paired statistics,
and preserve independent attribution. Freeze the final executable source,
input hashes, rounds, placement, settle and 10–15 minute expected duration
before ready signalling. Supported primary wall harm vetoes a port; missing
or invalid primary coverage is inconclusive. Preserve #2398's separate hold.

Queue ownership, green exact ready pin, bundle digest readback and final
physical verdict are still outstanding. This adapter creates no alternative
queue, runner, statistics framework or owner action.
