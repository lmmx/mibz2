# Retire lower destinations on contact

A safe Rust overlay at the real narrow induction call. The prepared
input, flat tape, dictionary representation, edge writer and consumer
are the production ones. The [protocol](PROTOCOL.md) was frozen before
measurements. No change to any other investigation or decoder default.

**One useful implementation is a6**. In stock, two mutable lists are
closed with terminal prefixes and then shortened by n rows. The lower
prefix is never a tail in those n steps. Represent that entire prefix by
coordinates. In its place in a node, keep either two live links or
TAG plus a final left position. If a split takes the right v rows of
a terminal of width u at d, those rows already have final address
d + u - v. Both parts remain terminal. At the end, no lower list walk
is owed. Reserving 16 high link values makes an unambiguous tag for
all 900,000 possible coordinates. Larger arenas, wide blocks and
uncertified widths retain an exact fallback. A failed tape has not
written the header used for the fallback.

The upper order still has a terminal prefix. Only an interior slot
needs a valid successor. Both tails can point to stale successors.
Read the two tail records directly. For upper tail X of width u and
lower tail Y of width v, discard a shared tail if X == Y. Otherwise use
the same flat concatenation of X then Y and charge the following moves.

* When u > v, shorten X. Pop Y from the lower side and insert it
  immediately after X on that side or give it its final destination if
  X is already terminal. If X was the old predecessor of Y, Y stays
  last. Its stale successor is harmless.
* When u <= v, keep X in both the strict and equal case. X takes the
  upper successor of Y. Its upper predecessor is Y when u < v,
  predecessor(Y) otherwise. The same three link writes implement both
  choices. Y shrinks or disappears. No lower interior is changed. If X
  had followed Y, X remains the last upper node. In that adjacent case
  the apparent self-successor on X is just the dead tail link.
* After n rows the last upper successor becomes zero and the lower
  coordinates are ready. Use the original sealer in the original order.

The other forms in the series locate the physical costs. a1 lowers
both lists to singly linked positions and a map between them. a2 links
retired upper slots forwards so the last reversal disappears. a3 gives
each thick strip the same provisional slot in both orders. a4 keeps
direct pairs of links only on the active interiors and lets tail
successors go stale. a5 gives even positions to strips and odd positions
to gaps, computing both neighbours at once. a6 uses a4's numbering with
the shared strict/tie splice above. The paired-gap control uses a single
shared predecessor on strict moves but has to walk the lower order to
recover the coordinates.

## Replay

Fetch master history and the pinned research branches research/inverse-floor,
research/paired-gap-endpoint, physical-invention and research/output-page-domains.
Use a fresh directory, python3, Rust 1.99.1, Linux x86-64, the verified
bench/wikidata.json compressed file in W and a local CPU in place of 2 if needed.
The isolated staging uses as_chunks_mut on that compiler. A production
port would need a safe view at the project's MSRV.

```bash
d=/tmp/slot/work
bash prepare.sh "$d"
bzip2 -dc "$W" > "$d/ref"
cat "$W" "$W" "$W" "$W" > "$d/x4"
python3 stage.py "$d/a6" phase forward fixed tails bridge
taskset -c 2 "$d/a6/probe" "$W" "$d/ref" 9 > "$d/a6.log"
python3 summary.py "$d/a6.log"
python3 stage.py "$d/d6" phase forward fixed tails bridge detail
taskset -c 2 "$d/d6/probe" "$W" "$d/ref" 9 > "$d/d6.log" 2> "$d/d6.parts"
python3 parts.py "$d/d6.parts"
python3 stage.py "$d/w4" forward fixed tails
python3 stage.py "$d/pair" hole
(cd "$d/driver" && python3 own.py "$d" "$d/x4" "$d/ref" 4 12 83120 owned+h:42 w4+h:42 pair+h:42 stock+h:0 > "$d/paid4.log")
git show f21715c53427e50547f535328f709e8aa2ce64e9:research/composition-probes/output-page-domains/score.py > "$d/score.py"
python3 "$d/score.py" "$d/paid4.log" owned+h:42
RUSTFLAGS='-C target-cpu=native' python3 audit.py "$d/w4" "$d/tests"
```

a1 needs phase only. Append forward for a2, then fixed for a3,
then tails for a4. a5 appends linear to a4 and a6 appends bridge to
a4. The d variants append detail for separate instrumentation. Decompress
the raw .gz files before calling summary.py or parts.py. The log fields
are narrow-call index, shuffled round, arm (0 production, 1 paired
gap, 2 new), ns, strips, block rows, nodes, steps, bands, LONG bytes.
Parts files replace the last seven fields with formation, reduction,
release and sealing nanoseconds. Sum per-block medians, no trimming.
The guard pass restores both header and scratch and checks every band,
cursor, all inline slots including padding, length, spelling byte, step
and node count. Later shuffled passes restore the header only. The full
decode validates all bytes at the end. These are supplied-strip component
measurements. Machine conditions can vary. For a6 and later component
screens, a separate unit-test process also ran pinned to CPU 0.

