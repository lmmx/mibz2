# Review and reproduction

## Portable checks

The directory works by itself with Python 3.12 and the standard
library. Use ordinary Python with assertions enabled. In this directory
run the following commands.

```bash
sha256sum -c --quiet data/SHA256SUMS
python3 audit.py
```

[Standalone transcript](data/standalone.txt). No corpus, network,
compiler, git or workstation needed. The verifier checks the original
failure prefix and observed parity ledger, executable and loop hashes,
every archived family digest and the repeats across both layouts.
It recalculates the finite checks, aggregate prices, footprint,
round-by-round estimates, confidence intervals, order splits and
post-decision sensitivities, including the free-balancing limits. [schedule_check.py](schedule_check.py)
simulates all schedules from the [numeric inputs](data/service.tsv.gz)
using a separate event list. The archive omits the original compressed
and decompressed corpora, raw letter columns, large generated query
files, build trees and executables. Their hashes and generators are
kept. The portable pass can verify the receipts and derived quantities.
Reconstructing raw LF or checking actual output bytes requires the
original inputs.

## Check against git

From this branch, with the two release tags and the earlier C4
investigation commit present in the local object store, run the
following from the repository root.

```bash
P=research/composition-probes/c4-stage-avoidance
git rev-parse 'v0.5.42^{}' 'py-0.5.42^{}'
git cat-file -e '880a799eabb4301ed24dc615050657704afd1b06^{commit}'
python3 "$P/audit.py" --pinned
```

