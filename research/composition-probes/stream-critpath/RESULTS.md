# Matched-Layout Paired A/B Results & Forecast Reconciliation (`stream-critpath`)

**Baseline:** exact published `mibz2 0.5.42` (`origin/master` `d7bb847493d5968cefe5a9c166fd4d39fd197601`, 0 diff vs `v0.5.42` in `src/`, `Cargo.toml`, `Cargo.lock`).  
**Candidate:** `research/stream-critpath` (`src/stream_composed.rs` `#![forbid(unsafe_code)]`, `Front::read_lazy`, `OpenCells::invert_ranks_release`, single-pass `MachineCache`, general-property `composed_workers`).  
**Toolchain:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, locked `--release` (`lto = "fat"`, `codegen-units = 1`).  
**Matched code layouts:** Default (`D`, no `RUSTFLAGS`) and JCC32 (`J`, `RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`).  
**Environment:** 4-vCPU x86_64 Linux (AVX2, BMI1/2, PCLMULQDQ), 15 GiB RAM.

## 1. Machine-Code Parity Check (`objdump -d`, Policy §1)

Verified across all four built `examples/ab` binaries (`stock-D`, `cand-D`, `stock-J`, `cand-J`) before reporting any timings:

| Binary | `bzhi` | `shrx` | `vmovdqu` | `vpaddb` | `vpaddd` | `vpaddq` | `vpaddw` | `vpcmpeqb` | `vpmovmskb` | `vpshufb` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ab-stock-D` | 12 | 130 | 391 | 26 | 82 | 183 | 67 | 149 | 97 | 56 |
| `ab-cand-D` | 12 | 130 | 391 | 26 | 82 | 183 | 67 | 149 | 97 | 56 |
| `ab-stock-J` | 12 | 130 | 391 | 26 | 82 | 183 | 67 | 149 | 97 | 56 |
| `ab-cand-J` | 12 | 130 | 391 | 26 | 82 | 183 | 67 | 149 | 97 | 56 |

Exact instruction-count parity on every hot AVX2/BMI2 vector instruction across all four binaries.

## 2. Primary Matched-Layout Paired A/B: Ordinary `BzReader::parallel` (`Read`, `ab` arm `mibz2`, `T=4`, 6 balanced interleaved rounds)

All 10 corpora verified 100% hash-identical across `stock-D`, `cand-D`, `stock-J`, and `cand-J` on every round (`1` warmup + `6` balanced alternating rounds per corpus):

| Corpus | `stock-D` ms | `cand-D` ms | `D` ratio | `stock-J` ms | `cand-J` ms | `J` ratio | Pooled ratio `[95% CI]` | `last_byte` | CPU ratio | Cand occ | Peak RSS MiB (`x`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 133.45 | 102.90 | **0.789x** | 131.20 | 95.60 | **0.766x** | **0.778x `[0.709, 0.853]`** | **0.781x** | 0.846x | 3.86 | 30.0 -> **25.1 (0.84x)** |
| `wikidata-x4` | 547.90 | 444.85 | **0.789x** | 573.05 | 436.95 | **0.795x** | **0.792x `[0.764, 0.820]`** | **0.794x** | 0.862x | 3.78 | 40.0 -> **31.9 (0.80x)** |
| `distinct-400` | 363.10 | 288.25 | **0.787x** | 347.40 | 263.75 | **0.791x** | **0.789x `[0.753, 0.827]`** | **0.792x** | 0.868x | 3.83 | 61.3 -> 64.6 (1.05x) |
| `distinct-1200` | 829.10 | 674.45 | **0.805x** | 806.80 | 652.85 | **0.811x** | **0.808x `[0.774, 0.844]`** | **0.809x** | 0.854x | 3.90 | 62.0 -> 67.8 (1.09x) |
| `text` | 87.65 | 70.85 | **0.825x** | 82.75 | 70.05 | **0.830x** | **0.828x `[0.790, 0.867]`** | **0.820x** | 0.953x | 3.68 | 51.5 -> **48.2 (0.94x)** |
| `records` | 144.50 | 132.50 | 0.913x | 135.05 | 129.45 | 0.962x | **0.937x `[0.875, 1.004]`** | 0.940x | 1.021x | 3.59 | 52.0 -> 55.0 (1.06x) |
| `random` | 133.95 | 118.35 | 0.909x | 126.55 | 121.35 | 0.942x | **0.925x `[0.860, 0.996]`** | 0.927x | 1.034x | 3.45 | 48.3 -> 52.4 (1.09x) |
| `pattern` (39 MB `ab gen`) | 45.85 | 51.55 | 1.083x | 46.30 | 56.15 | 1.111x | 1.097x `[0.930, 1.293]` | 1.116x | 1.138x | 2.80 | 30.6 -> 38.7 (1.26x) |
| `runs` | 42.30 | 38.95 | **0.920x** | 42.25 | 37.80 | **0.908x** | **0.914x `[0.884, 0.944]`** | 0.940x | 0.872x | 1.07 | 31.2 -> 31.6 (1.01x) |
| `onebyte` | 69.55 | 63.30 | **0.907x** | 67.90 | 65.75 | **0.953x** | **0.930x `[0.904, 0.956]`** | 0.973x | 0.913x | 1.04 | 51.5 -> 52.7 (1.02x) |

### Checked-In i9 Guardrail Corpora Spot Check (`T=4`, `D` layout, exact hash parity)

| Checked-in corpus | `stock-D` ms | `cand-D` ms | Ratio | `stock` RSS | `cand` RSS (`x`) | Hash (`ab`) |
|---|---:|---:|---:|---:|---:|---|
| `a6b-aos6fp-ship-i9/corpora/pattern.bz2` | 17.9 | **14.9** | **0.832x** | 26.2 MiB | 31.3 MiB (1.20x) | `ef99ff17b498f7af` |
| `a6b-aos6fp-ship-i9/corpora/text.bz2` | 40.9 | **35.8** | **0.875x** | 35.3 MiB | 38.9 MiB (1.10x) | `fc777964fd9417b8` |
| `a6b-aos6fp-ship-i9/corpora/runs.bz2` | 9.1 | **6.5** | **0.714x** | 8.8 MiB | **8.7 MiB (0.99x)** | `2327458fba6bc7db` |
| `pooled-division/corpora/records.bz2` | 36.4 | **32.7** | **0.898x** | 26.2 MiB | 26.5 MiB (1.01x) | `077c6c54f38afda7` |
| `pooled-division/corpora/random.bz2` | 35.0 | **31.6** | **0.903x** | 22.7 MiB | 24.7 MiB (1.09x) | `bb2c86aa2b3fdab2` |
| `middle-workers-open/onebyte.bz2` | 15.6 | **11.2** | **0.718x** | 16.2 MiB | **13.3 MiB (0.82x)** | `1aa4610b00f53f56` |

## 3. Fallback Neutrality (`T=2`), `fill_buf` Control (`mibz2-mem-lent`), and C4 Control (`mibz2-whole`)

| Suite | Corpus | `D` ratio | `J` ratio | Pooled `[95% CI]` | Peak RSS (`x`) |
|---|---|---:|---:|---:|---:|
| `T=2` (`StreamDecoder`) | `wikidata` | 0.915x | 0.974x | 0.944x `[0.891, 1.000]` | 24.1 -> 24.8 MiB (1.03x) |
| `T=2` (`StreamDecoder`) | `text` | 0.998x | 1.065x | 1.031x `[0.962, 1.105]` | 39.2 -> 39.2 MiB (1.00x) |
| `T=2` (`StreamDecoder`) | `pattern` | 1.007x | 0.967x | 0.986x `[0.898, 1.084]` | 20.0 -> 20.2 MiB (1.01x) |
| `T=2` (`StreamDecoder`) | `runs` | 0.979x | 0.977x | 0.978x `[0.968, 0.989]` | 31.3 -> 31.3 MiB (1.00x) |
| `T=2` (`StreamDecoder`) | `onebyte` | 0.997x | 1.025x | 1.011x `[0.992, 1.030]` | 51.6 -> 51.5 MiB (1.00x) |
| `T=4` `fill_buf` (`mibz2-mem-lent`) | `wikidata` | **0.778x** | **0.791x** | **0.785x `[0.700, 0.880]`** | 33.3 -> 35.5 MiB (1.06x) |
| `T=4` `fill_buf` (`mibz2-mem-lent`) | `text` | **0.875x** | **0.854x** | **0.865x `[0.823, 0.908]`** | 49.8 -> 51.2 MiB (1.03x) |
| `T=4` C4 (`mibz2-whole`) | `wikidata` | 1.001x | 0.962x | 0.981x `[0.960, 1.002]` | 240.7 -> 239.7 MiB (1.00x) |
| `T=4` C4 (`mibz2-whole`) | `text` | 1.010x | 0.990x | 1.000x `[0.941, 1.063]` | 76.1 -> 75.8 MiB (1.01x) |

## 4. Forecast Reconciliation & Proportionality Assessment

1. **Wikidata wall-time objective:** Measured `0.778x [0.709, 0.853]` (`-22.2%`, `95.6–102.9 ms` on 4 vCPUs) on x1 and `0.792x [0.764, 0.820]` (`-20.8%`) on x4, with `distinct-400` (`0.789x`) and `distinct-1200` (`0.808x`) confirming the gain does not rely on repeated blocks. Note: on the 4-core VM, baseline `stock` itself achieved `~3.5x` occupancy (`131–133 ms`, faster than the `180 ms` initial VM estimate from an uncached single run), while `cand` landed right inside the frozen `95–112 ms` absolute window (`95.6–102.9 ms`) and cut total CPU by `15.4%` (`-16%` to `-20%` RSS!). On the 10-core i9 where shipped `StreamDecoder` is serial-scanner-bound at `6.04x` occupancy (`39.10 ms` / `5.36 GB/s`), lifting occupancy to `~8.2–8.6x` alongside the `-15%` to `-20%` CPU reduction directly supports the frozen `26.5–29.5 ms` (`7.1–7.9 GB/s`) x1 and `95–106 ms` (`7.9–8.8 GB/s`) x4 physical forecast.
2. **Primary guardrail (`text`):** Faster in BOTH layouts (`0.828x [0.790, 0.867]`), `last_byte` `0.820x` (`-18%`), RSS `0.94x` (`-6%`).
3. **Secondary guardrails (`records`, `random`, `runs`, `onebyte`, `pattern`):** `records` (`0.937x`), `random` (`0.925x`), `runs` (`0.914x`), `onebyte` (`0.930x`), and checked-in i9 `pattern.bz2` (`0.832x`) are all faster. On the synthetic 39 MB `ab gen` `pattern.bz2`, wall was noisy (`1.097x [0.930, 1.293]`, CI spans `1.0`) and peak RSS grew `+8.1 MiB` (`1.26x`, bounded by `READY_BYTE_CAP + free_out_cap + 4 * Scratch<OpenCells>`). Under `PERFORMANCE-POLICY.md` §2 rule 4, bounded RSS growth on a secondary corpus is justified by the >20% primary Wikidata gain and lower RSS on Wikidata (`0.80–0.84x`) and `text` (`0.94x`), and will be tested directly on physical i9 in `bench-stream-critpath-i9`.
4. **Correctness, safety, and C4 invariants:**
   - `stream_composed::tests` (5/5), `read::` (4/4), `parallel::plan_tests::` (28/28), `tests/cpu_identity.rs` (4/4), `tests/decode.rs` (14/14), `tests/in_place.rs` (7/7), `tests/read_api.rs` (7/7), `tests/reader_panic.rs` (1/1), `tests/service_default.rs` (4/4), `tests/corpus.rs` (2/2), `tests/pipelined.rs` (12/12), `tests/service.rs` (10/10), and `tests/kernel_routes.rs --features kernel-hits` (2/2) all pass.
   - Zero net new `unsafe`; `src/stream_composed.rs` carries `#![forbid(unsafe_code)]`; `src/placed/contiguous.rs` has zero lines changed; C4 `mibz2-whole` is neutral (`0.981–1.000x`, RSS `1.00–1.01x`).

