# Python delivery from the in-memory reader

Investigation `decoder-composition--python-lent-reader`, 15 December 2026.
Production control at `a17830b731fa80436a289085ddf49e9849e1b2a2`, including #3399
and #3405. The Python ABI stays at abi3-py310. No new unsafe code.

## Frozen development comparison

Can Python consume a compressed bytes object as fast as the public in-memory Rust
reader can supply it, including delivery of actual Python bytes? The former paid
path puts the input through a Python file object and the output through either
one allocation per read or the whole-output handover. Compare these contracts
separately in one release build, without a change in thread budget.

* **Blocks.** Feed `PyBackedBytes` directly to `BzReader::parallel_in_memory` (the
  sequential reader on one thread). At each `fill_buf`, copy once into an owned
  Python `bytes` and consume. Compare draining `BZ2Reader(io.BytesIO(data))`
  with `read(sys.maxsize)`, retaining only the current chunk on either arm.
  Also measure the Rust reader's lent slices through EOF with no Python output
  as a diagnostic reference. It is a different output contract.
* **Known length.** Given the correct decoded length from the caller, fill a
  single Python-owned result with `PyBytes::new_with` and the same reader. Pay for
  the initial zero-fill. Compare `mibz2.decompress(data, threads)` at return,
  with the Python result live. The length hint is additional information. Reject
  wrong lengths, still reporting errors when a stream is malformed.

Before timing, verify each returned byte against independent libbzip2 on the named
valid inputs. Compare concatenated streams, empty streams, 1/2/4/10 threads,
bytes and bytearray inputs, truncation and corruption. Match block-prefix bytes
and exceptions against the file reader. Check the invalid final stream CRC at
EOF, early cancellation, retained chunks and fused exhaustion. Any difference
blocks promotion. Include the actual pool route through the reader's test hook
on a machine outside its automatic dispatch, without timing a forced route as
production. The Linux VM is shared, so local timings are indicative only.

Run seven interleaved rounds per cell in fresh processes on Wikidata
(`bench/wikidata.json`, 209700196 decoded bytes) and text
(`research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2`), threads 1
and 4. Rotate order by round. Input loading, reference generation and
verification are outside the API interval. For streaming, time construction,
drain, Python iteration and checking each chunk's length, with no output
hashing in the timed interval. Record every row, wall, process CPU, output
length and process peak RSS. Report per-cell paired geometric mean ratios and
95% intervals on log ratios, plus median peak RSS. The raw reader reference
measures the delivery gap, never a speedup for an equivalent contract.

Advance a route for target validation if exact and either (i) at least one
Wikidata wall ratio is below 0.98 with no Wikidata cell slower beyond noise or
(ii) the route exposes the existing physically validated pool through Python
without an intermediate whole-output allocation, a distinct mechanism not
exercised by this VM. Otherwise identify what dominates and try at most one
distinct rescue. Do not treat these development criteria as production
acceptance or extrapolate VM numbers to the i9. Limit this investigation to
100 active minutes, two initial routes and one rescue, no physical spending
under this comparison. Production changes need their own path ownership,
checks and release gates. A future i9 measurement requires its own frozen
registration and independent review.

## Reproduce

From the root of the candidate tree, with the pinned Rust toolchain, Linux
CPython 3.10+ with pytest, and the exact Wikidata corpus in `corpora/`, build
the release modules locally. The shell uses the same abi3 settings as the
workstation. Keep a single pinned source checkout for the run.

```sh
set -eu
d=research/composition-probes/python-lent-reader
export CARGO_TARGET_DIR="$PWD/target/lent-release"
export PYO3_NO_PYTHON=1 PYO3_BUILD_EXTENSION_MODULE=1
cargo build --release --locked --manifest-path "$d/Cargo.toml"
cargo build --release --locked --lib --features python
export PYTHONPATH="$PWD/target/py-lent"
mkdir -p "$PYTHONPATH/mibz2"
cp "$CARGO_TARGET_DIR/release/lib_lent.so" "$PYTHONPATH/_lent.abi3.so"
cp "$CARGO_TARGET_DIR/release/libmibz2.so" "$PYTHONPATH/mibz2/_mibz2.abi3.so"
cp python/mibz2/__init__.py "$PYTHONPATH/mibz2/"
python3 -m pytest --noconftest -q -o addopts='' "$d"
mkdir -p target/lent-check
python3 "$d/measure.py" verify > target/lent-check/verified.jsonl
python3 "$d/measure.py" run target/lent-check/verified.jsonl > target/lent-check/rows.jsonl
python3 "$d/measure.py" summary target/lent-check/rows.jsonl
```