[Pinned transcript](data/pinned.txt). The release tags both resolve
to 139e39d32f452fc86df4fcc0b93f2b9b2301da32. The previous work is
[the whole-output C4 archive](https://github.com/lmmx/mibz2/tree/880a799eabb4301ed24dc615050657704afd1b06/research/composition-probes/c4-whole-service).
[Prior file pins](data/prior.tsv) cover the probe, error generators,
calibration, census, reference inputs and schedule dependencies. The
prior census stores ×4 and h06. The first 431 positions of ×4 supply
the corresponding ×1 references. The ×1 data in this study were also
decoded independently. The pinned check rebuilds source exports,
checks prior accept and error strings, recreates numerical service
inputs with the original allocator and repeats the forecasts with
its original scheduler. No timing is repeated.

## Provenance and retained repairs

| Pin | Event |
| --- | --- |
| [fbbe161c3](https://github.com/lmmx/mibz2/commit/fbbe161c34123073e44492c174b43467fb13ea3e) | Prospective prices before source observation |
| [fcf47d510](https://github.com/lmmx/mibz2/commit/fcf47d510c863ee56503e8be673bcd6546e8bf91) | Observer, proof, first failure and the packing correction |
| [fe43c097f](https://github.com/lmmx/mibz2/commit/fe43c097fd2168e90c303683e364dcb04ffcd32c) | Conditional lookup decision frozen before implementation and timing |
| [107e8a592](https://github.com/lmmx/mibz2/commit/107e8a5924ee90d84cfaf207aaaf14aab19b21db) | Census, question pins, timing source, both executables' hashes and disassembly |
| [7aadcb384](https://github.com/lmmx/mibz2/commit/7aadcb384a56ad7509395047669ccb592784627d) | All VM sweeps and paired estimates, frozen decision and original scheduler results |
| [56901e333](https://github.com/lmmx/mibz2/commit/56901e333da22def1436a4f886041fc91e5c4b43) | Post-decision checks and portable service receipts |

* [First observer](data/first/) preserves both release-export builds,
  the 36 valid calls, 60 completed case/layout comparisons, the abort
  and a reverse patch. The missing-mass witness replaced the observer's
  invalid full-coverage assertion. Both layouts were rebuilt and the
  complete valid and malformed suites repeated. See [FORM](FORM.md).
* [First symbol extraction](data/symbols/) includes the empty assembly
  files. The extractor needed to match nested angle brackets.
  [Static checks](data/static.txt) recovered both original failing source
  hashes with the reverse patches. The published audit checks that the
  first and final timing executable digests agree. Replication only needs
  the successful extractor. There was one timing series.
* During preparation of the portable verifier, the earlier census
  lookup was corrected to use the ×4 positions for ×1, an alignment
  NOP operand was excluded from the disassembly load count and a
  missing parent directory was created for a fresh git export. None
  changed a measured row. Clippy's four suggestions about constant
  chunk sizes were retained with the exact compiled source.

## Full input reconstruction on a VM

This is a recipe for independent replication, separate from the
archived decision. It requires Linux x86-64, Rust 1.99.1 with locked
dependencies available offline, Python 3.12, GNU binutils and coreutils,
taskset with CPU 2 available, and the nine pairs in [inputs.tsv](data/inputs.tsv).
Use the earlier C4 corpus preparation and the exact hashes. The
headerless columns are name, SHA-256 of name.bz2, reference length
and SHA-256 of name. Allow several GiB of scratch space. The scripts
write their receipts beside their own source. Work in the following
fresh temporary directory to keep the archive immutable.

```bash
set -euo pipefail
P=research/composition-probes/c4-stage-avoidance
W=$(mktemp -d)
Q="$W/$P"
mkdir -p "$Q/data"
cp "$P"/*.py "$P"/*.rs "$P"/*.sh "$Q/"
cp "$P/data/"{whole.json,post-long.txt} "$Q/data/"
: "${INPUTS:?set INPUTS to the absolute path containing the nine pairs}"
export GIT_DIR=$(git rev-parse --absolute-git-dir)

bash "$Q/build.sh" "$W" > "$Q/data/build.txt"
python3 "$Q/record.py" "$W" "$INPUTS" valid > "$Q/data/valid.txt"
python3 "$Q/record.py" "$W" "$INPUTS" errors > "$Q/data/error.txt"
rustc +1.99.1 --edition 2021 -C opt-level=3 -C overflow-checks=on \
  -D warnings "$Q/geometry.rs" -o "$W/geometry"
python3 "$Q/measure.py" "$W" "$INPUTS" > "$Q/data/measured.txt"
python3 "$Q/model.py" > "$Q/data/finite.txt"
python3 "$Q/price.py" "$Q/data" > "$Q/data/price.txt"
python3 "$Q/capacity.py" "$Q/data" > "$Q/data/capacity.txt"
python3 "$Q/service.py" "$W" "$Q/data"
python3 "$Q/replay.py" "$W" "$Q/data" > "$Q/data/replay.txt"
unset GIT_DIR
bash "$Q/questions.sh" "$W"
python3 "$Q/traces.py"
python3 "$Q/schedule_check.py"
for f in columns.tsv parity.tsv geometry.tsv counts.tsv prices.tsv replay.tsv \
         wikidata-questions.sha256 wikidata-h06-questions.sha256; do
  cmp "$P/data/$f" "$Q/data/$f"
done
```

The probe uses the frozen whole-output direct entry with a fresh
process and four workers per call. It checks all returned bytes and
length against the reference. The existing probe may take a stock
fallback when capacity is deliberately denied. The observer writes
large columns to disk. Its call durations are incidental. D and J
are built from the same source. J uses exactly the two branch-alignment
arguments in [build.sh](build.sh).

For independent diagnostic replication only, keep the same temporary
directory and run the commands below. Do not append these new timings
to the archived rounds. Address and code layout can vary with toolchain
and path. Both binary pins and disassembly must be inspected.

```bash
bash "$Q/diagnostic.sh" "$W"
python3 "$Q/time_queries.py" "$W" | tee "$Q/data/time.txt"
python3 "$Q/ratios.py" "$Q/data" | tee "$Q/data/ratios.txt"
python3 "$Q/headroom.py" "$Q/data" | tee "$Q/data/headroom.txt"
```

The diagnostic uses the already verified ×1 and h06 questions, no
corpus-dependent dispatch or shared decoding. Each process prepares
all reference states and tags before timing the address sweeps.
[Timing contract](LOOKUP-PLAN.md) and [interpretation](EVIDENCE.md).

## File formats

* The temporary observer files contain nine little-endian u32s
  (place, n, m, marked thin rank, strips, bands, literal count, long
  count and long bytes), then 256 u32 counts, one u32 triple per
  strip (start, thin count of that letter so far, width shifted by
  eight plus letter), and m thin bytes. [columns.tsv](data/columns.tsv)
  gives the full SHA-256 and a second digest excluding place only.
* [geometry.tsv](data/geometry.tsv) has per-position measurements.
  [×1](data/wikidata.xz) and [h06](data/wikidata-h06.xz) are concatenated
  block traces in D place order. Each block has exactly `groups` records
  of ten little-endian u32s. Fields are family index, e, z, d, h, prefix
  ID in first-use order, local distinct terminal letters, local terminal
  stretches, right boundary (0 entry, 1 strip, 2 exit), new prefix and
  terminal pairs. [traces.py](traces.py) checks the archived aggregates
  and verifies all per-block digests, including J and ×4 copies.
* Each generated question file has four u32s (place, m, compact
  primary, name count), one base per name, then five u32s per thin
  source (site, next compact rank, tag, absolute destination, ordinal).
  Use [×1 pins](data/wikidata-questions.sha256) and
  [guard pins](data/wikidata-h06-questions.sha256). The query generator
  receives the reference LF and complete family traces outside timing.
* The four gzip timing files contain every position, monotonic duration
  in ns, visited count and checksum of the active table entries.
  [D](data/wikidata-D.tsv.gz), [J](data/wikidata-J.tsv.gz),
  [guard J](data/wikidata-h06-J.tsv.gz), [guard D](data/wikidata-h06-D.tsv.gz)
  are in process order. Round zero is the recorded warm-up.
* [service.tsv.gz](data/service.tsv.gz) holds the original C4
  per-job core ms before claim, during chase and after chase, plus
  the three allocations needed to compute the displaced pool. W4 and
  W10 refer to the VM source weights. Forecasts use ten workers and
  fresh whole-output service throughout.
