# Cost of using a pair of spelling tokens as an address

[Assignment theorem and I/O](../couples/README.md) · [Plan](PLAN.md)
· [Kernel](pairs.rs) · [Queue change](reader.rs)

12 December. Reject this realization. After removing a per-visit
function call it still costs **1.287 times** the forward segmented
tour in the three-worker pooled test on a Xeon VM. There is no
i9 result. Names that already imply the spelling can cost more to
use than a second field. The word field in the dense comparison is
obtained from an instruction whose memory operand also has to
deliver a link.

## Where the costs occur

[Adapter](adapt.py) from the same scratch archive as the earlier
[reproduction](../replication/README.md). All arms start at actual
compressed input, with the original runs, h=16 selection, full
endpoint induction, original inline and spelling tables and original
verification, block handoff and ordered fold. The additional epoch
control shortens the production queue epoch from 65536 to 4096
retained rows. This gives the cumulative counts by letter at every
region edge. It also makes the epoch check more frequent in the
chunked consumption of run records. The low ordinals in the
production queue remain u16.

The new reader adds a pair of operations to the end of induction.
First consume the counts and the bands, filling increasing sequences
of low tokens in S and a spelling lookup in aligned groups of eight.
Record just the starting address and length of each part in T.
Then scan those parts. Each letter's queue gives the chronological
indices in order, low 12 bits local to the current epoch. Fetch the
corresponding token from S and store it at the next address of the
part. Both the links and the spelling lookup use u16. This stage
is still a gather per visit. Before these two operations the queues
already encode the detailed matching. Only their **counts** are
consulted by the first operation. The second pays for using them.

Keep eight phases, 4096 positions at a time. Preallocate 96 terminal
low tokens in the last phase and make them absorbing from every high
phase. Take the anchors at the original evenly spaced chronological
positions using the list of low tokens on S. Save the successor
state of anchor i, and replace its transition with stop i. Start
after each anchor, recording each low token until the next anchor
inclusive. Emit the starting anchor with its known high bits, followed
by all recorded tokens but the last. The high bits of each state
after the first are the phase of the preceding low token. The same
step rule supplies the next lookup during ordering and the current
spelling index during emission. Restore the 96 transitions. Every
segment reaches an anchor after at least one visit. Require the
anchor map to have one cycle covering exactly m visits. This implies
all states have been seen exactly once since their ordinary successor
is a permutation. For a refusal or a short orbit the queues are still
intact and the original wiring and walk apply.

The [audit](audit.csv) uses additional overflow checks and compares
every address transition and spelling to an independent dense forward
wire for both policies. A second [comparison](report.py) matches the
counts of retained and pending ranges to the C++ construction.
[All 233 large blocks](totals.txt) with 26,567,581 visits, 30,749,440
batched advances, 1,033,545 parts. The link and spelling tables
reserve 1,179,648 bytes per active worker. New name lists used
up to 929,328 bytes capacity, part lists up to 131,072 bytes.
Capacities vary with worker reuse. The old edge arena is still
present. Even an ideal reduction in occupied cache lines would have
to pay for the gathers, extra scratch and cost of decoding a word.

## Tests

Each [first](cert.txt) and [repeat](extra-cert.txt) release binary
passed the whole byte comparison on x1 and every one of the 1,724
blocks on x4 at 1, 3 and 9 workers, without falling out of the
pool. Also [37 generated and 225 altered](altered.txt), a concatenation
and [the same repeat](extra-altered.txt), comparing bytes or the error
returned. These checks do not establish arbitrary-input coverage.

[Wall and process time](timings.csv) · [Paired results](ratios.txt).
Each launch processes the four copies, with identical driver and
build flags (Skylake target, four-core quota). Median of paired
wall ratios to the **forward segmented tour**. The phase-pair
assignment can keep remaining positions at the end of a spelling
group if the next piece has the same word, or always pad.

| Workers | Epoch only | Keep | Pad | Keep after inlining, new grid |
|---:|---:|---:|---:|---:|
| 1 | 1.0363 | 1.3486 | 1.3464 | 1.2971 |
| 3 | 1.0557 | 1.3617 | 1.3571 | 1.2869 |
| 9 | 1.0336 | 1.3471 | 1.3017 | 1.2571 |

[Callgrind 3.24](pair_sk.ir) on x1 verification exposed an outlined
writer closure costing 1.092B instructions inclusive. Test a [single
ordinary loop](inline.py) instead. [Repeat raw](recheck.csv) and
At three workers this costs .9473 of the first Keep in paired wall
time and 1.2793 of the tour in paired process time. The wall ratio
to the tour spans 1.113–1.465. No repeat beats the
tour at any worker count.

Full x1 instruction counts are [3.651B tour](tour_sk.ir),
[3.791B epoch](epoch_sk.ir), [4.839B pad](pad_sk.ir),
4.848B keep and [4.380B with the single loop](line_sk.ir).
The last trial spends 218M naming, 312M delivering, 237M ordering
and 861M spelling. The tour spends 239M ordering and 681M spelling.
The smaller representation still processes one memory-dependent
state at a time in each lane. Look for actions which remove visits
or handle several independent choices in one operation.

## Reproduction

As for [the pair construction](../couples/README.md), with the
same fixtures and compiler. Scratch path w distinct from that
study, named in absolute terms. The archived adapter produces a
private_interfaces warning in the tour module. The last two
commands use Valgrind and callgrind_annotate.

~~~sh
for mode in control epoch audit pages inline
do
  bash build.sh "$w" "$mode"
done
bash test.sh "$w" "$data"
bash recheck.sh "$w" "$data"
bash profile.sh "$w" "$data"
sed 's/for arm in .*$/for arm in line_sk/' profile.sh | bash -s -- "$w" "$data"
~~~
