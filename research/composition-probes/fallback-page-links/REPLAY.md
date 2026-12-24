# Reproduce the investigation

Run from the repository root with the release source tree from 371555799, Rust 1.99.1, Python 3.12, curl, binutils, GNU tar, bzip2 and lbzip2 (here 2.5). No RUSTFLAGS. Use the repository's own windows example. Keep the matched source history for the journal input and the two data refs. To rescore existing rows only, run `python3 research/composition-probes/fallback-page-links/report.py`.

The Linux caller reads procfs task time at 100 ticks/s. Every panel uses a new process for each trial, keeps all decoded bytes and checks them against the independent output. These are screenings with a finite budget. Different hosts need their own context.

## Inputs

```sh
set -eu
D=$PWD/research/composition-probes/fallback-page-links
S=$(mktemp -d)
A=$S/arms
mkdir -p "$A/results"
cp "$D"/*.py "$D"/*.rs "$D"/verify.sh "$A/"
git fetch origin bench-data:refs/remotes/origin/bench-data evidence:refs/remotes/origin/evidence
git archive origin/bench-data windows/wikidata-20261019 | tar -xf - -C "$S"
cargo build --locked --release --example windows
python3 "$D/inputs.py" "$S/data" train
python3 "$D/inputs.py" "$S/data" held
python3 bench/wikidata.py build bench/wikidata.json "$S/windows/wikidata-20261019" \
    target/release/examples/windows "$S/data/wikidata.bz2"
for x in text wiki pattern phase source held random wikidata; do
    lbzip2 -dc -n2 "$S/data/$x.bz2" > "$S/data/$x.out"
done
(cd "$S/data" && sha256sum -c "$D/results/corpora.sha256")
```

The two English Wikipedia manifests pin all ranges of the 20261201 articles dump and their exact whole-block streams. Wikimedia eventually rotates the dump. For offline replay place the pinned raw ranges e00 through e11 and h00 through h11 in `$S/data` first. Hash mismatches abort. The release source files generate the held source control. Match the src tree and avoid extra local Rust files.

## Price, check and measure

```sh
git show origin/evidence:stream-source-pool-i9/run-20261223T230619Z.tar.gz > "$S/i9.tar.gz"
echo "382965fa50a1d172f4682f17337feb885ad9fec5cef5127ccf0c60998fae5090  $S/i9.tar.gz" | sha256sum -c -
tar xOf "$S/i9.tar.gz" run-20261223T230619Z/rows.jsonl > "$S/rows.jsonl"
for arm in base oracle; do python3 "$A/build.py" "$S" "$arm"; done
rustc --edition 2021 -O "$A/witness.rs" -o "$S/witness"
python3 "$A/ceiling.py" "$S" "$S/rows.jsonl"
for arm in paired guarded laps-count paired-clock six-clock cursor-clock staged-clock; do
    python3 "$A/build.py" "$S" "$arm"
done
python3 "$A/codegen.py" "$S"/{base,oracle,guarded,paired,paired-clock,six-clock,cursor-clock,staged-clock}
bash "$D/verify.sh" "$S"
for x in text wiki pattern phase source held random wikidata; do
    "$S/laps-count" "$S/data/$x.bz2" 0 "$(stat -c %s "$S/data/$x.out")" "$S/data/$x.out" 2>"$S/$x.laps"
done
for arm in paired-clock six-clock cursor-clock staged-clock; do
    python3 "$A/stages.py" "$S" "$arm"
done
python3 "$A/panel.py" "$S" "$A/results/paired-train.tsv" 6 text,wiki 0,4 paired
python3 "$A/panel.py" "$S" "$A/results/laps-train.tsv" 6 pattern 0,4 guarded
python3 "$A/panel.py" "$S" "$A/results/held.tsv" 10 phase,source,held,random,wikidata 0,4 guarded
P=$S/pressure
mkdir "$P"
ln -s "$S/data" "$P/data"
for arm in base guarded laps-count staged; do
    python3 "$A/build.py" "$P" "$arm" 371555799c7d587f57388020af37941104d6e313 --pressure
done
python3 "$A/codegen.py" "$P"/{base,guarded,staged}
python3 "$A/panel.py" "$P" "$A/results/workers.tsv" 6 text,pattern,wiki w6,w10,10 guarded
python3 "$A/panel.py" "$P" "$A/results/direct.tsv" 6 text,wiki w6,w10 staged
python3 "$A/report.py"
```

`build.py` extracts each arm into a scratch copy and keeps a common Cargo cache. Run builds sequentially and separately from timing. `laps-count` prints one eligibility and success row per attempted block. The counted and timed binaries are separate. Run the pressure counter like the first counter with w6, w10 or 10 in place of 0 on the training inputs. The historical raw files with .tsv extensions use tabs for streaming panels and spaces for stage tables. The scorer reads the appropriate delimiter.

## Trace-only accounting

After building guarded, compare the original test ledger with the separate ledger copy. The timed tree remains untouched. On this VM the four-core mask makes allowed physical CPUs agree with the CPU quota. No mask was used in the timing panels.

```sh
python3 "$D/ledger.py" "$S"
(cd "$S/test-guarded-ledger" && taskset -c 0-3 cargo test --locked --target-dir "$S/build" --lib)
for i in 1 2 3 4; do cat "$S/data/wikidata.bz2"; done > "$S/data/wikidata-x4.bz2"
(cd "$S/copy-guarded" && MIBZ2_X4_CORPUS="$S/data/wikidata-x4.bz2" cargo test --target-dir "$S/build" --locked --lib parallel::plan_tests::wikidata_x4_programs_accepted -- --exact --ignored)
```

## Workstation boundary

The local smoke recipe is `python3 "$D/i9/pressure.py" validate`. No machine signal follows from it. To make a future eligible pin, the holder of `fallback-laps-i9-queue` must first check the source and phase against [PRESSURE.md](PRESSURE.md). Under that separate ownership add `i9/laps.just` as `.just/fallback-laps-i9.just` and import it in the root Justfile. The exploratory check requires a real pin and a separate queue-only PR on fresh master. Apply [the lane procedure](../../../frontier/OPERATIONS.md#the-exploratory-lane). Only an independently reviewed production comparison can earn adoption evidence.

## Supplementary semantic checks

The fuzz profile turns on overflow and debug checks. The same seed supplies the starting sequence. It is a time-bounded campaign, so counts can differ. These commands use the separate trace-ledger source, without enabling the trace feature.

```sh
cd "$S/test-guarded-ledger"
taskset -c 0-3 cargo build --locked --profile fuzz --example fuzz --target-dir "$S/build"
for mode in classic read-api pipeline; do
    taskset -c 0-3 "$S/build/fuzz/examples/fuzz" 42 3923513 "$S/fuzz-fail-$mode" "$mode"
done
```
