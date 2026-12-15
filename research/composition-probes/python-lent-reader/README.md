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
