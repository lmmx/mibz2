# Python `abi3-py310` text mode (`open(..., "rt")`) and streaming `BZ2Decompressor`

**Date:** 2026-11-28
**Scope:** Shared Linux container VM (Python 3.12, `abi3-py310`, zero `unsafe`, zero `Cargo.toml`/packaging changes). Container evidence only — not physical workstation timings. Under shared container vCPU load, `time.process_time()` (CPU ms) is the primary metric; wall time and exact fresh-subprocess `/proc/self/status` `VmHWM` are reported alongside.

## 1. Diagnosis of remaining Python user paths after `#1335`

`#1335` (`ffd2084a`) accelerated binary line and streaming delivery (`raw_iter_lines`, `open_readlines`, `open_iter_lines`, `open_read_64k`), leaving three major user-facing Python surfaces unaddressed:

1. **Text mode (`mibz2.open(path, "rt", encoding="utf-8")`)**: `mibz2.open()` was binary-only; users had to wrap it in `io.TextIOWrapper(mibz2.open(...))`. `io.TextIOWrapper` pulls `8192`-byte `read1()` chunks into temporary `PyBytes`, incrementally decodes them into an internal `decoded_chars` buffer, and then slices or joins lines — three copies per byte.
   - On `text.bz2` (28.7 MB, 793,778 lines; binary `read1(64K)` floor `278.1 ms`), `io.TextIOWrapper` took `741.6 ms` CPU for `iter`, `568.0 ms` for `readlines()`, and `411.5 ms` for `read()`. Raising `TextIOWrapper._CHUNK_SIZE` from 8 KiB to 256 KiB *regressed* `text.bz2` (`754.8 -> 793.1 ms`, `+7.4 MiB` HWM) due to L1d/L2 eviction of `decoded_chars`.
   - On `wikidata.bz2` (209.7 MB, 15,620 lines, 12 concatenated streams; binary `read()` floor `1,622.4 ms` / `434.2 MiB`), `io.TextIOWrapper.read()` spent `1,870.6 ms` CPU (`+15.3%` over binary) and spiked peak RSS to **`621.4 MiB`** (`~3×` output, `+187 MiB` over binary).
2. **Incremental push decompression (`BZ2Decompressor`)**: `mibz2` exposed no drop-in replacement for `bz2.BZ2Decompressor` (used by `urllib`, `aiohttp`, S3 streams, and `tarfile`). Stdlib `bz2.BZ2Decompressor` ran at `2.1–2.2 s` CPU on `text.bz2` and `16.5 s` CPU on `wikidata.bz2`.
3. **Binary `read1()`**: `_BZ2BufferedReader` did not bind `read1` directly to Rust's `Reader`, falling back through `io.BufferedReader`'s Python/C wrapper.

Dropping `abi3-py310` to access CPython's internal buffer APIs remains gated as `needs_louis` (`python-zero-extra-copy`). All changes here stay strictly `abi3-py310` with zero new `unsafe`.

## 2. Implementation (`src/python.rs`, `python/mibz2/__init__.py`, `python/mibz2/_mibz2.pyi`)

- **Shared lock handle (`SharedReader`)**: Extracted `Arc<Mutex<Option<ReaderState>>>`, `raised`, and `finished` into `SharedReader`, cloned directly into `TextReader` so line iteration (`__next__` / `readline`) avoids per-line PyO3 `RefCell` borrows (`text.bz2` `rt_iter` improved from `-3.71%` to `-8.74%` CPU).
- **Direct Rust `TextReader` + `_BZ2TextReader(io.TextIOBase)`**:
  - `mibz2.open()` accepts `mode="rt"` / `"rb"` / `"r"` (positional or keyword) while preserving backwards-compatible `mibz2.open(source, threads, buffer_size)`.
  - For UTF-8 strict text mode with `newline` in `{None, "", "\n"}`, `TextReader` decodes directly from lent `BzReader::fill_buf()` slices into `PyString::new` (`PyUnicode_FromStringAndSize` under `abi3-py310`), using safe 8-byte SWAR `find_nl_or_cr` / `find_cr` / `find_newline`, block-batched `readlines()`, GIL-detached whole-stream `read()`, and block-boundary-safe bounded `read(size)` / `readline(size)` that never split multi-byte UTF-8 or `\r|\n` across bzip2 blocks.
  - Invalid UTF-8 delegates to CPython `bytes.decode("utf-8", "strict")` so `UnicodeDecodeError` preserves exact `.start`, `.end`, and `.reason`. Non-UTF-8 encodings, non-strict error handlers, and `newline="\r"` / `"\r\n"` fall back cleanly to `io.TextIOWrapper`.
  - Preserves `isinstance(f, io.TextIOBase)`, `.buffer`, `.buffer.raw.verified`, `.encoding`, `.errors`, `.detach()`, and `.close()`.
