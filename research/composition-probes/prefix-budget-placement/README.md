# Direct output from a block budget

Isolated Rust implementation on 0.5.29. The [protocol](PROTOCOL.md)
names the paid i9 precedent and the limits on inference. This code is
a new development candidate, without adoption or dispatch authority.

Instead of taking the smaller of two totals, sum the smaller charges
for each candidate. A few hundred tiny blocks no longer contribute
hundreds of MiB of nominal space. For each span, compute a capacity
charge and a scheduling weight. The level governs the maximum charge.
A one-block member cannot claim twenty-four times its compressed length.
The number of compressed bits vs the sum of row weights selects the
measured physical concurrency class. No learned table or extra pass
over the payload is used.

The final destination is zero-initialized by a fallible allocation. The
OS may implement that with lazy first touch. The existing linear planner
borrows this entire initialized slice for one invocation. Every split
uses the actual plan, with an explicit size check. Running out of room,
excess candidate count, ambiguous block boundaries or any decode failure
drops the attempt. Production determines the final result on refusal.

## Reproduce the four-worker comparison

Use a full clone with research/pool-contiguous-output and
research/pool-contiguous-output-linear fetched. Set W to the compressed
bench/wikidata.json input. Run from here on Linux with rustc 1.99.1, CPUs
0–3 and a fresh directory d. The three other fixtures are checked in.

```sh
d=/tmp/new-placement
mkdir "$d"
cp "$W" "$d/wikidata"
cp ../whole-pool-parallel-copy/text-x8.bz2 "$d/text-x8"
cp ../a6b-aos6fp-ship-i9/corpora/text.bz2 "$d/text"
cp ../../pooled-division/corpora/random.bz2 "$d/random"
python3 -B stage.py "$d/a" stage full lib drive
for f in wikidata text text-x8 random; do
    "$d/a/drive" forecast "$d/$f" 10
    "$d/a/drive" exact "$d/$f" 4
done
git show 39bc105bb927e1b77f5f3afe54dcfa71df0b08bb:research/composition-probes/pool-contiguous-output/diagnostics/pressure.py > "$d/pressure.py"
python3 "$d/pressure.py" "$d/a/drive"
python3 -B bench.py "$d/a/drive" "$d" "$d/first" 4 16 581320 shipped vector linear budget
python3 -B score.py "$d/first" shipped
python3 -B score.py "$d/first" vector
```

The driver reports zero workers for public fallback. At a requested ten
the projection is 10 workers for Wikidata, 8 for each text size and 3
for random. The VM's real hardware guard declines. The comparison prices
the forced construction at equal requests. The counters include warmed
file input in process high water, while timing starts from resident
input. Each timed process consumes every output byte and checks the
length and LE64 sum, with byte-for-byte verification in a separate
process first. Fresh processes avoid retaining another arm's scratch.

The original 680 MiB [address-space probe](data/pressure.log) now passed
all three inputs directly with four workers and again via the 48 MiB
recovery gate. Width and capacity are visible in [the rehearsal](data/accept.log).
These examples exercise specific allocation failures. They do not prove
that the entire decoder can handle arbitrary allocator failure.

## Four-worker results

The first run used the 0.5.29 tree. During development #3468 changed
the full-count, four-worker default, so the second predeclared run
on 15b5aaa03 replaces it for comparisons with current production.
The table gives budget/control geometric means and pointwise 95%
paired log intervals on that newer tree. Time ratios below one win.
Each row has 16 fresh-process pairs. The API medians on Wikidata were
211.17 and 178.59 ms. A measure of CPU here is the process tick
counter at 100 Hz. Peak RSS includes input and all live workers.

| input | API against current | through every byte | CPU | peak RSS | API against #3430 | API against linear |
|---|---|---|---|---|---|---|
| Wikidata | .885 [.814, .961] | .897 [.832, .966] | 1.011 | .984 | 1.006 [.929, 1.090] | .650 [.603, .700] |
| text | .829 [.707, .973] | .839 [.716, .984] | 1.045 | 1.142 | 1.072 [.838, 1.372] | .822 [.651, 1.038] |
| text ×8 | .794 [.712, .886] | .804 [.724, .893] | .857 | .890 | .961 [.862, 1.071] | .714 [.640, .796] |
| random | .800 [.672, .951] | .799 [.669, .954] | 1.009 | 1.128 | 1.111 [.981, 1.257] | 1.021 [.874, 1.192] |

The earlier Wikidata ratio against 0.5.29 was .651 [.573, .740].
Using that number for current production would overstate the win.
The direct version #3430 is statistically unresolved against this
one across these cells. The new result is the retention of its
speed while reducing speculative capacity and recovering from a
refused large allocation. A rising small-input high-water mark
(+14% text, +13% random) and the i9 long-text losses of #3430 are
real concerns. No transfer or adoption decision follows from the VM.

Replay the second set using the same inputs as above.

```sh
python3 -B stage.py "$d/b" stage full current lib drive
python3 -B bench.py "$d/b/drive" "$d" "$d/current" 4 16 630125 shipped vector linear budget
for control in shipped vector linear; do
    python3 -B score.py data/first "$control"
    python3 -B score.py data/current "$control"
done
```

The [same address-space check at ten requested threads](data/pressure10.log)
selected eight workers in each direct case. To reproduce, pass
`"10", "write"` after `path` in the pressure driver's child argv.
The [padded metadata checks](data/pad-test.log) used `pad.py` from
the same pinned diagnostics directory and `b/drive exact` on both
files. The short padded stream returns 15 bytes directly. The 69 MiB
table reproduces BlockTooLarge at block 0, bit 32, including in the
guarded arm.

## Safety and inherited code

[linear.rs](linear.rs) is byte-for-byte the safe planner from
39bc105bb927e1b77f5f3afe54dcfa71df0b08bb,
`src/placed/contiguous.rs`, SHA-256
`628ec062586de83d2efe658157dcd08768bc4ae801cc69582ead11283558e31a`.
Its parent forbids unsafe code. Only its discovery, planning, disjoint
placement and final validation are used by the new arm. The bounded
growth arm and its tests are kept for parity.

[zero.rs](zero.rs) transfers one successful global allocation into
one Vec. Its two safety comments cover nonzero size, layout, alignment,
initialization, ownership, null returns and unwinding. No raw pointer
remains live as a separate owner. Run `python3 -B check_zero.py "$d/check"`
on Linux with the named Miri nightly installed. The [record](data/safety.log)
includes native randomized differential testing, a real allocation
refusal, strict-provenance Miri, and four separately detected changes
to the size, initialization or ownership contract. This does not
make scratch allocations fallible, guarantee success under all
memory pressure, or replace the required independent B5 review.

## Transfer addition

The [combined prospective registration](TRANSFER.md) carries the
same decoder into a one-call ×4 comparison at ten unpinned threads.
A [separate parity process](data/x4-exact.log) on the VM checked
838,800,784 bytes, comparing production, the forced 10-worker arm
and an independent SHA-256. The [staged release pressure test](data/transfer-pressure.log)
passed all 18 children against independent output digests. The direct
worker counts were four and eight at four and ten requested threads.
The 48 MiB limit always exercised public recovery. No ×4 timing
data were collected for this extension.
