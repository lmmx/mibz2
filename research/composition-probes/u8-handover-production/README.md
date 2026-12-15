# u8-handover-production: the u8 symbol handover on 0.5.27

*Investigation `decoder-composition--u8-handover-production`, 15 December 2026. Append-only
record. Registration frozen before timed data: [registration.md](registration.md).*

## Attempt 1: re-port and pool extension (candidate `789d06dc`)

`build/u8-syms-handover-v2` `facd5b80` (the 2 December re-port of `ffac2b97`) cherry-picks onto
master `9609e3ae` with no textual conflict in its 15 `src/` files. It no longer compiled: 0.5.27's
in-memory pool workers (`src/pooled.rs`, `src/pooled_inc.rs`) call `decode_owned`, which the port
moved to `CompactSymbols`. Those workers now read their blocks with
`read_item_compact_with_scratch` and keep a recycled `SymBuf` instead of a `Vec<u16>`; the
research-only `pooled-division` live-set probe follows. `src/placed.rs` (research, its own
`decode_inverted` route) and `src/python.rs` keep the public `u16` path.

### Exactness (this VM)

- `cargo fmt --check`; `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- `cargo test --release`: 326 passed, 0 failed.

### Stage 2: callgrind, one decode at one thread (`ab child ARM 1 corpora/wikidata.bz2`)

Pinned Wikidata `82f65ace…`, both builds `cargo build --release --locked --example ab`.

| arm (contract) | base Ir | candidate Ir | ratio |
|---|---:|---:|---:|
| `mibz2` (streaming `BzReader::parallel`) | 4,455,580,486 | 4,431,812,339 | 0.9947 |
| `mibz2-inmem` (`BzReader::parallel_in_memory`) | 4,512,529,602 | 4,488,763,982 | 0.9947 |

Both contracts lose the same 23.8 M instructions (−0.53%): the scanner's flush widening, as the
2 December record found (−0.44% then). The in-memory pool adds no further removal. This is below
the registration's 1.0% instruction bar.

### Feature-gate suites (this VM)

All CI feature suites pass after one repair (`7c1d0326`): `--no-default-features` lib and clippy,
`mtf-fold` (lib and `mtf_fold`), `forward-anchor-lanes`, `ideal-parts scan-oracle`,
`pooled-division`, `a6b-endpoint-redesign`, `trace`, `python`. The port had failed
`mtf-fold`'s `miri_fold_open_kernel_is_the_shipped_path` (it passes on master): a synthetic block
with no end-of-block symbol, ending in a run, which the `u16` loops leave uncounted and the
compact form (end implicit) closed. The scanner never hands over such a block; the test-only
converter now reads it as the `u16` loops do. The same commit lets the compact fold front read
symbol 256 through `pos256` instead of bailing to the shipped path on every block that has one.

### Stage 3: paired timing (exploratory, 4-vCPU VM)

`ab run --arms mibz2,mibz2@BASE,mibz2-inmem,mibz2-inmem@BASE --threads 1,4 --rounds 16 --settle 1`,
pinned Wikidata, candidate `7c1d0326` (default build identical to `789d06dc`), base `9609e3ae`.
Paired by round, geometric mean, 95% t-interval (`pair.py`; raw rows in `data/`). Every run
byte-identical.

| contract | T | wall | CPU | peak RSS |
|---|--:|---|---|---|
| streaming (`mibz2`) | 1 | 0.977 [0.918, 1.039] | 0.974 [0.916, 1.036] | 0.994 [0.992, 0.996] |
| in-memory (`mibz2-inmem`) | 1 | 0.997 [0.954, 1.042] | 0.998 [0.957, 1.042] | 0.991 [0.985, 0.997] |
| streaming (`mibz2`) | 4 | **0.973 [0.951, 0.996]** | 0.969 [0.939, 0.999] | 0.990 [0.927, 1.056] |
| in-memory (`mibz2-inmem`) | 4 | 0.962 [0.919, 1.007] | 0.987 [0.952, 1.023] | 0.980 [0.950, 1.010] |

**Frozen rule: met** (streaming 4T wall interval and 1T peak-RSS intervals lie below 1.000). The
instruction count fell only 0.53%, so the 4T wall point (−2.7%) is larger than the removed work
explains. Cross-binary layout offsets of about 2% per cell are documented
(`docs/notebook/2026-11-30-synthesis-forty-third-pass/`), so this is a reason to measure on the
i9, not a gain. Next: a physical i9 screen under a frozen C6 registration.

## Attempt 1, next: i9 adoption confirmation

Registered in [`adopt/ADOPTION.md`](adopt/ADOPTION.md) (C6), reusing OSF's and #2663's reviewed
harness and frozen rule with only the pins and panel names changed: panels
`bench-u8h-adopt-i9{,-text,-runs,-pattern}`, candidate `7c1d0326`, baseline `9609e3ae`.
Pre-data checks in [`adopt/pre-data.md`](adopt/pre-data.md). It queues after one independent
review. B5 evidence for the new `unsafe` kernels is a separate merge gate.