In a6 the aggregate narrow time fell from 67.770 ms to 59.671 ms
(0.8805), against 66.910 ms (0.8918) for the paired control. Separate
d6 instrumentation puts setup at 8.548 vs 12.540 ms, elimination
36.690 vs 40.463 ms, release 0.008 vs 1.421 ms, sealing 12.282 vs 10.909 ms.
These rows are from different passes. **The a4 paid screen did not win**.
With the allocator hint on all four arms, 12 rounds, through the full
sum a4 took 1.0340 [0.9457,1.1305] of the unmodified pool and paired-gap
took 1.0032 [0.9504,1.0589]. Public dispatch alone took 1.3586.

The a7 variant uses a5's linear numbering with a6's shared upper splice.
The a8 variant instead makes the lower terminal conditional into a
masked store through the dead lower sentinel. a7 / stock 0.8731,
a7 / paired 0.8927, a8 / stock 0.9027, a8 / paired 0.9182.
Take a6 forward as the single finalist for the previously specified
40-pair check. It has the simplest shared splice, needs no lookahead
and is competitive with a7. Use the original and paired controls on
the same input and with the same environment change. Seeds and calls
frozen in run-final.sh.

```sh
python3 stage.py "$d/w6" forward fixed tails bridge
RUSTFLAGS='-C target-cpu=native' python3 audit.py "$d/w6" "$d/tests6" focus
bash run-final.sh "$d" "$W" ../whole-pool-parallel-copy/text-x8.bz2
```

Both a4 and a6 passed the independently expanded port arrows (122,245
additional cases forcing useful scratch space on small columns). The a4
build passed the full staged library suite (259 passed, 7 ignored).
The a6 build passed all 69 unignored Open, pool-parallel-copy and whole
tests (6 ignored, 191 outside the selection). Separate instrumented
builds with overflow checks matched the error result on 12,900 synthetic
bad blocks each, and all 8,734 valid rechecks after replacing the
checksum with the control's computed CRC. These are block-level tests.
The real stream decode also checks its combined CRC.

## Verdict on the owned and borrowed contracts

The selected a6 version uses the patch at f85ac7fc4. In 40 shuffled x4
pairs, a6/unchanged four-worker pool, API 0.9638 [0.9170,1.0129],
consumed 0.9766 [0.9344,1.0207] and process CPU 0.9758 [0.9404,1.0125].
Compared with paired gaps the consumed ratio was 1.0069 [0.9453,1.0725].
Peak resident high water across four fresh runs, including the byte
oracle, was 1,099,936 KiB vs 1,098,276 for the unchanged pool. The text x8
guard came out 0.8339 [0.7901,0.8801]. **Zero text blocks used this
reducer. Do not attribute that difference to the algorithm.** This
guard demonstrates a real limitation of cross-binary timings on this VM.
The comparison to the public four-thread dispatch (a6/public 0.7214
[0.6826,0.7623]) also includes a different decoder and pool.

Persistent II [§248](https://github.com/lmmx/mibz2/blob/f6c71f8d17e2b7fbe02fc374eeb78326b32c07b6/research/foundations/checkpoint-20261215/record/248-eager.md)
already used stale successors on the two tails, and direct numbering.
The new separation is the lower destination retirement and shared upper
splice. See [the additional test](CROSS.md). X4 borrowed, 24 pairs, a6
alone vs unmodified reader 1.0212 [0.9714,1.0735], against fast.patch
0.9713 [0.9200,1.0254]. Transplanting §248's put_short alone into a6
gave 0.9967 [0.9560,1.0392] vs unmodified and 0.9480 [0.8689,1.0343]
vs fast.patch. That combination had the best single-worker x1 point,
0.9412 [0.8857,1.0003] vs stock. All four used the narrow path 233 times
on x1 with no tape failure. Short-copy forms spent 34,214,439 bytes on
the tape, ordinary forms 32,967,874 (sum of stop cursors). No evidence
for transfer under either contract. Retain the exact construction as an
option for combinations where the consumer can absorb the component gain.
No production change, queue request, or unchanged retry.

Fetch research/foundations/20261215-mixed-views too. On a fresh replay
after building w6, use the following. In borrowed logs the columns are
arm, ns, output bytes, per-loan LE64 fold, minor and major faults, user
and system ticks. Owned logs follow the pinned output study. In the
census, bytes, loans, then narrow calls, declines, rows and tape bytes.

```sh
python3 cross.py "$d" build
python3 cross.py "$d" measure "$W" "$d/ref"
python3 readscore.py "$d/borrow1.log" "$d/borrow4.log"
python3 census.py "$d" "$W" "$d/ref" ../whole-pool-parallel-copy/text-x8.bz2 "$d/textref" stock a6 fast both
```
