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