- **Incremental `mibz2.BZ2Decompressor`**:
  - Matches `bz2.BZ2Decompressor` (`decompress(data, max_length=-1)`, `eof`, `needs_input`, `unused_data`, `EOFError` once `eof` is `True`).
  - Reuses `Scratch<bwt::Cells>`, `block::ScanScratch`, `syms`, and `out_buf` across chunks, compacts `in_buf` in amortized `O(1)`, decodes complete blocks off the GIL, and cleanly exposes trailing bytes in `unused_data` for multi-stream handoff.
- **Direct `Reader::read1(size=-1)`**: Bound in C on `_BZ2BufferedReader` when `buffer_size == 1 MiB` (rebound on `detach()`).

## 3. Paired A/B results (alternating fresh subprocesses)

Every cell ran 1 warmup pair followed by `n` alternating `base`/`cand` fresh subprocess pairs (exact `VmHWM` from `/proc/self/status`, 95% Student-t CI on per-pair ratios). All outputs verified 100% SHA-256 bit-identical on both `text.bz2` (1 stream) and `wikidata.bz2` (12 streams).

### 3.1 `mibz2.open(..., "rt")` vs `io.TextIOWrapper(mibz2.open(...))` — `text.bz2` (`n = 7`)

| Threads | Operation | Base CPU (ms) | Cand CPU (ms) | CPU Δ | CPU ratio (95% CI) | Wall Δ | HWM (MiB) |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | `rt_iter` | 741.6 | 676.7 | **-8.74%** | `0.9316 ± 0.0525` | -9.95% | `31.3 -> 31.2` (`0.997×`) |
| 1 | `rt_readline` | 773.7 | 733.3 | **-5.22%** | `0.9484 ± 0.0537` | -7.58% | `31.1 -> 31.1` (`1.000×`) |
| 1 | `rt_readlines` | 568.0 | 470.9 | **-17.10%** | `0.8208 ± 0.0380` | -24.31% | `99.9 -> 99.9` (`1.000×`) |
| 1 | `rt_read` | 411.5 | 385.7 | **-6.26%** | `0.9228 ± 0.0346` | +0.85% | `113.4 -> 112.5` (`0.992×`) |
| 4 | `rt_iter` | 759.8 | 724.1 | **-4.70%** | `0.9469 ± 0.0192` | -8.53% | `81.2 -> 79.3` (`0.977×`) |
| 4 | `rt_readline` | 818.4 | 795.4 | **-2.82%** | `0.9626 ± 0.0171` | -9.69% | `83.9 -> 83.2` (`0.991×`) |
| 4 | `rt_readlines` | 622.8 | 528.8 | **-15.09%** | `0.8481 ± 0.0360` | -30.63% | `136.4 -> 138.2` (`1.013×`) |
| 4 | `rt_read` | 473.9 | 450.7 | **-4.88%** | `0.9659 ± 0.0492` | -8.50% | `157.0 -> 149.5` (`0.952×`) |

Binary `read1` (`n = 7` on `text.bz2`) was neutral to slightly faster (`rb_read1_8k`: `-2.00%` `t=1`, `-2.38%` `t=4`; `rb_read1_64k`: `r = 1.0126 ± 0.0481` `t=1`, `r = 1.0145 ± 0.0714` `t=4`, all 95% CIs straddling `1.0`).

### 3.2 `mibz2.open(..., "rt")` vs `io.TextIOWrapper(mibz2.open(...))` — `wikidata.bz2` (`n = 5`)

| Threads | Operation | Base CPU (ms) | Cand CPU (ms) | CPU Δ | CPU ratio (95% CI) | Wall Δ | HWM (MiB) |
|---:|---|---:|---:|---:|---:|---:|---|
| 1 | `rt_iter` | 1,252.0 | 1,216.4 | **-2.84%** | `0.9731 ± 0.0244` | -0.66% | `38.4 -> 36.5` (`0.950×`) |
| 1 | `rt_readline` | 1,260.0 | 1,206.1 | **-4.28%** | `0.9595 ± 0.0276` | -9.71% | `38.4 -> 36.5` (`0.949×`) |
| 1 | `rt_readlines` | 1,459.7 | 1,430.0 | **-2.03%** | `0.9863 ± 0.0238` | +2.50% | `235.8 -> 235.5` (`0.999×`) |
| 1 | `rt_read` | 1,870.6 | 1,647.4 | **-11.93%** | `0.8595 ± 0.0733` | -9.55% | `621.4 -> 435.0` (**`0.700×`**, `-186.4 MiB`) |
| 4 | `rt_iter` | 1,319.3 | 1,297.9 | **-1.62%** | `0.9610 ± 0.0529` | -5.41% | `89.5 -> 89.3` (`0.998×`) |
| 4 | `rt_readline` | 1,358.7 | 1,329.8 | **-2.13%** | `1.0129 ± 0.1419` | -1.96% | `89.5 -> 90.8` (`1.015×`) |
| 4 | `rt_readlines` | 1,550.4 | 1,455.0 | **-6.15%** | `0.9442 ± 0.0868` | -15.87% | `285.4 -> 282.9` (`0.991×`) |
| 4 | `rt_read` | 1,828.1 | 1,697.6 | **-7.14%** | `0.9371 ± 0.0570` | -23.12% | `511.4 -> 469.1` (**`0.917×`**, `-42.3 MiB`) |

