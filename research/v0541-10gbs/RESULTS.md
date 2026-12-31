# Measured Results, Forecast Reconciliation, and Preserved Rejected Designs

> **Evidence boundary**: Deterministic Valgrind Cachegrind (`2 MiB` L3-share vs `16 MiB` roomy L3, `--branch-sim=yes`) and balanced paired fresh-process 4-core cloud VM screens (`D` default and `J` JCC32 layouts) are reported below. Cloud VM wall timings are **screening evidence only** and are **never** presented as physical Intel Core i9-10900K measurements. Physical i9 qualification requires running the cooperative handoff in [`i9/`](i9/).

---

## 1. Candidate Comparison on Held-Out `wikidata-h06.bz2` and Primary `wikidata.bz2` / `wikidata-x4.bz2`

### 1.1 Deterministic Cachegrind (`1W`, `--no-hash`, `I1=32K/8w, D1=32K/8w`, `LL=2M/16w` vs `16M/16w`)

| Arm | Corpus | `Ir` (M) | `Ir` Δ | `Bcm` (k) | `Bcm` Δ | `D1mr` (M) | `D1mr` Δ | `2M` L3 Write Cliff | Cliff Δ | `2M` L3 Read Cliff | Verdict |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| **`v0.5.41` base** | `wikidata-h06` | `1,670.17` | `0.00%` | `6,826.8` | `0.00%` | `38.03` | `0.00%` | `290.57 MB` (`2.374 B/B`) | `0.0%` | `15.34 MB` | Baseline |
| **`C1`** (`syms→FlatSlice`) | `wikidata-h06` | `1,670.48` | `+0.02%` | `6,823.2` | `-0.05%` | `38.08` | `+0.13%` | `273.24 MB` (`2.232 B/B`) | **`-6.0%`** | `14.72 MB` | **KEEP** (zero cost, `-17.3 MB` cliff) |
| **`C2`** (256-code direct + 8K CRC) | `wikidata-h06` | `1,681.15` | `+0.66%` | `6,980.2` | `+2.25%` | `37.64` | `-1.01%` | `195.03 MB` (`1.593 B/B`) | **`-32.9%`** | `6.21 MB` | **REFINED** → 512-code + 16K CRC + `ready_finish` |
| **`C3a`** (4-lit SWAR + 8K CRC) | `wikidata-h06` | `1,612.41` | `-3.46%` | `10,031.2` | **`+46.94%`** | `37.15` | `-2.31%` | `290.61 MB` (`2.374 B/B`) | `+0.0%` | `15.49 MB` | **REJECTED** (`+3.20M` Bcm, regressed `D` & `J`) |
| **`C3b`** (2× pair + 8K CRC) | `wikidata-h06` | `1,682.02` | `+0.71%` | `7,542.4` | **`+10.48%`** | `37.16` | `-2.27%` | `290.46 MB` (`2.373 B/B`) | `-0.0%` | `15.51 MB` | **REJECTED** (`+715k` Bcm, regressed `D` & `J`) |
| **`C4`** (`C1 + C2_512_16k + ready_finish`) | `wikidata-h06` | `1,672.71` | `+0.15%` | `6,816.1` | **`-0.16%`** | `38.12` | `+0.23%` | **`174.55 MB` (`1.426 B/B`)** | **`-39.9%`** | **`7.10 MB`** | **QUALIFY** |
| **`v0.5.41` base** | `wikidata` (×1) | `1,826.94` | `0.00%` | `8,718.6` | `0.00%` | `38.68` | `0.00%` | `224.49 MB` (`1.071 B/B`) | `0.0%` | `4.88 MB` | Baseline |
| **`C4`** (`C1 + C2_512_16k + ready_finish`) | `wikidata` (×1) | `1,828.23` | `+0.07%` | `8,719.3` | `+0.01%` | **`37.76`** | **`-2.38%`** | **`88.11 MB` (`0.420 B/B`)** | **`-60.8%`** | **`2.46 MB`** | **QUALIFY (`-545.5 MB/x4` cliff!)** |

### 1.2 Paired Fresh-Process VM Screening (`4W`, `D` & `J` layouts, rotate-and-reverse)

All runs verified exact FNV-1a output hash and `fell_back == false`.

