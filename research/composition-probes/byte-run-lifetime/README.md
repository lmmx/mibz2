# Output lifetime on mibz2 0.5.42

Branch-only investigation `decoder-composition--byte-run-lifetime`. See the [screen](RESULTS.md) for timings and disqualifying memory cases.
The [account](ACCOUNT.md) explains the measurements. See [PLAN.md](PLAN.md)
and [PREDICTIONS.md](PREDICTIONS.md) for the original decisions, then
[LIMITS.md](LIMITS.md) and [HOLDOUT.md](HOLDOUT.md) for additional tests.
No root sources, allocator settings, release features or queue entries
change. All timings outside the archived recalibration are EPYC VM data.

## What the patch does

[reuse.patch](reuse.patch) applies to the two tags' common commit. It adds
an experimental endpoint taking the **previous Vec by value**. This is
only useful if the caller has consumed the previous result. No ownership
is hidden, overlapping results cannot share it, and the library retains
nothing between calls. Empty capacity, capacity over 1 GiB or more than
four requested workers goes straight to production after dropping the
argument. The cap bounds incoming reuse, not the user's decoded output.
There is no new output-size limit. There is no rollback to old *contents*.
Both success and error consume the spent Vec. Errors expose no prefix.

* Zero in the driver means the calling-thread API. In S a cleared Vec
  goes through the usual compact scanner, routing and finish. Clearing
  changes length without zeroing. If room could run short, size that
  block with rle::plan. For n inverted bytes, floor(n/5) × 259 + n%5
  bounds output, and n+64 covers the AVX2 entry reservation. The exact
  plan, when needed, uses the existing run scratch. It can itself cost
  another scan. Use fallible modest headroom (64 KiB to 8 MiB), then
  reserve just the need. This aimed to avoid doubling from an arbitrary old capacity.
  The [directed check](TAIL.md) found a scalar-tail exception.
* F additionally asks the existing queued-rank walk to settle pages.
  On a settled block compare its computed CRC with the stored one, then
  append the verified slice. If the walk returns ordinary rows instead,
  use the checked S finish. A declined constructor still takes the
  release fallback. The scanner still checks combined stream CRC and
  framing. F trades the cold scan and checksum for fused checks plus a
  block copy. It does not eliminate the copy.
* Positive requests target decode_parallel. Through four, if handed
  storage, feed the same ordered StreamDecoder with the same slots and
  input thread. Return one spent block per read and append each verified
  block in the caller. Keep the release cancellation and join. This is
  a separate schedule from its fresh parallel copiers and the exact
  same trial for S and F. The production direct route requires at least
  eight cores and no CPU quota. No C4, streaming or short-input candidate
  is incorporated. High counts are fallback checks on this VM.
* After reuse, shrink gross excess above max(1 MiB, twice length).
  In-flight memory includes one caller-supplied allocation, decoder
  scratch, bounded block queues on parallel calls and ordinary Vec
  growth. Reallocation can temporarily require old and new storage on
  allocators without remap. Allocation exhaustion can still abort like
  the release. No new unsafe operations or decoder dependencies.

## Reproduce on Linux x86-64 with AVX2/BMI1

Use the full repository including the v0.5.22 source commit, both 0.5.42
tags and bench-data at 21f17ee6f953542e4b5af5fb3642739f47c90245. From
the branch root, with Rust 1.99.1, lbzip2, Python 3.11+, strace and
taskset available, use an empty work directory outside the checkout.
The Rust windows example comes from the release. The checkout on this
branch has those same source bytes. The git archive builds ignore any
uncommitted decoder edits.

```bash
export RUSTUP_TOOLCHAIN=1.99.1
export PATH="$HOME/.cargo/bin:$PATH"
git fetch --no-tags origin bench-data:refs/remotes/origin/bench-data
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 | tar xf -
cargo build --locked --release --features trace --example windows
mkdir -p corpora
python3 bench/wikidata.py build bench/wikidata.json windows/wikidata-20261019 target/release/examples/windows corpora/wikidata.bz2
cd research/composition-probes/byte-run-lifetime
work=$(mktemp -d)
mkdir "$work/out"
python3 inputs.py "$work/data" > "$work/out/inputs.txt"
python3 distinct.py "$work" > "$work/out/distinct.txt" 2>&1
python3 build.py "$work" meter D
bash training.sh "$work" "$work/out"
python3 train.py "$work/out/train.csv"
python3 census.py "$work" > "$work/out/census.txt" 2> "$work/out/census.log"
for a in base reuse; do
  for l in D J; do python3 build.py "$work" "$a" "$l"; done
done
bash environment.sh "$work"
bash check.sh "$work" "$work/out"
bash all.sh "$work" "$work/out"
python3 positive.py "$work" "$work/out/positive.csv" limit
python3 transfer.py "$work" "$work/out/transfer.csv" primary
python3 one.py "$work" "$work/out/one.csv" breadth
python3 score.py "$work/out/one.csv"
python3 score.py "$work/out/positive.csv" "$work/out/transfer.csv"
```

