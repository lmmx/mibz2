# A late choice of addresses and an early choice of work

[Construction contract](PROTOCOL.md) · [Trace question](windows.md) at
[301de8775](https://github.com/lmmx/mibz2/commit/301de87755ce5d57bbacd5248baf833f6d6423cd).
Two checks, with different kinds of evidence. Neither measures a new decoder.

## The address can be bound at consumption

[III's paired inputs](https://github.com/lmmx/mibz2/blob/eaa0193679f9d83b12a8ce5b03506c230e676258/research/inverse-floor/causality.md)
differ at 177,426,234 output positions but admit a common partition.
I used the selected triple indices, the pinned **original** stream and
a dense inverse as supply. I did not give the renderer either final
order. It writes into one block loan, sorted by the starting row of
each piece. [This check](check.rs) uses that same live buffer for
**both** choices, in each of the 233 changed blocks. The other 198 have
one piece apiece. Thus any of the independent per-block choices works.
Adjacent slices in stream order need not be adjacent in memory.

[Reconstruction](layout.rs) orders each selected triple by original
traversal time. The alternative successor out of a piece is the cyclic
image of its old successor in that triple, identity elsewhere. Both
orders are checked permutations rooted at primary. The storage order
is numerical row order, distinct from both. The choice of seams already
knows the two possibilities. This is no online discovery algorithm.

Make the [island program](../island-loans-i9/README.md) from the
concatenation in storage order. Classify RLE1 counts **within** pieces,
never at artificial neighbours. The selected cuts preserve spelling
and the count edits. For a raw exclusive end r, the actual physical
end is r plus the sum of (count − 1) for count sites strictly before r.
A single sweep, with no logical-order argument, supplies every such end.
This resolves *interior* cuts given local counts, complementary to the
[block extent](../loan-residency/README.md) before count placement.

- [Checked totals](check.txt), one copy. Of 12,068 pieces in the changed
  blocks, 11,319 moved, carrying 186,263,580 bytes. **163,436,346**
  bytes changed position modulo eight. Only 812 / 544 logical joins in
  the original / alternate order continue at the next physical piece.
- CRC uses the actual register across successive slices. The block CRCs
  agree by construction. The block folds differ in all 233 cases.
  Treating the last 0–7 bytes of *each piece* as the short tail fails
  in every changed block under both orders. [Fold](fold.rs) retains at
  most seven trailing bytes until the next slice completes a word.
  It resets at a block end only. All 431 blocks, 12 combined CRCs and
  209,700,196 bytes per stream checked against independently decoded
  libbz2 output. This checks ordered consumption, not contiguous loans
  or arbitrary callers.
- One supplied program per copy uses 39,103,923 B pool, 36,083,876 B
  commands and 96,232 B cursor records. This version adds 48,116 B raw
  count coordinates and 49,064 B raw ends. One u16 index per piece
  costs 24,532 B per logical order including the 198 trivial cases.
  Total payload of one route 75,405,743 B. The checker stores both
  orders. Headers, allocations, working offsets, construction, finding
  the partition and the decision itself are separate. No compression
  claim, allocation bound or measured price for those debts.

## The size of a usable interval

The [earlier i9 traces](../../../frontier/deltas/2026-12-12-tour-release-readback.md)
are of the real scanner with control or tour. They know nothing about
these alternative streams. Use just the upcoming **original** block
numbers on which III supplied a witness, 932 occurrences in four copies.
Intersect each worker's receive with no pending work and the scanner
holding its slot before issue, excluding input waits. Keep intervals
separate. For each duration d charge q floor(d/q), the amount of
uninterrupted q-sized work fitting wholly inside it.

[All 32 rows](windows.tsv) include both controls, the all-block population,
the changed subset, immediate and halfway starts. For the changed subset
after halfway through SlotGot to Issued, observed worker-ms summed over
workers follow. Halfway measures wall time, not entropy position.

| Round | Control 32 µs | Tour any length | Tour 32 µs | Tour 64 µs | Tour 128 µs | Tour 256 µs |
|---|---:|---:|---:|---:|---:|---:|
| 13 | 28.832 | 99.768 | 80.032 | 61.440 | 16.768 | 5.632 |
| 14 | 28.416 | 98.617 | 80.032 | 62.272 | 17.280 | 5.632 |
| 15 | 33.952 | 136.866 | 114.560 | 95.936 | 21.760 | 5.888 |
| 16 | 29.312 | 94.329 | 76.160 | 57.792 | 16.512 | 5.376 |

**The 50 worker-ms test at 32 µs held in every LT trace.** It is
absolute. The paired LT excess over LC at that grain was 51.200,
51.616, 80.608 and 46.848 worker-ms. No whole forthcoming block
at its observed DecodeStart to DecodeEnd duration fits after halfway
in any of these eight changed-subset cells. Starting immediately,
at most one fits per tour run. This does not rule out starting one
and finishing later. It shows why counting whole slots misses a class
of potential starts. The marked change between 64 and 128 µs is a
packing effect, not a measured cache or scheduler threshold.

The [ledger](windows.py) checks event order, endpoint conservation and
the previous aggregate per trace. A second event sweep during analysis
agreed to the nanosecond in all 32 rows. These are receive spans,
including possible scheduling, not free cores. No proof that the worker
can obtain the symbols or row program in time. No counterfactual
elapsed gain, no revision of the registered STOP.

## Reproduction

From the repository root, with the pinned corpus, toolchain and locked
dependencies. The witness commit must be present locally. The script
compares selections.tsv with fields 1 and 27 of the upstream manifest,
regenerates the alternative stream and checks both expanded SHA-256s.
Set R to the verified extracted directory from the i9 readback above.

```sh
set -eo pipefail
p=research/composition-probes/deferred-placement
git fetch origin eaa0193679f9d83b12a8ce5b03506c230e676258
bash "$p/verify.sh"
(cd "$p" && python3 -B -m unittest)
python3 -B research/composition-probes/tour-release/physical.py score "$R" | cmp - "$R/outcome.txt"
python3 -B "$p/windows.py" "$R" | cmp - "$p/windows.tsv"
```
