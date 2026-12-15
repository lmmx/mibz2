# Read segment length and successor from an address

Exploratory checkpoint on fa58a02f948b4ba323f9a0353b4d52ce56875512.
The target is the backward LF path of Segmented, used on the scale-16
text corpus and the dense columns. The Open construction is untouched.

Save each anchor's LF entry. Its caller emits that saved byte and starts at
the saved link. Replace the entry at anchor i with a link into a contiguous
extension of the table at n + iQ. Every extension entry links to the next
one. Execute exactly Q ordinary LF loads per lane and store the Q low bytes.
No marker test at a step. If the resulting row is below n the whole chunk
is real. Otherwise d = row − n is the address of an artificial row.

* The next segment is floor(d / Q).
* There were Q − 1 − (d mod Q) real bytes. Reading the redirected anchor
  spent one step, then each additional step advanced the artificial row.
* No artificial access can cross an anchor's Q addresses. The first visit
  to an artificial address ends the batch at most Q − 1 advances later.
  This works even when all 256 byte values occur, a segment has only its
  first byte, or the primary lies on a short cycle.

The anchors form a uniform grid shifted onto the primary. Because LF is a
permutation, walks between anchors partition the cycles that meet them.
Each segment starts once. The total real work is at most n steps and
the total artificial work at most SQ. Rejoin only the primary cycle,
backward, then apply production repeat_cycle. Restore the saved entries
and original length before returning.

The first implementation copied completed chunks to a Vec per segment.
That erased most of the inner-loop gain. In ribbon.rs each busy lane
stores directly into one 32 by 32 byte group. Its successive chunks
remain there, a fixed 1 KiB apart. Record each strided interval once
when it ends. At drain time only the still-live lanes need suffix
buffers. Writing a chunk in descending address order gives native-order
copies for the final join. The conventional table stays four bytes per
row. There are 16,384 extra words and at most n + 16,384 stripe bytes.

## Replay

Run below this directory with Linux x86-64, rustc 1.99.1 and an absolute
scratch directory D holding ab gen scale 16 text, random and records and
the ordinary Wikidata sample under the basenames in reader.py.

```sh
for a in floor a b c reg many trace wide r r64 edge bank load burst; do
    python3 stage.py "$D" "$a"
    taskset -c 2 "$D/$a/probe" "$D/text" 26 9 1 > "$D/$a.tsv"
done
python3 report.py "$D"/*.tsv
bash mkreader.sh "$D/build" trial column
```

The stage driver decodes actual compact blocks and builds their LF tables.
It checks output and restoration, then times complete walks from cloned
tables. floor lacks endpoints or assembly. a carries a packed entry,
b carries just a row, c withholds prefetch, reg and many change live
concurrency, trace instruments phases, wide amortises flushes. r drops
the copy per batch, r64 doubles its stride. edge writes in reverse,
bank unrolls a full batch, load stages eight independent reads per bank
and burst loops over banks. For the paid exploratory executable,
stage.py also accepts stock and paid-r, consumed by screen.py. Those
rustc builds enable the pool feature, with the ordinary routes selected.
The locked cargo reader uses only production defaults.

data/explore contains the first screens. Paired rows are iteration, side,
thread CPU ns and wall ns. For paid-r-1 they are direct decode elapsed
and child lifetime instead. Discard only iteration zero. floor.tsv and
a.tsv are 14-block diagnostics whose /proc schedstat had too coarse a
tick. The subsequent -t1 files use CLOCK_THREAD_CPUTIME_ID, 26 blocks
except r and r64 which use all 52. On this shared Xeon 8573C the 26-block
median paired wall ratios for b, edge, bank and burst were 1.001, 0.831,
0.847 and 0.870. load's much stronger 0.646 is sensitive to very slow
control observations. The first paid-r direct decode did not improve
wall. The default reader, safety and adverse checks remain separate
gates. No adoption decision.