The [separate i9 registration](PHYSICAL.md) includes a real streaming hash
consumer on all reader arms. Its winner is determined by the preselected
Wikidata cell at the public reader's dispatch knee, subject to all guards.

## Physical i9 readback (15 December 2026)

Attempt `bench-python-lent-i9/20261215T135101Z-b526d66b75b4` at dispatched pin
`b526d66b75b45dac080792408825599f2682da1a` (candidate
`49ca892e1518848eedfecf8e2c7154c3321180c6` over baseline
`a17830b731fa80436a289085ddf49e9849e1b2a2`, registration
`5692f67b8b174fed433d4d70a88f3c26a84f9b5a8e0084275bf119b0d1eae56d`) completed
2/2 batches on the unrestricted 10-core / 20-CPU i9-10900K (`louis-3xs`,
`exit: 0`, `overran: false`, `effort_seconds = 170.60 + 110.54 = 281.14 s`
against 1,200 s budget, 576 timed samples). Both batch archives match their
sidecars and receipts (`batch-0000` SHA-256 `441e6be11937…`, `batch-0001` final
archive at `origin/evidence:6dcd187b26a71f1bbbae3f5a9d08e6df40232a7c`, SHA-256
`5540753b6a5220e74400c35ab37eb0551cb91a4de8fbd1321092be50a5097997`). Replaying
the frozen `score.py` verified exact pin/source identity, regime equality,
output hashes, timing boundaries and completeness.

**Frozen scorer decisions (12 paired rounds per cell, 95% Student-t CI):**
- **`py-blocks` vs `py-file`:** **`repair`** (`loss`: `text` 10T span/wall,
  `text` 20T span/wall).
- **`py-exact` vs `py-decompress`:** **`repair`** (`loss`: `wikidata` 4T, 10T,
  20T span/wall).

| Pair | Corpus | Threads | Span ms (ctrl → cand) | Derived GB/s | Span ratio [95% CI] | Wall ratio [95% CI] | CPU ratio | Peak MiB (ctrl → cand) |
| --- | --- | ---: | --- | --- | --- | --- | ---: | --- |
| `py-blocks` vs `py-file` | wikidata | 1 | 272.15 → 263.83 | 0.771 → 0.795 | 0.9708 [0.9567, 0.9850] | 0.9680 [0.9542, 0.9820] | 0.9680 | 53.40 → 47.79 |
| `py-blocks` vs `py-file` | wikidata | 4 | 66.23 → 65.81 | 3.166 → 3.186 | 0.9906 [0.9801, 1.0013] | 0.9780 [0.9677, 0.9884] | 0.9850 | 71.92 → 69.97 |
| `py-blocks` vs `py-file` | wikidata | 10 | 45.79 → 42.09 | 4.579 → 4.983 | **0.9096 [0.8656, 0.9559]** | 0.8986 [0.8589, 0.9402] | 1.0457 | 89.11 → 87.31 |
| `py-blocks` vs `py-file` | wikidata | 20 | 45.78 → 41.62 | 4.581 → 5.039 | **0.8998 [0.8687, 0.9320]** | 0.8901 [0.8614, 0.9197] | 1.0372 | 88.41 → 88.41 |
| `py-blocks` vs `py-file` | text | 1 | 23.39 → 23.69 | 0.339 → 0.335 | 0.9926 [0.9546, 1.0321] | 0.9920 [0.9543, 1.0311] | 0.9920 | 34.35 → 34.19 |
| `py-blocks` vs `py-file` | text | 4 | 14.45 → 14.44 | 0.550 → 0.550 | 1.0029 [0.9841, 1.0222] | 1.0015 [0.9832, 1.0202] | 0.9972 | 61.22 → 60.91 |
| `py-blocks` vs `py-file` | text | 10 | 14.46 → 15.73 | 0.549 → 0.504 | **1.0987 [1.0754, 1.1224]** | 1.0946 [1.0720, 1.1178] | 1.3094 | 86.85 → 88.56 |
| `py-blocks` vs `py-file` | text | 20 | 13.87 → 15.79 | 0.572 → 0.503 | **1.1311 [1.1026, 1.1604]** | 1.1274 [1.1000, 1.1554] | 1.3244 | 86.84 → 88.56 |
| `py-exact` vs `py-decompress` | wikidata | 1 | 359.67 → 307.54 | 0.583 → 0.682 | 0.8572 [0.8478, 0.8667] | 0.8637 [0.8536, 0.8739] | 0.8637 | 245.44 → 246.54 |
| `py-exact` vs `py-decompress` | wikidata | 4 | 98.76 → 115.20 | 2.123 → 1.820 | **1.1729 [1.1570, 1.1890]** | 1.1545 [1.1405, 1.1687] | 0.8361 | 287.96 → 270.75 |
| `py-exact` vs `py-decompress` | wikidata | 10 | 82.44 → 97.14 | 2.544 → 2.159 | **1.1801 [1.1625, 1.1979]** | 1.1517 [1.1364, 1.1672] | 0.8596 | 305.50 → 285.05 |
| `py-exact` vs `py-decompress` | wikidata | 20 | 82.24 → 96.86 | 2.550 → 2.165 | **1.1879 [1.1694, 1.2067]** | 1.1620 [1.1481, 1.1761] | 0.8602 | 307.96 → 285.91 |
| `py-exact` vs `py-decompress` | text | 1 | 26.50 → 24.51 | 0.300 → 0.324 | 0.9198 [0.8992, 0.9408] | 0.9242 [0.9040, 0.9450] | 0.9243 | 42.95 → 38.57 |
| `py-exact` vs `py-decompress` | text | 4 | 16.00 → 14.68 | 0.496 → 0.541 | 0.9234 [0.8968, 0.9508] | 0.9324 [0.9069, 0.9586] | 0.9424 | 74.82 → 65.44 |
| `py-exact` vs `py-decompress` | text | 10 | 15.22 → 14.97 | 0.521 → 0.530 | 0.9698 [0.9442, 0.9961] | 0.9723 [0.9477, 0.9976] | 1.2791 | 98.81 → 93.02 |
| `py-exact` vs `py-decompress` | text | 20 | 15.07 → 15.03 | 0.527 → 0.528 | 0.9835 [0.9495, 1.0187] | 0.9858 [0.9538, 1.0188] | 1.3103 | 98.88 → 93.10 |

