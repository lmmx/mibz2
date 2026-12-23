# Worker-owned teardown on the direct `decode_parallel` route: rule and predictions

Written before any paired whole-call timing. Known when written: the archived i9 rows re-read by
`i9_gap.py`; the exploratory arms in `exploratory-arms.patch` on a 4-vCPU VM; and in those arms the
serial time after the join fell from 1.3-1.7 ms to 0.3-0.5 ms.

**Mechanism.** After the join the calling thread alone frees every worker's scratch and every spare
block buffer (about 57 MB on Wikidata x4 at ten workers). Nothing requires that order: a worker's scratch
is dead once no block is left to plan. Each worker frees its own, while the last blocks finish.

**Arms.** `base` is master, `aa` the same binary again, `cand` this branch's `src/`. Fresh process per
row, first call and a second call judged apart, order rotated, every output hash equal.

**Predictions.** VM, 4 workers: text first call 0.93; Wikidata x1 0.985; x4 not resolvable.
i9, 10 workers: x4 first call 0.985, 1,200 distinct blocks 0.983, text 0.88; CPU unchanged.

**Continue to a production PR and an i9 recipe if** on the VM (1) text's first-call wall interval is
below 1; (2) no corpus has a wall interval wholly above 1; (3) no output differs.
**Stop if** (1) or (2) fails.

## Verdict on the VM as configured: STOP

Clause (1) failed: text first call 1.007 [0.984, 1.031], CPU 1.031 [1.013, 1.050]. x1 1.001 [0.971, 1.034].
The verdict stands.

## Addendum, written before its run: the same test on 4 KiB pages

The VM backs anonymous memory with 16 KiB folios (`hugepages-16kB` is `always`; about 58,000 faults for x4). The
i9 rows have 219,000 for the same output, one per 4 KiB page. Unmapping is priced per folio, so the VM
understates what is moved. `--4k` turns large folios off for the measured processes only
(`PR_SET_THP_DISABLE`, inherited). Same binaries, arms, clauses and corpora. A pass does not overturn the
verdict above; it would justify one registered i9 run. A failure closes the mechanism.