On `wikidata.bz2` `t=1`, `mibz2.open(..., "rt").read()` now sits within `+1.5%` CPU and `+0.8 MiB` HWM of binary `mibz2.open(..., "rb").read()` (`1,647.4 ms` / `435.0 MiB` vs `1,622.4 ms` / `434.2 MiB`).

### 3.3 `mibz2.BZ2Decompressor` vs stdlib `bz2.BZ2Decompressor` (`t = 1`)

| Corpus | Mode | `n` | Stdlib CPU (ms) | `mibz2` CPU (ms) | CPU Δ (Speedup) | CPU ratio (95% CI) | `mibz2` HWM (MiB) |
|---|---|---:|---:|---:|---:|---:|---:|
| `text.bz2` | 64 KiB unlimited | 5 | 2,110.1 | 318.0 | **-84.93% (`6.64×`)** | `0.1519 ± 0.0067` | 29.9 |
| `text.bz2` | 256 KiB unlimited | 5 | 2,198.1 | 316.5 | **-85.60% (`6.95×`)** | `0.1450 ± 0.0101` | 36.1 |
| `text.bz2` | 1 MiB unlimited | 5 | 2,226.8 | 330.9 | **-85.14% (`6.73×`)** | `0.1521 ± 0.0102` | 49.5 |
| `text.bz2` | 64 KiB, `max_length=64K` | 5 | 2,192.0 | 324.4 | **-85.20% (`6.76×`)** | `0.1478 ± 0.0090` | 27.8 |
| `wikidata.bz2` | 64 KiB unlimited (12 streams) | 2 | 16,497.9 | 1,260.0 | **-92.36% (`13.09×`)** | `0.0764` | 48.4 |

### 3.4 Binary `#1335` guardrails (`n = 3` fresh subprocess medians)

| Corpus | Threads | `read(64K)` (ms / MiB) | `iter` (ms / MiB) | `readlines()` (ms / MiB) | `read()` (ms / MiB) | `decompress()` (ms / MiB) |
|---|---:|---|---|---|---|---|
| `text.bz2` | 1 | `287.4 / 31.5` | `603.1 / 31.2` | `413.3 / 94.1` | `353.5 / 85.2` | `333.0 / 75.3` |
| `text.bz2` | 4 | `340.1 / 75.0` | `646.8 / 80.0` | `474.3 / 128.6` | `407.5 / 114.4` | `404.2 / 85.2` |
| `wikidata.bz2` | 1 | `1,210.5 / 35.5` | `1,276.4 / 36.6` | `1,397.8 / 235.4` | `1,622.4 / 434.2` | `1,647.1 / 432.9` |
| `wikidata.bz2` | 4 | `1,203.9 / 92.4` | `1,242.5 / 88.1` | `1,421.4 / 285.8` | `1,651.8 / 459.7` | `1,661.0 / 470.2` |

## 4. Verification

- `59/59` `pytest` (including doctests): covers all 5 valid `newline` modes (`None`, `""`, `"\n"`, `"\r"`, `"\r\n"`), `\r|\n` and 2/3/4-byte UTF-8 sequences straddling 100 kB bzip2 block boundaries, non-UTF-8 fallback (`latin-1`, `utf-16`, `utf-8-sig`), `errors="replace"`/`"ignore"` and exact `UnicodeDecodeError` parity, `TextIOBase` detach/close/corrupt CRC contracts, and `BZ2Decompressor` 1-byte/64-byte/4K/64K/whole-stream feeds, `max_length`, `eof`, `needs_input`, `unused_data`, multi-stream handoff, empty streams, `EOFError`, and corrupt inputs.
- 4 Rust unit tests in `src/python.rs` covering SWAR `find_newline`, `find_nl_or_cr`, `find_cr`, `translate_cr_in_place`, and `utf8_take_chars`.
- `cargo fmt --all --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `ruff check python/`, `ruff format --check python/`, and `frontier.py check`.