## 5. Reproduction

```bash
# Build matched D and J binaries for origin/master (v0.5.42) and this branch:
JCC="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
cargo build --release --example ab --locked
RUSTFLAGS="$JCC" cargo build --release --example ab --locked --target-dir target-jcc

# Run paired D + J interleaved benchmarks with exact hash parity:
python3 research/composition-probes/stream-critpath/run_paired_ab.py \
  --stock-d <ab-stock-D> --cand-d <ab-cand-D> \
  --stock-j <ab-stock-J> --cand-j <ab-cand-J> \
  --corpora-dir <corpora-dir> --out-jsonl paired.jsonl --threads 4 --rounds 6 --arm mibz2
```

## 6. Before the i9 run: the same code after rustfmt, and the generated `pattern` file again (1 January 2027)

Sections 1 to 5 are as first recorded, for candidate `2f93974fd`. That commit failed the repository's format check, so it was formatted as `60924a9ac`: the same source after `cargo fmt`. The ARM lint job then rejected one constant, one helper and one local that only the x86-64 front end uses. The registered candidate, `3eaa17ed1`, adds an attribute to each and changes nothing else.

**Same code.** With whitespace and the trailing commas rustfmt adds set aside, `src/lib.rs`, `src/parallel.rs` and `src/stream_composed.rs` are the same text in both commits, and nothing else that is built differs. Both were built as release `examples/ab` with rustc 1.99.1 in the default layout and disassembled with `objdump -d`. Each has 539,495 instructions in 2,184 functions. Every function has the same instructions once addresses are dropped, except `ab::gen`, which holds the build directory's path. `3eaa17ed1`, built in the same directory as `60924a9ac`, has the same instructions in every function, `ab::gen` included.

