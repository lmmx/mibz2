# Reproduce the address-plane investigation

Run from the repository root in a research checkout. These scripts create
disposable copies beneath `target` and use `corpora` for local inputs.
Leave the Git working tree at the research revision. Fetch history
containing the 0.5.31 source pin, plus the named benchmark object, before
going offline. Any primary or candidate build compiled for timing comes
from [stage.py](stage.py). Files in `target` are disposable. The reports
under `data` are historical observations. Write any fresh measurements
to a different path or use a separate disposable copy.

## Inputs and build

```sh
d=research/composition-probes/regword-elim-split-literal-osf/nibbles
git fetch --no-tags origin refs/heads/bench-data:refs/remotes/origin/bench-data
git cat-file -e a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a^{commit}
git cat-file -e 36f630fede3cc69cb7c5995becd1f69a59a372b8^{commit}
rustc -Vv
python3 "$d/fixtures.py"
python3 "$d/stage.py" stock --instrument oracle
target/nibbles/stock-direct-oracle/run corpora/train.bz2 1 corpora/train.raw
python3 "$d/stage.py" stock nib pq b3 pairs
python3 "$d/algebra.py"
for arm in nib pairs
do
    dir="target/nibbles/$arm-direct-plain"
    cp "$d/edges.rs" "$dir/"
    rustc --edition=2021 -O "$dir/edges.rs" -o "$dir/edges"
    "$dir/edges"
done
python3 "$d/checks.py" stock-direct-plain nib-direct-plain pq-direct-plain b3-direct-plain pairs-direct-plain
python3 "$d/stage.py" nib --mode api --tests
cargo test --locked --offline --manifest-path target/nibbles/nib-api-plain/Cargo.toml --lib -j1 -- --test-threads=1
```

The source object used for all comparisons is the Linux x86-64 release
tree at the second Git pin. Rust 1.99.1 (58cf8f9c35b355199727627d07ae34a4e2846d67),
LLVM 23.1.1, compile defaults for x86-64, one codegen unit, optimization
level 3 and final fat LTO. No native target flag or extra feature.
The only feature is the shipped default `out-scratch-flat`. The
`--mode direct` default skips the single hardware-admission expression.
It leaves the candidate search, allocation budget, worker cap, decode,
whole-attempt refusal and fallback intact. `--mode api` leaves that
expression in place. B3 uses `patch_c_and_e(src, False, True)` from the
existing cross-stage probe on that same source tree. The AVX2 control
checks the SHA-256 of the V4 module before stripping its clocks using
the original confirmation helper. Its earlier safety evidence and
review scope are separate in [AUDIT.md](AUDIT.md).

[fixtures.py](fixtures.py) uses the `windows` example from the source pin.
Only the optional external lbzip2 comparison was unavailable in this VM.
The 431 whole blocks from all 12 windows passed libbzip2, every listed
Rust decoder and ranged decode with block CRCs. Use
[data/fixtures.tsv](data/fixtures.tsv) to verify the local inputs.
The complete decompressed four copies have SHA-256
`02949df2160357245d83e635cb155950ad0d31d2b4b8703d8e2d1be0bd3577bf`.
The training windows are 00 and 01. The disjoint guard comprises
02 through 11.

## Stage ranking and full screen

```sh
mkdir -p target/replay
python3 "$d/screen.py" train-1-direct stock nib pq b3 --rounds 8 --budget 50 --out target/replay/train-plain.tsv
python3 "$d/shadow.py"
python3 "$d/shadow.py" --run >target/replay/shadow.tsv
python3 "$d/shadow_score.py" target/replay/shadow.tsv
```

The shadow is its own diagnostic executable. It exercises stock, V4, nib
and pairs with fresh page bookkeeping and clocked access to each live
working set after private input copies. It checks each result against
the ordinary output. Clock source is Linux `CLOCK_THREAD_CPUTIME_ID`
through the safe rustix 1.1.6 API. Each row covers one arm and block,
times in ns. Select the lower combined geometric mean ratio of nib
and pairs. The untouched timing executables contain no shadow, clock
instrumentation inside the library, environment dispatch or route logging.

```sh
winner=$(python3 "$d/shadow_score.py" target/replay/shadow.tsv |
    awk -F'\t' '$2=="combined" && ($1=="nib" || $1=="pairs"){print $5, $1}' |
    sort -n | head -1 | cut -d' ' -f2)
python3 "$d/stage.py" stock "$winner" --mode api
python3 "$d/stage.py" stock nib pq b3 --instrument meter
python3 "$d/route.py" api stock "$winner"
python3 "$d/route.py" direct "$winner"
python3 "$d/screen.py" x4-10-direct stock pq b3 --instrument meter --rounds 1 --exact --budget 100 --out target/replay/routes-direct.tsv
python3 "$d/screen.py" x4-10-direct "$winner" --instrument route --rounds 1 --exact --budget 50 --out target/replay/movement.tsv
python3 "$d/screen.py" x4-10-api stock "$winner" --instrument route --rounds 1 --exact --budget 100 --out target/replay/routes-api.tsv
```

For repeating the exact and timed cells in an empty result folder,
[screen.py](screen.py) opens every file with exclusive creation.
The order of the input arm list affects the deterministic shuffle.
[campaign.py](campaign.py) records the frozen arm lists, order seeds,
one all-byte exact check and eight balanced timing rounds per cell.

```sh
python3 "$d/campaign.py" x4-10-direct "$winner" --destination target/replay --budget 540
python3 "$d/campaign.py" hold-10-direct "$winner" --destination target/replay --budget 130
python3 "$d/campaign.py" x4-10-api "$winner" --destination target/replay --budget 280
python3 "$d/score.py" target/replay/x4-10-direct.tsv target/replay/hold-10-direct.tsv target/replay/x4-10-api.tsv
```

## Reading a raw screen

Each row starts a fresh process. The resident API interval in ns begins
after loading compressed data and ends with the ordinary contiguous Vec
or error. `consumed` adds the full little-endian u64 wrapping byte fold,
including zero padding an incomplete tail. The fold is an observation
guard. Correctness also requires the independent comparisons to
libbzip2 raw bytes. With `exact=1` the child reads and checks that file
after the fold. Do not score these rows. The raw `wall`, `usr`, `sys` and
`cpu` columns are process-level ns, including input load, output fold,
deallocation and exit, as measured by a monotonic clock and wait4. RSS
uses Linux maximum KiB, faults are counts, switches are voluntary or
involuntary, and `throttled` is the contemporaneous change in the whole
cgroup's throttled microseconds. Other jobs contribute. Length, returned
capacity, tape, budget and epoch peak are bytes. Route columns in plain
builds are unobserved zeros.

`placed` records the actual worker count only after a successful direct
attempt. An ordinary stream assembly reports epochs. Tour events count
Open entries only, so there can be many more bzip2 blocks than tours.
The separate route build includes diagnostic counters after successful
stores, including overdraw and a partially replayed page. The counts
capture logical Rust transfers. They cannot establish hardware memory
traffic or instruction counts. Reserve and epoch columns follow the
output vector. They do not inventory allocator metadata.

Use `python3 "$d/score.py" FILE...` on the uninstrumented timing
tables for every ratio, interval and pair count. Raw medians and paired
geometric means are different estimators. Ratios below one favor the
named arm for time and resource measures. Intervals use a two-sided
Student multiplier on all paired log differences. This environment was
a Xeon Platinum 8573C VM with five visible logical CPUs, a quota of
four and concurrently running builds. It does not resolve the i9 case.
