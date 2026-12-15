# Logical writes and parity

Untimed diagnostics on the sources of #3430, pin
`a5ae4b37e3a961a3e2a38b159eeaed4508ca7640`. Dispatch only that reviewed
pin. This supplementary branch has no measurement authority.

## Reproduce

Use the repository's checked Wikidata file. From the repository root run

```sh
D=research/composition-probes/pool-contiguous-output
A=research/composition-probes/a6b-aos6fp-ship-i9/corpora
cargo build --release --example ab --locked --features pooled-division
for tool in ledger parity; do
    rustc --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
        -L dependency=target/release/deps "$D/diagnostics/$tool.rs" -o "target/$tool"
done
target/ledger corpora/wikidata.bz2 "$A/text.bz2"
target/parity corpora/wikidata.bz2 "$A/text.bz2" "$D/corpora/text-x8.bz2" \
    research/pooled-division/corpora/{random,records}.bz2 "$A"/{runs,pattern}.bz2
```

The parity diagnostic checks every byte in an unaligned guarded destination
and the returned vector against `decode_parallel`. Only the four registered
cases must fit the speculative vector. The caller path must always use the
supplied space.

## What direct expansion removes

The counter parses each block, inverts its column, expands RLE1 and checks
the decoded CRC. It uses the public symbol representation. The compact
representation preserves the run predicate, which uses the logical symbol
count and the predicate `symbol <= 1`. It then replays the offsets and
write lengths in `src/rle.rs::unrle_in_place` for a records block. A
column block would otherwise produce an intermediate expanded buffer.
Each arm still writes the whole final result once.

| Input | Blocks | Records route | Decoded bytes | Shift and resize | Other writes on records route | Column output | Avoided writes |
|---|---:|---:|---:|---:|---:|---:|---:|
| Wikidata ×1 | 431 | 383 | 209,700,196 | 49,900,464 | 186,549,187 | 465 | 236,450,116 |
| text | 8 | 8 | 7,937,675 | 7,937,044 | 7,932,975 | 0 | 15,870,019 |

The counted store lengths are 1.128× and 1.999× the final output.
They exclude allocation, any bulk zeroing or remapping of the vector,
metadata, inversion and CRC reads. Some copies can stay cache-resident,
and a compiler can elide dead writes. Only the physical comparison can
say whether the difference in logical work reduces elapsed time.

## Local results, 15 December 2026

The release build returned exactly the production bytes through both APIs
for all seven inputs. Wikidata, text, text ×8, random and records used
direct placement for both. Runs and pattern took the exact fallback only
for the estimated vector. The borrowed destination was a 17-byte-offset
slice between two checked guards. On the superseded 900,000-byte allowance
the text vector had indeed fallen back, as review 6349176289 predicted.
That check stopped before any timing of the old candidate.

An overlong but syntactically valid Huffman code-length prefix returned
the identical production error `BlockTooLarge` at block 0 bit 32. The
short no-op version decoded normally. Reproduce with

```sh
python3 "$D/diagnostics/pad.py"
rustc --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
    -L dependency=target/release/deps "$D/diagnostics/limit.rs" -o target/limit
target/limit target/overlong.bz2
```

The frozen VM diagnostic used four requested threads, four paired rounds
in fresh processes, order AB, BA, BA, AB, with A the production API.
`pilot.py` ran the release `ab child` commands directly. It records
successful subprocess termination, verifies decoded hashes and lengths
and includes CPU and RSS. The raw rows are in [vm.jsonl](vm.jsonl).
These diagnostics consumed four of the eight local rounds for this variant.

| Input | Arm | Median API ms | Median wall ms | Median process CPU ms | Median peak KiB |
|---|---|---:|---:|---:|---:|
| Wikidata | production | 2107.66 | 2568.30 | 1904.60 | 300370 |
| Wikidata | direct | 1106.58 | 1490.95 | 1086.80 | 244390 |
| text | production | 228.33 | 244.55 | 136.95 | 40824 |
| text | direct | 286.69 | 296.75 | 165.30 | 46030 |

The candidate returned earlier in all four Wikidata pairs and one text
pair. The shared VM was severely oversubscribed. Summed run-queue time
reached 14.57 seconds on one Wikidata control. The paired text ratios
span 0.54 to 1.72 and expose no reliable phase attribution. The small
eight-block workload still warrants scrutiny of worker startup and
scheduling. Both text sizes retain the registered i9 guard. These VM
diagnostics support no physical speed, transfer or adoption claim.

## The constrained-address-space exclusion

The production limitation in the registration is reproducible. On Linux,
Python 3.11 or later, build the release library as above, then run

```sh
rustc --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
    -L dependency=target/release/deps "$D/diagnostics/pressure.rs" -o target/pressure
python3 "$D/diagnostics/pressure.py" target/pressure
```

The driver reads its whole input, then decodes at four threads and emits
every byte for an independent SHA-256 comparison. The subprocess alone has
a 680 MiB address-space limit, no core dumps and two glibc arenas. Three
80 MiB results derive from concatenated base64-encoded seeded noise with
a ratio close to 1.32, following #3294 review 6323285680.

At the reviewed pin the three public controls passed. The research arm
passed with 1 MiB BZh9 streams. With 1 MiB BZh1 streams and 64 KiB BZh9
streams its requests for 880 MiB and 1 GiB respectively failed by SIGABRT.
See [the raw output](pressure-reviewed.txt). The limit and the input shapes
are external to the registered i9 development screen. The result blocks
production as-is, even if the four registered cells at every thread
count meet their performance guards. The caller-owned route makes no
output reservation and is unaffected.

A second local variant will test fallible bounded growth. It must match
every public control here, preserve the direct-path parity guards and
recover through the production decoder when the destination cannot grow.
No further physical attempt is authorised.

## Read the one registered attempt

On this diagnostic branch with a full checkout, run from the repository
root, with no measurement fixture override

```sh
D=research/composition-probes/pool-contiguous-output
git fetch -q origin refs/heads/evidence:refs/remotes/origin/evidence
python3 "$D/diagnostics/test_readback.py"
python3 "$D/test_score.py"
python3 "$D/diagnostics/readback.py"
```

The readback reads only local Git objects. It checks the dispatch SHA,
registered plan and scoring inputs, cooperative receipts and finality,
the evidence commit, archive SHA-256 and size, and the attempt recorded
inside the archive. It reads just the named regular files in a temporary
directory and invokes the unchanged scorer. A missing receipt, partial
attempt, mismatched pin or corrupt archive produces no decision. Follow
the recovery procedure for failed publication. Never repeat the attempt
to recover missing receipts.

The transport test uses the existing whole-output placement final
archive as an unrelated two-batch fixture. Five transport tests and
nine synthetic decision tests passed on 15 December. These exercise
the reader only. They supply no timings for direct placement.

The [fallible growth follow-up](https://github.com/lmmx/mibz2/blob/d5944a86d64c966f588e640f5841e160d821f930/research/composition-probes/pool-contiguous-output/diagnostics/epochs.md)
passed the constrained inputs and explicit fallback checks. It has no
physical timing authority. The [private Python bytes probe](python/README.md)
is also untimed.