| Arm vs `v0.5.41` | Corpus (`rounds`) | `D` `api` ratio [95% CI] | `J` `api` ratio [95% CI] | `D`/`J` `user` ratio | `minflt` Δ (4W) | `RSS` Δ (4W) |
|---|---|---:|---:|---:|---:|---:|
| **`C3a`** *(rejected)* | `wikidata-h06` (10) | `1.0612 [1.011, 1.117]` | `1.0616 [0.997, 1.132]` | `1.076 / 1.087` | `+35 / +138` | `+0.5 MB` |
| **`C3b`** *(rejected)* | `wikidata-h06` (10) | `1.0539 [0.999, 1.117]` | `1.0251 [0.953, 1.103]` | `1.028 / 1.063` | `+116 / +47` | `+0.6 MB` |
| **`C4` (final w/ `ready_finish`)** | `wikidata-x4` (12) | **`0.9719 [0.923, 1.016]`** | **`0.9655 [0.935, 0.993]`** | **`0.990 / 0.981`** | **`-510 / -563`** | **`-1.3 / -1.4 MB`** |
| **`C4` (final w/ `ready_finish`)** | `wikidata-h06` (12) | `1.0009 [0.954, 1.047]` | **`0.9854 [0.900, 1.086]`** | **`0.993 / 0.962`** | **`-495 / -487`** | **`-0.9 / -0.8 MB`** |
| **`C4` breadth guards** | `text` (8) | `0.9886` | `0.9806` | `1.071 / 1.072` | `+291 / -132` | `±1.1 MB` |
| **`C4` breadth guards** | `records` (8) | `0.9552` | `0.9556` | `0.952 / 0.932` | `-2 / +1` | `±0.1 MB` |
| **`C4` breadth guards** | `random` (8) | `0.9773` | `1.0053` | `0.950 / 0.960` | `-2 / -1` | `+0.1 MB` |
| **`C4` breadth guards** | `runs` (8) | `0.9873` | `1.0347` *(4.7 ms noise)* | `0.848 / 0.819` | `-2 / -1` | `0.0 MB` |
| **`C4` breadth guards** | `pattern` (8) | `0.9994` | `1.0314` | `1.044 / 1.033` | `-38 / -114` | `-0.4 MB` |
| **`C4` breadth guards** | `onebyte` (8) | `0.9926` | `1.0617` *(7.4 ms noise)* | `0.808 / 1.570` | `0 / +3` | `0.0 MB` |

---

## 2. Forecast Error Reconciliation (Frozen `FORECASTS.md` vs Measured Reality)

Comparing our pre-implementation frozen predictions (`60e29a438`) against measured Cachegrind and 4W screening results exposed **four concrete model errors** that drove iterative refinement of both the code and `ledger.py` (v2):

1. **Error 1 — `C3a` and `C3b` spelling branch-mispredict cost was severely underestimated (`Bcm` forecast `-14%` to `+15%`, actual `+46.9%` and `+10.5%`)**:
   - *Root cause*: On Wikidata, literal-streak length alternates unpredictably around 4 codes, so `C3a`'s `(q & 0xFF00_FF00_FF00_FF00) == 0` check added `+3.20M` mispredicts on `h06`. Similarly, `C3b`'s 2-code `((l0 | l1) & 0x80) == 0` check failed twice as often per iteration and added a second unpredictable `if l0 != LONG` branch (`+715k` mispredicts).
   - *Model & code update*: Rejected both `C3a` and `C3b` (patches preserved verbatim in `patches/c3a-*.patch` and `patches/c3b-*.patch`), kept shipped 1-code `spell_inline_long_avx2`, and retained only the L1d CRC tile improvement (`TILE: 32 KiB → 16 KiB`), which cut `D1mr` by `-2.38%` (`-920k` on `wikidata.bz2`) with zero `Bcm` cost.
2. **Error 2 — Initial `C2` (`256`-code `Back` pages + `8 KiB` CRC) inflated `Bcm` by `+2.25%` (`+153k`) and `Ir` by `+0.66%` (`+11M`)**:
   - *Root cause*: `cg_annotate` diff proved `Back::CODES = 256` (512 B pages) flushed pages `4×` more often than `Frames::CODES = 1024` inside `run_out_u16_const_bits` (`+101.7k` Bcm, `+5.5M` Ir), and `8 KiB` CRC tiles doubled `crc::update` calls vs `16 KiB` (`+38.6k` Bcm).
   - *Model & code update*: Widened direct-claim pages to `DIRECT_CODES = 512` (1 KiB pages, `BackDirect`) and CRC tiles to `16 KiB` (still fitting inside 32 KiB L1d). This completely eliminated the `Bcm` penalty (`h06`: `+2.25% → -0.16%`; `wikidata`: `+0.01%`) and cut `Ir` delta from `+0.66%` to `+0.07%`–`+0.15%`.
