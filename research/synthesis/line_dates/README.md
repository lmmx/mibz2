# Acquire the date and the writer when the copy is discovered

[Question](PLAN.md) · [Physical model](https://github.com/lmmx/mibz2/blob/0980f0681/research/composition-probes/copy-levels/README.md) · [New deadline question](https://github.com/lmmx/mibz2/blob/dc85e46ad/research/composition-probes/width-deadlines/README.md) · [Exact walk](stream.hpp) · [Independent schedule checker](policy.hpp)

The [paid rejection](../public_width/README.md) dissuades me from pursuing an individual first-use map as the organizing principle of a decoder. Here a different part survives. **An operation can know at birth all the line conflicts which can affect its own issue.** A worker number is available at the same time. No scan of previous or future commands, ownership graph or calendar of readers. At one of two stages of discovery there is also an exact local maximum of **all future readers' widths** before any are named. Both are consequences of where the unfinished work actually lies.

## An asymmetry in physical order

Generate disjoint write intervals in decreasing address order, reading one already determined interval strictly to the right of the write or adjacent to it. The read can be of different length. Gaps in the output are seeded, every true data dependency is on an earlier operation, one whole command goes to one worker. At level t all accesses to a 64-position line being written must go to that worker. Reads without a writer on that line may be shared.

For each line store the levels at which a **destination endpoint** in it has been issued. At a new command let y be its highest written line. Inspect the two endpoints of the source, counting a line only if strictly greater than y. Take the union of their masks, then the first level at or above true readiness absent from that union. Set this level in both destination endpoint masks.

* If an interior line of a read or write meets another operation in the opposite role, some actual byte overlaps. Readiness orders them. Only endpoint lines can create a new same-level conflict.
* Every read line above y has seen its **last possible writer** in discovery order. The new command and everything after it write below there. The test has seen everything needed.
* A read line equal to y already has a writer in *this very command*. Any other writer touching it, including one still unidentified, will be assigned to that writer group anyway. This is why no retained read set is needed, even on the open line.

Therefore only writer/writer components remain. Within a level these are consecutive in discovery order. Keep the low line and worker of just the latest write in each level. Reuse the worker when it meets the new high line, otherwise take a least loaded worker in that level. Add the length to that worker's load. The complete schedule is issued without any grouping pass. This is a sufficient rule. It need not exploit an already connected component reaching our read line via other writers.

For copies of at least 9 bytes at most eight writes can touch one 64-byte line (two crossing and at most six others, or fewer). Thus at most sixteen distinct endpoint bits can matter. [Implementation](policy.hpp) uses a 32-bit mask of residues, rotates by the required level and counts low ones. Wrapping can defer unnecessarily, never produce a false admission. No wrap for the online earliest choices on this pin. The stronger immutable variant uses a maximum in place of a mask and waits until every source line above y has no later writer **in execution time**. The latter property is more than the model asks.

For a repeated donor interval, its true minimum from internal dependencies is fixed. The strictly higher read line, when distinct, already has its final mask at the first use. The lower read line is either y itself or already sealed. Only those two cases can ever be seen. **Two cached dates per definition suffice**, independent of the number or distribution of uses. The earlier release is issued before a possible new writer below the source is known. It is correct precisely because the current operation is already that line's writer.

[Non-copy test](other.cpp). One new interval depends on an independently chosen previously defined range, with an individual arithmetic transformation and destination tag at every slot. A slot in this logical test holds a 64-bit value. The line is 64 logical slots. 16,448 comparisons of all results including all offsets, 626,712 operations, different lengths and deliberate wraps. ASan and UBSan. No string equality assumption.

## Direct inversion

[Constructor](stream.cpp) uses the verified inputs of the [inverse design walk](https://github.com/lmmx/mibz2/tree/97e537db228dbafdcd10e7d9c0d8f90bfc418cb2/research/inverse-floor). Start at the marker, walking LF. Obtain the expanded size and homogeneous strips from the source and the quartet edits. Use a stack for strict whole-width calls. On a new primitive write its weighted output at the right cursor. When the first appearance ends, its maximum scheduled internal level M gives readiness M+1 for later uses. Propagate **M** to the parent. Copy length at most eight from the already seeded bytes immediately. This is legal since its source could not contain a longer copy. For anything longer, assign a date at issue, propagate the assigned date to the parent, and leave a command for that date. The online line policy O also chooses one of eight workers immediately. The final level-order execution reverses even the within-level command order as a check.

No full command list, degree, donor address, time, lane or result is supplied to the constructor. The test harness uses an independent decoded text, an independent [list of requests](fixture.sh) and a parser round trip. All three are checks only. Every decoded byte, block CRC, stream combination and the 1,962,331 triples for alignment zero are checked. The audit visits all lines and every byte of reads and writes, checks the assigned worker for every access to a written line and tests all earlier levels' byte availability. It does **not** actually run eight workers.

[Actual totals](actual.txt) over 431 blocks. 23,069,887 seed bytes and 186,630,309 deferred, total 209,700,196. Aligned O needs 565,309 date calculations on 563,859 actual definitions, including 1,450 needing both. The independently inferred (start,length) pairs number 563,853 because of coincident names. There are 1,603,845 writer components. The construction uses one load counter per worker per level, two dates per positive definition and one u32 per output line plus the inverse, stack, commands and output. Service using its actual online choices is 24,406,788 aligned and 24,430,764 at offset 32, in the physical inquiry's **byte cost model**.

## A stronger answer about remaining width

At a repeated physical use of a width w declaration, let v be the current width of its enclosing frame, or one outside every frame. Then

    v = max({1} ∪ {width of a future copy using these destination bytes}).

Every such consumer must use a first appearance now open. Copies read their definition's first appearance only. All possible containing definitions are on the stack, and the top has largest width. Conversely if a top exists it is strictly wider than its own caller, so the latter cannot exhaust it. Its first appearance contains this entire long copy. At least one further call to it must occur and its length exceeds eight. This gives a consumer of width exactly v. In particular the root owes no outgoing dependency. This test uses full coverage and the strict call rule.

Along a dependence to another copy, **v strictly decreases**. The next copy uses a definition of width at most v and its own enclosing width is strictly smaller. Thus in depth B a request may raise its date up to B+1−v, or take the readiness if greater. As in [Seat D's proof](https://github.com/lmmx/mibz2/blob/dc85e46ad/research/composition-probes/width-deadlines/README.md), induction bounds the new level by the maximum of the original dependency depth at that node and this local threshold. A whole declaration can make a weaker prediction on first activation. Its first caller has width f. Every later call pays out of the residual w−f. So use B+1−(w−f). That quantity really is available before any repeat. The actual v gives a more valuable per-use test.

## Compare physical prices

[Independent totals](result.txt) on [all blocks](checks.csv), exact reproduction of both endpoint reversals in the physical model. Sum nonempty block levels. Within each level lower-bound the makespan by the larger of heaviest component and rounded-up one-eighth of bytes. Upper-bound by placing whole components longest first. The direct O assignment above pays a little extra to avoid seeing the component list. All inputs to this calculation are **supplied**. Only the separately identified walk experiments below test construction.

| Date rule | Max | Block levels | Additional readers joining writer groups | Strict lower | Feasible upper |
|---|---:|---:|---:|---:|---:|
| D earliest | 11 | 1,936 | 733,746 | 42,481,940 | 42,547,306 |
| O masks, online | 13 | 2,373 | 0 | 23,544,384 | 23,591,316 |
| H immutable, online | 90 | 6,161 | 0 | 24,200,707 | 24,253,429 |
| E future deadlines first | 11 | 2,034 | 0 | 23,459,395 | 23,502,583 |
| L future deadline cap | 11 | 2,357 | 19 | 23,539,769 | 23,586,602 |
| W masks, w cap | 11 | 1,974 | 463,149 | 32,113,894 | 32,154,376 |
| C masks, v cap | 11 | 2,046 | 40,229 | 23,534,781 | 23,568,172 |
| K phase on residual w−f | 11 | 2,583 | 538,434 | 33,993,365 | 34,000,246 |
| R phase on v | 11 | 2,583 | 295,646 | 24,981,618 | 24,989,542 |
| B phase on roots only | 11 | 2,582 | 354,418 | 26,076,805 | 26,084,638 |
| F roots only, eight phases | 11 | 1,970 | 430,903 | 26,991,376 | 27,001,192 |
| T raise to v deadline | 11 | 2,578 | 907,726 | 146,143,365 | 146,152,844 |

O, H and D need no future information. E and L get deadlines from a reverse pass on the full graph. L uses O until a required deferral would exceed that deadline, then takes ordinary readiness. E orders commands by increasing deadline (a topological order), tracking both earlier writers and read-only endpoint masks, and choosing the first free date up to deadline. On these inputs no failure. No general 11-level theorem for E. W and C use the caps B+2−w and B+1−v at budget B=11. P and S take the latest allowable level on cap failure instead of the earliest. In both cases some extra connections remain.

The phase function takes the reverse byte origin divided by 64, modulo the number of initial safe levels (at least one), plus one, raised to actual readiness. R, K and T use the thresholds above. B uses eleven phases for root calls, earliest for the rest. F uses eight for roots, A uses eleven for roots and the w rule elsewhere. B and F need only a pair of dates at closure with a selection on the caller's already known root status. The [first attempt](first.csv) with simple width floors failed to hold eleven levels for online unbounded O. Simply paying every caller later in T was also a serious mistake. One legal level can connect huge groups of independent work.

The live walk checks O at both alignments, C, R, K, A, B and F aligned. It checks the per-use prediction v against every maximum recovered from the future dependencies and all computed levels against the separate graph. Only O assigns the eight workers itself. Other methods were executed and checked on one worker. These modeled reductions have not earned an elapsed-time claim. They neglect launching, physical placement, simultaneous workers, extra scans in the supplied variants and the construction cost of the inverse itself.

Run `bash research/synthesis/line_dates/replay.sh "$scratch" "$data"` after [recovery](../diagonal/replay.sh). The two published source revisions used by the walk are fetched by ID if necessary.