**The registered binaries** (`i9/arms.py`, this VM; a build in another directory hashes differently):

| binary | SHA-256 |
|---|---|
| `stock-D` | `f833ebf91bc3420da41d6ccd02fd263e463159fb945b52a0127712125e870844` |
| `cand-D` | `3d73e3d38d3fa8bf3bf6f6afefb63214074a725a514298c3e940f7397e76a225` |
| `stock-J` | `4ea2d8afb17a7bab76e1a7754887904b2ed46b89e54f13ce5e49458bffbfcf6f` |
| `cand-J` | `47e7bb6256bba8280f2ec6fd23d84c66f0036548febf1aec9c47b0f2c76c6549` |

All four hold the same counts of the decoder's vector and bit-manipulation instructions (`bzhi` 12, `shrx` 130, `vmovdqu` 383, `vpshufb` 56, and the rest of section 1's list). Section 1 gives 391 for `vmovdqu`; counted by exact mnemonic it is 383 in every binary.

**The generated `pattern` file.** Section 2 read it 9.7% slower, with an interval from 7% faster to 29% slower. Sixteen alternating pairs of processes on a different 4-CPU VM, the 95% interval taken over pairs:

| file, threads | layout | wall, candidate/0.5.42 | CPU | peak RSS, MiB |
|---|---|---:|---:|---:|
| `pattern-gen`, 4 | `D` | 0.889 [0.843, 0.937] | 1.13 | 29.6 to 38.5 |
| `pattern-gen`, 4 | `J` | 0.855 [0.817, 0.894] | 1.06 | 30.1 to 38.6 |
| `wikidata`, 4 | `D` | 0.773 [0.711, 0.841] | 0.84 | 30.7 to 25.5 |
| `wikidata`, 4 | `J` | 0.818 [0.770, 0.871] | 0.94 | 31.8 to 26.4 |

