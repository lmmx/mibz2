# Which blocks get cheaper?

All 232 affected Wikidata blocks used fewer guest instructions in
both layouts, including the cost of reconstructing the editor's
records. The ten largest savings accounted for under **7.5%** of
total instruction savings either way. The [previous aggregate](S-COUNTS.md)
can therefore be spread across real queue positions for a
[scheduling sensitivity](PACKING.md).

[Rule](INDIVIDUAL-RULE.md) at `d864e997e` ·
[Checks and decisions](results-S/individual.txt) ·
[Paired counts](results-S/paired.tsv) · [Reader](individual.py)

The counter is the complete `handoff_wire` bracket on the existing
one-worker direct driver. A call can contain many writer subcalls.
The driver issues plans in file order and never refuses. It keeps its
scratch and simulated history. One intermediate file per return
must contain one boundary edge, one dispatch edge, the right writer
and zero (control) or one (S) recovery. Bracket contributions include
their callees. The terminal file contains no events. Every collection
compared all output bytes, and each split sums to its own log.
Block numbers are zero based. These are guest counts on a fixed
route, with no inference about AVX execution cost, wall time or
ten-worker branch history.

## Where the aggregate hides an increase

The [stress cohorts](DENSITY.md) come from 100 synthetic members
that paid for recovery. In H the search inspects over half the old
endpoint count. Of its 22 members, **two** took more instructions
on default, one on JCC32. The table includes every increase.

| Block | Layout | Control Ir | S Ir | Increase |
|---|---|---:|---:|---:|
| 46 | Default | 99,465 | 99,661 | 196 |
| 106 | Default | 151,058 | 153,480 | 2,422 |
| 106 | JCC32 | 157,165 | 158,214 | 1,049 |

The largest relative cost was 1.0160. H saved 404,047 instructions
net in default and 520,819 in JCC32. All M and L members improved
on both measures. **Miss** on expecting at least one charged increase
in H. The worst ratios for U = Ir + 12 × simulated conditional misses
were 0.9970 and 0.9881. A simulated miss penalty can therefore change
the sign on individual blocks. Retain the instruction regressions.
There is no change to the route or decision from these cases.

## Checking the measurement

* Two identical wildcard switches gave **no intermediate files**.
  The [function matching check](INDIVIDUAL-FIX.md) on a toy gave
  540 instructions, 129 branches and 25 conditional misses. Switching
  only the dump expression to `*::handoff_wire` yielded three files,
  each 180 and 43, with 10, 8 and 7 misses, and a zero drain.
  Retain both aggregate and split totals for comparison.
* [Invocation spelling](INDIVIDUAL-PATH.md) changed the grid
  profiles even though the executable inode matched. For nine of
  twelve the longer original name added instructions and conditional
  branches (H 190 and 97, M 94 and 1, L 418 and 98), exactly the
  difference under `finish_grow`. The remaining three were unchanged.
  Other counters could move differently, including conditional misses
  outside growth. Restoring the original invocation for each of the
  twelve reconciled all five counts and the inclusive recovery costs.
  Only those parts enter the stress comparisons.
* On Wikidata the original default command specified a relative
  input path and the later command an absolute one. The same file
  and all costs agreed. The argv prediction failed on both arms.
  On JCC32 the original S command showed 981,219 conditional misses
  and both subsequent collections 981,218 with **unchanged argv**.
  The miss is inside recovery. Summing self events, excluding
  inclusive edges, locates the difference at libc `0xa0fe0`,
  reported with no source line. The separate debug image for build
  `5e5b51f4c39af9ac589408c1dc432ba390a273cc` places `_int_malloc`
  there. This does not identify a branch or prove its cause. Treat
  the aligned U comparison as a **diagnostic** from the split.
  The [reconciliation rule](INDIVIDUAL-RECONCILE.md) keeps the
  exact Ir comparison. No adjustment to a count or new real-file
  collection.

## Held blocks and reproducibility

All 193 affected held blocks were cheaper in each layout. The
maximum Ir ratios were 0.7284 and 0.7080. Every U ratio was
below .85, with maxima 0.7402 and 0.7198. The top ten savings
were 6.94% and 6.89% of net U saved. Both the isolated fields
and all aggregate events matched on the held data. The full
[table](results-S/paired.tsv) contains 1,050 paired observations
across five inputs and two layouts.

The [raw archive](results-S/paired.tar.xz) contains the counter
profiles, part files, logs and output digests. Its **separate
archive check is unfinished**. The original live-file check
already completed. To check the packed event columns independently
run `python3 -B "$P/paired_archive.py"`. The initial archive command
was interrupted during compression. The saved copy was packaged
from the same files after stopping the checks. It contains no
executables or decoded payloads.

For a fresh reproduction start after [the original profiles](S-HARNESS.md)
and [cohort preparation](DENSITY.md). Use the same Valgrind and
libc debuginfo and a fresh directory. Path spelling can affect
counts. Set `DEBUG` to the debuginfo root. For system debuginfo
omit both debuginfo switches.

    d="$S/toy"
    mkdir -p "$d"
    rustc --edition=2021 -O -g "$P/profile_toy.rs" -o "$d/toy"
    for t in before after; do
        pattern='*handoff_wire*'
        if [ "$t" = after ]; then pattern='*::handoff_wire'; fi
        valgrind --extra-debuginfo-path="$DEBUG" --tool=callgrind \
            --branch-sim=yes --collect-atstart=no '--toggle-collect=*handoff_wire*' \
            "--dump-after=$pattern" --callgrind-out-file="$d/$t" \
            --log-file="$d/$t.log" --error-exitcode=77 "$d/toy" || exit 1
    done
    for phase in collect parts restore check; do
        python3 -B "$P/individual.py" "$S" "$phase" --debug "$DEBUG" || exit 1
    done
