# Does paying for a copy advance the borrower?

Prospective single mechanism diagnostic for
`decoder-composition--deferred-placement`. Frozen before any workstation
observations. [The witness](README.md) separates spelling from placement.
[Counting the CRC lookups](GEOMETRY.md) suggests that late traversal can
lose the advantage of skipping a copy. Worker savings have previously
[disappeared before issue](../../../frontier/deltas/2026-12-12-tour-release-readback.md).
Will a change to the **reader's** unit survive?

## What is supplied

The exact reviewed green PR head on `research/deferred-placement-i9`
defines **all** arms and the reducer. Common code from
`e78dad843053b7cc7f9e03add59fc19fc8e70cb2`. One resident executable,
Rust 1.99.1, release library and opt3 driver targeting Skylake on
i9-10900K with all 20 logical CPUs available. Pinned Wikidata
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`
repeated four times, 838,800,784 expanded bytes. Ten participants, one
reader and nine workers as in the earlier supplied island comparison.
The fixed concurrency probes the actual single-reader destination.
No scaling, adoption or malformed-input claim. No changes to the decoder,
API or error behaviour. This trusted-input oracle refuses any other hash.

Grant complete entropy decoding, names, links, order, the raw lap,
counts, piece cuts and a ready island spelling program. For each block
construct one program per storage policy offline, then physically clone
all four copies. Even when the opening choices are independent of the
actual completion, **construction here uses that completion**. No issue
overlap is being measured. No observation can establish a paid speedup.

- Fine cuts. The half-selector policy and trimming in [the census](GEOMETRY.md).
  3,992,660 pieces per copy including coalesced late gaps. One update per
  piece means 191,735,268 CRC table lookups.
- Coarse cuts. [III's newer projection](https://github.com/lmmx/mibz2/blob/0e554bcda55c067b655e3d02d70ed36730486b2c/research/inverse-floor/pivot.md)
  leaves 96 switches open per large block. [Only the first row of each
  pair](openings.tsv) comes from that calculation. Cut at these rows,
  their successors in row number and the primary. Recover actual text
  intervals independently. 193 pieces in each of 233 large blocks,
  one in each of 198 small ones. 4,136 short raw pieces below 32 in
  the large blocks carrying 49,260 bytes. 3,953,892 CRC lookups per copy
  for the complete coarse partition. No alternative witness is needed.

## One finite apparatus

All arms expand the spelling and compute expanded ends. A split check
passes the actual register through logical slices. A split reader visits
the slices and carries a partial word. Neither restarts at a cut.
A gather writes a private physical scratch first, then copies the slices
in order into the output loan. The same input program and order vector
are reused within each pair. Storage changes across families can change
dictionary size, locality and command count as well as traversal.

| Arm | Physical spelling order within block | Worker CRC | Reader fold | Gather |
|---|---|---|---|---|
| E | Fine, text | whole | whole | no |
| K | same | split | whole | no |
| U | same | whole | split | no |
| F | same | split | split | no |
| S | Fine, early then late, both stable in text order | split | split | no |
| T | same | whole | whole | yes |
| R | Fine, early sorted by starting row then late in text order | split | split | no |
| G | same | whole | whole | yes |
| W | Coarse, sorted by starting row | split | split | no |
| J | same | whole | whole | yes |

Within each decode include thread launch, bounded channels, expansion,
address calculation, any copies, worker verification, reader consumption,
loan return and joins. Block i goes to worker i mod 9, two reusable
loans per worker, separate warmed arenas per arm. Each checked block
is lent once, in order. Record [supply bytes](supply.txt) as pool length
+ 4 per command + 12 per count + 6 per piece, excluding vector headers,
padding and slack. Charge output, offset and scratch capacities separately.
Record process VmHWM after the wall grid. It includes all four supplies,
all arenas, preparation and the oracle. It cannot be assigned to one arm.

The child reports internal elapsed. The driver measures the Linux child
process CPU clock across each request including IPC handling in the
child. Per-block elapsed totals record ordered receive and fold separately.
Sum over workers the intervals acquiring a loan (including initial gets,
excluding final drain), producing it up to send, and the CRC within that
production time. These include scheduling and timer costs. Worker sums
overlap each other and the reader. No timer inside a piece.

## Parity, controls and budget

Single reviewed atomic recipe `bench-deferred-placement`. The ordinary
cooperative grids time whole commands or the decoder A/B protocol. Here
the command includes substantial common preparation and would measure
a different quantity. No ad hoc arm, input, executable or restart.
One attempt, expect 4 minutes, 590 s timeout plus 10 s kill grace for
the build and experiment together. Local preparation budget two hours
from 16:46 UTC. No extra attempts for unavailable counters. Keep the
branch for exact submission. No signal or queue entry in registration.
Defer to #3099 and release demands. Use ordinary striated run admission
within capacity, queue lease and verification before any dispatch.

One untimed, full byte comparison per arm against libbz2
`3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`,
then one warm decode per arm. Every decode checks the 1,724 block CRCs,
48 combined CRCs, output length and full ordered fold 2207528678264994632.
Reset the little-endian u64 fold only at block boundaries, adding
remaining bytes individually. Require the accelerated CRC available.
The [driver](physical.py) takes package temperature immediately before each
wall decode. Require clean tracked tree, exact receipts, pin, hashes,
supply, host and toolchain, driver completion and full ordered grid.
Absent temperatures or a spread above 5 °C across arm medians void
the comparison. Keep failed and partial attempts.

12 matched rounds, one observation per arm in each. Python Random(12121658)
shuffles EKUFSTRGWJ onto the ten labels. Shuffle the ten rotations modulo
ten of 0192837465. Within this square each arm occupies each position
once and each ordered pair occurs once as immediate neighbours.
Reshuffle the same label vector for round 11 and reverse it for round 12.

## Rule

Use raw ns. Compute **(R − G) − (W − J)** within each round before taking
medians. Positive means a greater relative advantage for gathering in
the fine regime. SUPPORTED if median at least 5 ms and third ordered
value positive. BELOW if tenth below 5 ms. Otherwise UNRESOLVED.
This is a material change in relative cost. A strict reversal additionally
requires third R − G positive and tenth W − J negative. Report both
flags, even when they differ. A single architecture diagnostic. No
promotion, multiple hypothesis search or requirement on a future design.

Report paired medians and order statistics 3 and 10 for elapsed and
diagnostic timers. K−E, U−E and F−E isolate the call boundaries at fixed
order. F−U and F−K put each on top of the other. F−U−K+E tests
non-additivity. S−F, R−S, G−T include any change in the spelling program.
S−T is a third matched direct versus gather contrast. These explanatory
contrasts do not replace the primary rule. Compare absolute costs with
83.8800784 ms for 10 GB/s before pricing missing work.

After wall samples, where available, obtain three separate IMC panels on
EFRGWJ, island harness shuffle for rounds 1–3. Per cell measure a 250 ms
quiet sample and four consecutive decodes under separate perf handshakes.
Subtract the quiet byte rate times active duration, divide by four.
System-wide read plus write GB, no privilege changes. Missing, partial,
multiplexed, negative or invalid counters mean unknown traffic. This
pass cannot change the wall decision. No extrapolation to isolated traffic.

## Reproduction

Local checks only. The referenced projection commit is needed to
regenerate the supplied row pairs, never on the i9. From the root with
the pinned corpus and offline Rust dependencies available.

```sh
set -eo pipefail
p=research/composition-probes/deferred-placement
pin=0e554bcda55c067b655e3d02d70ed36730486b2c
git fetch origin "$pin"
mkdir -p target
w=$(mktemp -d target/placements.XXXXXXXX)
git archive "$pin" 'research/inverse-floor/*.hpp' | tar x -C "$w" --strip-components=2
g++ -std=c++20 -O3 -Wall -Wextra -pedantic -I"$w" "$p/openings.cpp" -o "$w/openings"
"$w/openings" corpora/wikidata.bz2 | cmp - "$p/openings.tsv"
(cd "$p" && python3 -B -m unittest)
python3 -B "$p/physical.py" smoke "$w/local"
```

For the verified extracted evidence directory R use
`python3 -B "$p/physical.py" score "$R" | cmp - "$R/outcome.txt"`.
