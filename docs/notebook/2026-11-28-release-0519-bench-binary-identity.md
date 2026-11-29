# v0.5.19 candidate vs v0.5.18: the benchmarked binary differs in one function

**Date:** 2026-11-28
**Question (explore, falsifying the top claim's premise):** the v0.5.19 paired CI Benchmark (run 46192094620, delta `2026-11-28-release-0-5-19-ci-bench`) flagged three slower cells with intervals excluding 1: `wikidata` 1T +1.8% (+0.3, +3.2), `onebyte` 4T +4.2%, `random` 2T +1.7%. `release-0-5-19` treats them as chance ("about one flag in five"). Could any of them be real, i.e. caused by the code that differs?

**Method:** I built `examples/ab` (the binary both the CI Benchmark and the §3.5 i9 preflight time, `mibz2@<sha>` arms) at v0.5.18 (`edf2ceaf`) and at the pinned candidate (`00df0ba3`). Both builds used the release profile (fat LTO, `codegen-units = 1`) and rustc 1.99.1, with no RUSTFLAGS, as `bench.yml` builds it. Then I compared:
1. every defined text symbol's size and its address modulo 32 and 64 (`nm -S`);
2. every function's instruction stream, disassembled without addresses or raw bytes, with numeric immediates and displacements stripped (`objdump -d --no-addresses --no-show-raw-insn`);
3. the section layout (`readelf -SW`).

## Result

| | v0.5.18 | candidate |
|---|---|---|
| text symbols | 1,600 | 1,600 (same names) |
| symbols whose size differs | — | **1**: `ReadSource<File>::view`, 730 → 855 B |
| symbols whose 32 B or 64 B phase differs | — | **0** |
| functions whose normalized instruction stream differs | — | **1** (`view`, 191 → 224 lines) |
| `.text` size | 0x195ed6 | 0x195f56 (+128 B; later functions shift by 0 or 128 B) |
| `.rodata` (decode tables) | 0x9740, 0x197f8 | identical address and size |
| `.data.rel.ro` / `.data` / `.bss` | shifted by 0x1080 | 64 B phase kept |

`src/python.rs` (+1,354 lines, #1397) is `cfg(feature = "python")` and is not in `ab`. `BzReader::read_to_end`, `read_to_string`, `fill_buf` and `consume` (#1398) are never called on `ab`'s timed path: `drain` loops on `Read::read` with a 4 MiB buffer. The new code is either compiled out or not executed. The single executed change is `ReadSource::view`'s first refill: `vec![0u8; CHUNK]` (calloc, untouched pages stay unfaulted) replaces `Vec::new()` + `resize(CHUNK, 0)` (a 4 MiB memset). It happens once per decode, since later refills keep capacity and take the old `resize` path. The per-call fast path (the `while` condition) is unchanged.

## What this means

- **The faster short-input cells have a cause.** `runs` 1T −14.6%, `onebyte` 1T −10.0% (RSS −12%) and `pattern` 1T −8.4% (RSS −25%) are inputs smaller than one 4 MiB chunk, where the memset dominated. These are #1398's `ReadSource` effect, as its own notes predicted.
- **The slower cells have no code cause.** On `wikidata` (12 MB, several chunks), the change removes one 4 MiB memset per decode. That is well under a millisecond, against a 1T decode of about 1.4 s on the i9 (jcc verdict, `1.3802 s`), so of order −0.01%. No function moved its alignment, and no hot kernel changed a byte of instruction stream. A +1.8% slowdown on `wikidata` 1T, or a slowdown on `random` 2T (multi-chunk), cannot come from the differing code. Code layout is also ruled out: the jcc-aligned-release verdict showed this decoder's sensitivity is to 32 B branch placement, and no 32 B phase changed. The `onebyte` 4T flag sits on a 51-byte input, where a 4-thread decode is thread start-up. These cells are runner noise or chance.
- **Prediction for the §3.5 i9 preflight (frozen here before its bundle returns):** `wikidata` and `text` at every thread count within noise of 1.000, with no disjoint regression attributable to code. A disjoint `wikidata` slowdown would point at the host (thermal state, frequency, background load), not the candidate. The right response would be a host check under RELEASING's own rules, not a code hunt.
- **What the preflight cannot see:** the gate times the default Rust decode path, so it neither measures nor protects #1397 (Python `rt` mode, `BZ2Decompressor`) or #1398's `read_to_end` gains. Their release-note numbers must come from their own PRs' paired evidence, quoted as such.

## Reproduce

```
git worktree add base edf2ceaf && git worktree add cand 00df0ba3
(cd base && CARGO_TARGET_DIR=../t-base cargo build --release --example ab)
(cd cand && CARGO_TARGET_DIR=../t-cand cargo build --release --example ab)
nm -S --defined-only t-*/release/examples/ab        # sizes, address mod 32/64
objdump -d --no-show-raw-insn --no-addresses -j .text t-*/release/examples/ab \
  | sed -E 's/0x[0-9a-f]+//g; s/\b[0-9a-f]{5,}\b//g'  # per-function diff
```

Caveat: built on this VM's toolchain (rustc 1.99.1, x86-64 default target, glibc linker), not on the runner or the i9. Both build with the same pinned toolchain and no target-cpu, so the codegen should match, but I did not check the runner's own artifact.