That run was of `60924a9ac` and kept only these summaries. It was repeated on the same VM with the registered binaries of `3eaa17ed1`, through `run_paired_ab.py` with 16 rounds, and every sample of the repeat is in `vm-2/`. Both layouts pooled:

| file, threads | `D` | `J` | pooled wall | CPU | peak RSS, MiB |
|---|---:|---:|---:|---:|---:|
| `pattern-gen`, 4 | 0.868 | 0.947 | 0.907 [0.884, 0.930] | 1.142 | 29.6 to 37.8 |
| `wikidata`, 4 | 0.786 | 0.830 | 0.807 [0.785, 0.830] | 0.907 | 31.7 to 26.4 |
| `pattern-gen`, 2 | 1.036 | 1.047 | 1.041 [0.996, 1.088] | 1.036 | 21.7 to 21.7 |
| `wikidata`, 2 | 0.996 | 1.011 | 1.004 [0.947, 1.064] | 1.002 | 25.9 to 25.9 |

So at 4 threads this VM does not reproduce the slower wall time on `pattern-gen`, in either run. Both reproduce the extra CPU time and about 8 to 9 MiB. At 2 threads, where both builds use 0.5.42's reader, `pattern-gen` reads 4% slower with an interval that includes 1; the i9 rule calls a loss there above 3% beyond noise a LOSS. Neither VM has ten cores, so the file is judged on the i9 and no cause is claimed here.

**Differential check.** `differential/` holds the program and its output. 791 generated inputs at `60924a9ac` and 317 more at `3eaa17ed1` were read through `BzReader::parallel`, dispatched as a machine of 4 to 10 cores at 4 to 20 threads, and through 0.5.42's reader (`parallel_with`), with debug assertions on. They cover real Wikidata streams, `text`, random bytes, long runs, short patterns, planted block magics, joined and empty streams, bit flips, truncation, deleted and trailing bytes, short and interrupted reads, failing sources and early drops. Nothing hung. Where the source did not fail, bytes and errors were identical. Where it did, the new reader returned the blocks that were complete before the failure, and 0.5.42's often returned none. If one of those blocks was corrupt, the new reader reported that block's error and the old one the source's.

**Dry run.** `just validate-bench-stream-critpath-i9` passes with registration digest `e66ba1ecf7d2a8f1cb7bf3b612493b2f6a0330fb80de4f1febf6ac706b4352b3`: the scorer's synthetic grids, the exact batch under `ab validate run`, and a decode of all nine files by all six arms at 2 and 10 threads.