The i9 figures are independently reproducible without a new workstation run.
Fetch origin/evidence and retrieve its original content-addressed blob.

```bash
git cat-file blob 45ccd7dd910e7f9cc02172b65e4e8a78338a0f7c > "$work/i9.tgz"
python3 account.py "$work/i9.tgz"
python3 by_call.py "$work/i9.tgz"
```

The clock bundle is checked by full SHA-256. The measurement overlay
alone uses nix for safe thread rusage, with its own meter.lock. The
untraced builds use the release lockfile and profiles. D is default,
J adds the repository's 32-byte fused/JCC/jump alignment. The driver
checks a hash after the timed call, then measures freeing or handing
back ownership. Independent full-byte checks use Python bz2 outputs
and differential typed errors. Each raw process record repeats its
wait4 totals on every call row. Count those totals once per process.
The first position of each pair rotates. See screen.py for the exact
affinities. CPU IDs 1–4 must be available. This VM has five visible CPUs
and a four-CPU quota. The library's topology test expects no more
physical cores than available parallelism, so use four for the suite.
Limited tests deliberately allow allocation failures and disable core
dumps. Their ratios, especially those with one pair, are not speed tests.

### Additional trial

The later [R registration](NEXT.md) is a distinct composition. R is
built by applying reuse.patch, then R.patch. R uses the S selector of
this new binary. F and parallel are not part of its claim. On rank
acceptance it places the returned rows in the already-owned fallback
lane of Scratch, leaving the column lane for intervening short blocks.
On rank refusal it restores that lane before falling back. No assumption
about the old contents or final size is needed. Before exact tail
planning it tries to reserve the format bound for the current block.
That can increase virtual capacity by up to one worst-case block,
46.62 MB. If this would cross 1 GiB or reservation fails it uses S's
exact plan instead. Neither decision certifies the input or skips CRC.

```bash
bash rescue.sh "$work" "$work/out"
python3 r_count.py "$work" > "$work/out/Rcount.txt"
PYTHONDONTWRITEBYTECODE=1 python3 summary.py "$work/out"
python3 evidence.py "$work/out"
```

The R counter run is separate from all paid comparisons. Its columns
are file, zero-based call, length, capacity, then tuples of (events,
bytes, elapsed ns) for Open scratch resize, successful speculative room
and exact tail planning. Reservation bytes are requested bounds from
current length, not growth or committed memory. The run always starts
with an empty Vec. All shell commands write to an external scratch
directory. Use a fresh one to avoid collisions with saved evidence.

### Capacity and test controls

[Directed predictions](TAIL.md) cover a scalar tail and speculative
allocation pressure. Run the following **after** rescue.sh. Under an
address-space cap some child processes are expected to abort. The
checks use fresh executables linked to each release rlib plus a small
Rust driver. J here refers to the library build. These are functional
checks, with no timed measurements. The follow-up allowance in
[tail.patch](tail.patch) applies on either S/F or R. TD applies the
allowance to reuseD, RTD to RD. See fix.sh for archive reconstruction.

```bash
python3 tail.py "$work" baseD reuseD RD > "$work/out/tail.txt"
python3 tail.py "$work" baseJ reuseJ RJ > "$work/out/tail-J.txt"
python3 tail.py "$work" readerD readerJ > "$work/out/tail-reader.txt"
python3 pressure.py "$work" baseD reuseD RD baseJ reuseJ RJ > "$work/out/pressure.txt"
bash trace-limit.sh "$work" "$work/out" > "$work/out/pressure-trace.txt" 2>&1
bash fix.sh "$work" "$work/out"
python3 pressure.py "$work" TD RTD > "$work/out/pressure-fixed.txt"
```

The unpinned library run in results/lib.txt used
`(cd "$work/reuseD" && cargo test --locked --release --lib)`.
The pinned version in check.sh uses `taskset -c 1-4`. The latter
matches the CPU quota on this machine. Neither modifies the test.
