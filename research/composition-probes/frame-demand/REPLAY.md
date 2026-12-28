# Reproduction and custody

Use a scratch parent. Work from the research branch and leave its production directories untouched. Rust 1.99.1, Python 3, GNU userland, libbz2 and lbzip2. Original readback PR #4152 at a5d34f78, frozen recipe PR #4139 at 58b4ce5b (do not use a later head). The archive is read-only. Example setup from the parent with the research repository named mibz2

```sh
git -C mibz2 worktree add -d ../base b1ae85b5fc506e857441ca9871f6a59bf9b482ae
mkdir pin bin cache archive
git -C mibz2 archive 58b4ce5b:research/composition-probes/frame-pool-i9 | tar x -C pin
git -C mibz2 fetch origin evidence:refs/remotes/origin/evidence
git -C mibz2 show origin/evidence:frame-pool-i9/run-20261227T192942Z.tar.gz >receipt.tgz
sha256sum receipt.tgz # require 6c279b34109baf27422dc9a3bb369449cabfadba1ab838fc4f0a18b52b69486a
tar xzf receipt.tgz -C archive
cp -r pin base/research/composition-probes/frame-pool-i9
git -C base fetch origin 21f17ee6f953542e4b5af5fb3642739f47c90245
git -C base archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows | tar x -C base
(cd base && bash bench/corpus.sh && python3 research/composition-probes/frame-pool-i9/inputs.py ../cache ../files.json)
mkdir lab
cp mibz2/research/composition-probes/frame-demand/*.{py,patch,sh,c} lab/
cd lab
for a in base lazy frames demand pools private toggle; do bash build.sh "$a" || exit 1; done
python3 checks.py
python3 price.py ../archive/*/runs.jsonl >i9.csv
sha256sum ../bin/* >binaries.sha256
python3 grid.py check >exact.txt
python3 damage.py >damage.txt
(cd ../vm-demand && cargo test --locked --lib -- --test-threads=3)
mkdir ../census
cp -r ../vm-demand/{src,Cargo*,examples,tests,benches,README.md,rust-toolchain.toml} ../census/
(cd ../census && python3 ../lab/instrument.py && bash ../lab/census.sh) >census.txt 2>&1
gcc -O2 -shared -fPIC -Wall -Wextra cost.c -o ../cost.so
python3 ledger.py >cost.csv
python3 grid.py time >vm.jsonl
gzip -n vm.jsonl
python3 price.py vm.jsonl.gz >vm.csv
```

Use new empty staging directories. Record the VM topology assertion separately as described in the results. No affinity changes for measurements. Retain errors. The census is a separate instrumented binary, never timed. Modes 0 ordinary, 1 first reservation one byte, 2 checked overflow instead of storage, 3 no tape loans, 4 damaged block checksum. Ledger round zero is a census only. Allocator probes outside the grid include manual strace and size checks during setup. No use of their wall times.

The separately frozen physical recipe can be inspected with `bash ../lab/qualification.sh` at the root of the disposable base checkout. It materializes a new directory, never queues, signals or executes a run. Do not run #4139 again. In the new recipe the scorer's frames slot means only the repaired pool. Keep the historical registration, verdict and owner gates separate.
