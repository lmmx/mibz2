# Replaying the control

From the repository root at the P0a commit, set P to
`research/composition-probes/stable-strip-positions` and W to a fresh
absolute scratch directory. Keep the branch pin in `build.py`.
Use the pinned toolchain and locked dependencies. Need git, bzip2,
lbzip2, Python 3, binutils, and Valgrind 3.24.0 for simulation.
The corpus check needs the locally fetched bench-data history.

```sh
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 | tar -xC "$W"
cargo build --release --locked --example windows --example cut --target-dir "$W/build/tools"
python3 bench/wikidata.py build bench/wikidata.json "$W/windows/wikidata-20261019" "$W/build/tools/release/examples/windows" "$W/wiki.bz2"
bzip2 -dc "$W/wiki.bz2" > "$W/wiki.raw"
for e in raw bz2; do
    cat "$W/wiki.$e" "$W/wiki.$e" "$W/wiki.$e" "$W/wiki.$e" > "$W/x4.$e"
done

for M in census fallback; do python3 "$P/build.py" "$W" stock "$M" D; done
all=18446744073709551615
STRIP_TRACE="$W/stock.trace" "$W/bin/stock-census-D" visit "$W/wiki.bz2" "$W/wiki.raw" 0 "$all" > "$W/stock.tsv"
cmp "$W/stock.tsv" "$P/results/stock.tsv"
"$W/bin/stock-fallback-D" visit "$W/wiki.bz2" "$W/wiki.raw" 0 "$all"
for L in D J; do
    for M in sim whole; do python3 "$P/build.py" "$W" stock "$M" "$L"; done
    for c in wiki x4; do "$W/bin/stock-whole-$L" whole "$W/$c.bz2" "$W/$c.raw" 10; done
    bash "$P/simulate.sh" "$W" stock "$L" 217
done
python3 "$P/profile.py" "$W" stock 217 117 "$W/P0"
```

Expected SHA-256 digests follow. Absolute paths, allocator alignment
and process IDs can change individual binary or raw simulator digests.
Use the census and disassembly, not a binary hash alone, to confirm
the route. Raw simulations are intentionally kept outside the tree.

| file | SHA-256 |
|---|---|
| wiki.bz2 | 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 |
| wiki.raw | 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf |
| x4.bz2 | 0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e |
| x4.raw | 02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf |

The front trace is a concatenation of little-endian u32 arrays
`n,m,mark,ns,thin[256],thick[256],rows[256],strip[3*ns]` for all
direct attempts in ascending block order. The census writer appends.
Use an absent path for each invocation.