**Diagnostic Rust references (`wikidata` 10T / 20T):**
- `py-blocks` vs Rust `mibz2-inmem-lent`: 10T `1.0773 [1.0449, 1.1107]`
  (38.78 → 42.09 ms, 5.408 → 4.983 GB/s); 20T `1.0517 [1.0167, 1.0878]`
  (39.27 → 41.62 ms, 5.340 → 5.039 GB/s). Python owned-chunk delivery is within
  5.2–7.7% of the zero-copy Rust lent reader.
- `py-blocks` vs Rust `mibz2-inmem-lent` on `text`: 10T `0.9539 [0.9298, 0.9787]`
  (16.38 → 15.73 ms); 20T `0.9641 [0.9410, 0.9877]` (16.51 → 15.79 ms).
- `py-exact` vs Rust `mibz2-whole`: 10T `1.8936 [1.8547, 1.9334]`
  (51.67 → 97.14 ms); 20T `1.8833 [1.8387, 1.9289]` (51.67 → 96.86 ms).

**Root causes and disposition:**
1. **`py-exact` (serial `PyBytes::new_with` fill) — scoped STOP.** Confirming the
   hypothesis in `PHYSICAL.md`, single-threaded `PyBytes::new_with` zero-fill
   plus single-threaded block copy into a 209.7 MB Python `bytes` object loses
   17.3–18.8% on Wikidata wall/API time at 4T/10T/20T against shipped
   `py-decompress` (which uses `#3405`'s multi-copier parallel fill), even while
   saving 14–16% CPU and ~20 MiB peak RSS (and winning by 14.3% at 1T where both
   paths are serial). Recorded as a scoped dead end in `frontier/dead-ends.tsv`.
2. **`py-blocks` (lent-block streaming iterator) — clear repair target.**
   On Wikidata at 10T/20T, `py-blocks` wins by 9.0–10.0% (`4.983` and
   `5.039 GB/s`, crossing 5 GB/s in Python streaming) with lower peak RSS. The
   sole blocker (`text` 10T `+9.9%` / 20T `+13.1%`, CPU `+30.9%` / `+32.4%`) is
   not Python overhead — `py-blocks` beats `mibz2-inmem-lent` itself on `text`
   at 10T/20T — but `BzReader::parallel_in_memory` unconditionally dispatching
   the 9-worker whole-block pool on the 1.14 MiB (`text.bz2`) input whenever
   `pool_workers_here(threads)` returns `Some(9)` (`src/read.rs:193-195`).
   Guarding in-memory pool dispatch on compressed input size (falling back to
   `StreamDecoder` on small inputs) is a distinct, unregistered rescue requiring
   its own production/qualification scope. No extra i9 run is taken within this
   1-attempt budget.

