# Reproduction at the release pin

Use a working clone with origin/evidence, origin/bench-data (21f17ee6)
and origin/research/streaming-8gbs fetched. Run at the repository root
with the pinned rustc 1.99.1, Python 3.12, binutils, lbzip2 and bzip2.
All programs are offline after the input objects and Cargo deps are present.
Use a fresh disposable working directory for builds. No job registration.

```bash
set -eo pipefail
p=$PWD/research/composition-probes/reader-scan-credit
work=$(mktemp -d)
python3 "$p"/ledger.py >"$work"/ledger
diff "$p"/ledger.txt "$work"/ledger
bash "$p"/replay.sh >"$work"/replay
diff "$p"/replay.txt "$work"/replay
python3 "$p"/pairs.py

# The normal repository commands provision the registered x1 and distinct.
# In a fresh checkout with the bench-data refs above, use
# bash bench/corpus.sh
# git archive origin/bench-data prefix | tar -xf - -C "$work"
# cargo build --release --features trace --example cut
# python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json \
#   "$work"/prefix/wikidata-20261214 target/release/examples/cut corpora/wikidata-distinct.bz2
# Generate x4 and h06 only with the pinned recipe's input functions.
# No other code from the stopped investigation enters either build.
a=research/composition-probes/streaming-8gbs/i9-v2
mkdir -p "$work/$a"
git show 3f8d18710709:"$a/arms.py" >"$work/$a/arms.py"
PYTHONPATH="$work/$a" python3 -c 'import arms; arms.ROOT=arms.Path.cwd(); arms.inputs(arms.ROOT/"corpora")'
cp research/composition-probes/a6b-aos6fp-ship-i9/corpora/{text,pattern,runs}.bz2 corpora/
cp research/composition-probes/middle-workers-open/onebyte.bz2 corpora/
cp research/pooled-division/corpora/{records,random}.bz2 corpora/
(cd corpora && sha256sum -c "$p"/inputs.sha256)

unset RUSTFLAGS CARGO_TARGET_DIR
flags='-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp'
for arm in base tested; do
    tree=$work/$arm
    mkdir "$tree"
    git archive 139e39d32 Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples tests benches | tar -xf - -C "$tree"
    if [[ $arm == tested ]]; then (cd "$tree" && git apply "$p"/successor.patch); fi
    (cd "$tree" && cargo build --release --locked --example ab)
    (cd "$tree" && RUSTFLAGS="$flags" CARGO_TARGET_DIR="$work/j$arm" cargo build --release --locked --example ab)
    rustc -O --edition 2021 "$p"/check.rs --extern mibz2="$tree"/target/release/deps/libmibz2.rlib -o "$work/check-$arm"
    timeout 300 "$work/check-$arm" edge corpora/{wikidata,text}.bz2 > "$work/$arm.edges"
done
diff "$work"/{base,tested}.edges
mkdir "$work"/raw
for file in corpora/{text,records,random,pattern,runs,onebyte,wikidata,wikidata-h06,wikidata-x4,wikidata-distinct}.bz2; do
    f=$(basename "$file" .bz2)
    "$work"/check-base 10 "$file" > "$work/raw/$f"
    "$work"/check-tested 10 "$file" | cmp - "$work/raw/$f"
    case "$f" in
        wikidata-x4) cat "$work"/raw/wikidata{,,,} | cmp - "$work/raw/$f";;
        wikidata-distinct) grep 91036a885aaad bench/wikidata-distinct.json;;
        *) lbzip2 -dc -n1 "$file" | cmp - "$work/raw/$f";;
    esac
done
(cd "$work"/raw && sha256sum -c "$p"/outputs.sha256)
export MIBZ2_WIKIDATA=$PWD/corpora/wikidata.bz2
(cd "$work"/tested
 export CARGO_PROFILE_TEST_OPT_LEVEL=1 CARGO_PROFILE_TEST_DEBUG=0
 cargo test --locked --features kernel-hits --test kernel_routes --test reader_panic --test corpus -- --test-threads 1 --nocapture
 cargo test --locked --features kernel-hits --test read_api -- --test-threads 1
 cargo test --locked --features kernel-hits --test decode -- parallel_any_chunking multi_stream crc_errors reader_stops_early --test-threads 1)

fp=("$work"/base/target/release/.fingerprint/mibz2-*/lib-mibz2.json)
python3 "$p"/build_scan.py "$work"/tested/src "${fp[0]}" "$work"/scan
python3 "$p"/diagnose.py "$work"/tested/src "${fp[0]}" "$work"/observe
bins=("$work"/{base/target,tested/target,jbase,jtested}/release/examples/ab)
python3 "$p"/parity.py "$work"/scan "$work"/observe "${bins[@]}"
# With build and test load removed, run these separately.
"$work"/scan corpora/wikidata{,-x4,-h06}.bz2 > "$work"/scan.txt
"$work"/observe corpora/wikidata{,-x4,-h06}.bz2 > "$work"/observe.txt
python3 "$p"/screen.py "${bins[@]}" > "$work"/samples.jsonl
gzip -n "$work"/samples.jsonl
# The parent high-water mark contaminates screen.py's rusage maxima.
# Follow the correction in MEMORY.md. Time is always from the first pass.
bash "$p"/rss.sh "${bins[@]}" > "$work"/rss.txt 2> "$work"/rss-launcher.txt
cp "$p"/summary.py "$work/"
python3 "$work"/summary.py
python3 "$p"/coverage.py "$work"/tested/src "${fp[0]}" "$work"/raw > "$work"/coverage.txt
```

The Release and JCC32 binaries are separate fat-LTO builds. The paired
scan uses one binary, one scanner implementation, a full resident slice,
one recycled buffer and a toggle supplying the hint state. It has no file
reader, channel seams or worker inversion. It checks all compact fields
and bytes untimed before measuring the loop with aggregate fingerprints.
The additional timing instrument runs separately, unchanged construction.
Differences in link addresses and executable hashes across build roots are
expected. The opcode checks are scoped to compact Huffman and magic lookup.
The full-grid sample order is encoded in screen.py. No outlier filtering.
To re-score the archived local data without building anything run
`python3 research/composition-probes/reader-scan-credit/summary.py`.
The script joins the separate memory rows only after strict order, cell,
hash and byte-count checks. For a timing-only view use `--timing`.
