# Expanding directly into Python-owned bytes

This untimed diagnostic composes #3430's caller-owned destination with
#3432's private abi3 result allocation. It changes neither registration
and has no separate i9 attempt. The return tuple includes a diagnostic
boolean, true only for direct placement. The caller must know the size.

`PyBytes::new_with` creates and zeroes a private Python object. With
the GIL detached, the same workers that checked the block lengths and
inverted the data expand directly into disjoint mutable slices of that
object. The Python reference is returned only after all workers join,
the chain and CRCs have been verified, and the length matches. On a
refusal, the ordinary stream reader starts afresh and fills the private
destination, draining even on overflow so that stream errors take
precedence. Only a valid full-length replay can publish a result.

The zero-fill still incurs a serial first touch. The demonstration uses
`OSError` for decoder errors and bounds the worker count to ten. Production
would use the package's own `DecodeError`, dispatch policy and ABI checks.
This is a correctness and ownership probe. It provides no speed estimate.

On the diagnostics branch from the repository root, run

```sh
D=research/composition-probes/pool-contiguous-output/diagnostics/python
PYO3_BUILD_EXTENSION_MODULE=1 PYO3_NO_PYTHON=1 CARGO_PROFILE_DEV_DEBUG=0 \
    cargo build --locked --manifest-path "$D/Cargo.toml" --target-dir "$PWD/target/py"
cp target/py/debug/lib_placed.so target/py/_placed.abi3.so
PYTHONPATH="$PWD/target/py" python3 "$D/test_placed.py"
```

With all seven known-good corpora available locally, also run

```sh
A=research/composition-probes/a6b-aos6fp-ship-i9/corpora
PYTHONPATH="$PWD/target/py" python3 "$D/check_files.py" \
    "$A/text.bz2" research/pooled-division/corpora/{random,records}.bz2 \
    "$A"/{runs,pattern}.bz2 "$D/../../corpora/text-x8.bz2" corpora/wikidata.bz2
```

On 15 December, the debug extension passed all six unit tests and
matched Python's `bz2.decompress` byte for byte on all seven files,
including the 209,700,196-byte Wikidata result. All seven reached
the direct path with four workers. The known-size caller supplies
enough space even for runs and pattern, which exceed the owned
vector's speculative budget. These checks do not time Python calls.