3. **Error 3 — Initial `C2` direct-claim hit rate at 4W was only `42.6%` (`213/500`), not the forecast `55–85%`**:
   - *Root cause*: Instrumentation proved `75.3%` (`216/287`) of all 4W direct-claim misses occurred while `st.pending[st.front]` was *already `Some`* (its exact length was already known, just waiting for a worker to call `take()`!). One slow block poisoned direct-claim for every subsequent worker.
   - *Model & code update*: Added `State::ready_finish: VecDeque<...>` and `Pool::drain_pending` (draining ready `st.pending[front..]` prefixes into `ready_finish` before checking `i == st.front`, and draining `ready_finish` before exiting on `st.need != 0`). This doubled the 4W uncontended direct-claim hit rate from **`42.6%` to `86.0%`** (`430/500`), immediately showing up as `-2.81% D / -3.45% J` on `wikidata-x4` and `-510..-563` fewer minor faults even on a 4-core VM.
4. **Error 4 — `C4` beat the `Ir` forecast less (0% vs `-3.5..-8%`, since `C3a`/`C3b` were dropped), while matching the upper half of the `2M` L3 cliff forecast (`-545.5 MB/x4` / `-60.8%` on `wikidata`, `-39.9%` on `h06`)**:
   - *Model v2 recalibration (`ledger.py`)*: Removing the unachieved `C3` compute gain and keeping the verified `-545.5 MB/x4` 2 MiB L3 cliff + `-2.38%` `D1mr` + `~2,000` fewer faults at 10W updates `C4`'s physical i9 10T forecast from `96.5 ms` (`-11.6 ms`) to **`100.9 ms` [`97.6 – 104.3 ms`] (`8.32 GB/s`, `-7.2 ms` / `-6.7%`, closing `~30%` of the `24.17 ms` gap to 10 GB/s)**.

---

## 3. Verification & B5 Safety Audit Summary

- **Unit & Integration Tests**: `cargo test --lib --locked` (`407 passed, 0 failed`), `tests/corpus.rs` (`2/2`), `tests/cpu_identity.rs` (`4/4`), `tests/decode.rs` (`14/14`), `tests/kernel_routes.rs` (`0 failed`).
- **Linting & Feature Matrix**: `cargo fmt -- --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo check --locked --no-default-features`, `cargo check --locked --features out-scratch-flat` — all clean.
- **Byte-Exact Parity**: All 9 corpora (`wikidata`, `wikidata-x4`, `wikidata-h06`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`) × `[1, 2, 4, 10]` workers × `D` & `J` layouts matched exact `v0.5.41` output hashes with `fell_back == false`.
- **Malformed-Input Parity**: `1,700 / 1,700` mutated streams (`600` `text`, `500` `random`, `500` `runs`, `100` `wikidata-h06`) via `examples/fresh_mutants` matched exact `v0.5.41` output (`ErrorKind`, `block`, `bit`, or exact hash) byte-for-byte (`cmp`).
- **Public API & Fresh-Output Contract**: Zero changes to `Cargo.toml`, `src/lib.rs`, or any public signature/behavior.
- **B5 Safety Audit**:
  - `src/placed/contiguous.rs` remains **`#![forbid(unsafe_code)]`**; `src/open/out_tail_tour/program.rs` remains **`#![forbid(unsafe_code)]`**.
  - Only **one** new `unsafe` statement was added in `src/open.rs::prepare_words_overlay`: `unsafe { syms.set_len(words); }`. Invariant: `(ptr, cap)` tag travels strictly with ownership of `Vec<u8>` (zero ABA: tags are cleared on drop/replace), set only after `syms.resize(words, 0)` initializes `[0..words]`, and every intervening writer (`joined::head::read`, `joined::lanes::run`, `block::read_item_compact_with_scratch`, `FlatSlice`) writes only initialized `u8`/`u64` values or calls `Vec::clear()` (which leaves `u8` storage initialized).
  - `Arena::spell_direct_crc` in `src/open/out_tail_tour.rs` calls existing `unsafe fn spell_codes_fast` under the exact same disjoint `dst.split_at_mut(safe_top)` and `d + (cnt - wi) * INLINE <= safe_top` proof as existing `spell_direct_no_settle`.
  - Storage-effect soundness verified via `storage_check.py` (reusing `docs/journal/2026-12-29-storage-effects/{quantale_check,tour_plan}.py`).
