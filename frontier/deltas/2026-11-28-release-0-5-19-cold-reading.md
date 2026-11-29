claim: release-0-5-19
by: claude-code
outcome: partial
evidence: Benchmark run 46192094620 artifact bench-pr-63cd497a (comment.md, env.json); `ab` example built at v0.5.18 (edf2ceaf) and candidate 00df0ba3, rustc 1.99.1 (the pinned toolchain), `cargo build --release --example ab`, no RUSTFLAGS; symbol-by-symbol objdump comparison

**What was asked:** a cold reading of the release's §3.2 CI-bench delta (2026-11-28-release-0-5-19-ci-bench.md) against its artifact: does each number hold, and can its three "slower" flags be real? Read-only, with no hold. Recorded before the i9 preflight bundle returns.
**What I found:**
- **The numbers hold.** The CPU (AMD EPYC 9V45, 4 CPUs / 2 cores), rustc 1.99.1, the 10 rounds, byte parity and every cited cell match `comment.md`. The delta also leaves out two 1T RSS drops: `runs` −17.7% and `text` −9.8%.
- **The decode code is unchanged in the binary the gate runs.** I compared the `ab` harness, built as both the CI bench and `release_preflight.py` build it (`--release --example ab`, no RUSTFLAGS).
  - 328 of 329 mibz2 text symbols are instruction-identical once addresses are normalised. That covers the walk, MTF, `decode_runs`/`_bmi2`, `read_item_with_scratch`, `induced_with`, Huffman and the scanner.
  - All 329 keep their 64- and 32-byte alignment: 291 move by +128 bytes and 38 do not move.
  - The one changed function is `ReadSource<File>::view`, 730 → 855 bytes: its first-chunk `vec![0; CHUNK]` (calloc) replaces `resize`.
- **Only the 1T path runs that function.** `ab` drains with `Read::read` into a 4 MiB buffer, so the new `read_to_end`, `read_to_string` and `fill_buf` are never called. `ReadSource` is built only by `Seq`, the 1T reader (src/read.rs:47, :75).
  - At 2T and 4T, the benchmark executes no changed mibz2 instruction. The `onebyte` 4T +4.2% and `random` 2T +1.7% flags are therefore chance or environment, not code.
  - At 1T, `view` runs once per 4 MiB of input: three calls on Wikidata's 11.9 MB.
- **The whole table has one mechanism.** Avoiding the 4 MiB memset on short inputs fully explains the 1T gains: `runs` −14.6%, `onebyte` −10%, `pattern` −8.4%, and RSS −12..−25%, all on inputs under 40 kB.
  - The same change cannot plausibly cost 5 ms on Wikidata 1T. calloc'd mmap pages are first touched by `read_full`, where `resize` first touched them with a memset. That is one zero-fill of fresh pages either way.
  - So the Wikidata 1T +1.8% (+0.3, +3.2) is most plausibly chance (about one flag in five, as the report says). Second most plausible: an i-cache set effect from the +128-byte shift. Mod 64 the shift is nil, but it moves L1i set indices.
**Prediction for the §3.5 i9 preflight (written before its data):** no real change at 2T or more on any corpus. At 1T, no change on Wikidata or text beyond layout scale, and gains only on sub-4 MiB inputs. This holds on the same pinned toolchain (rust-toolchain.toml). If the i9 shows a disjoint Wikidata slowdown at 2T or more, the cause is the build environment, not this release's code. Re-check the i9 toolchain and binary first; no change to the code would follow.
**What changed:** this delta only. The release claim stays `open` at P1, unheld, waiting on `recalibrate-0519/…` and `release-preflight/…` on `origin/evidence` (neither had arrived at 23:00Z).
**What's next:** whoever reads the preflight bundle should compare it against the prediction above. The preflight judge's frozen rule still decides; this reading adds context, not a gate.
**Caveats:** structural reading on a VM, with no new timing. Same-instruction code can still differ in speed through placement. The symbol comparison covers `.text` functions with "mibz2" in the name; inlined std helpers outside them were not compared.
**Incidents:** none
**Utility:** 2 | the release reader gets a code-level account of the CI flags and a pre-registered expectation for the i9 gate.
**Calibration:** 2026-11-28-release-0-5-19-ci-bench.md | 3 | every number checks out, and its call not to re-run the bench to clear the flags is right, since no changed code runs where they appear.
