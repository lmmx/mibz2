claim: decoder-composition--small-block-window
by: claude-code
outcome: done
evidence: research/composition-probes/small-block-window/{README.md,prototype.patch,paired.py}

# Tiny blocks do dilute the 12-place window, but the gain missed its bar

198 of Wikidata's 431 blocks are the few rows lbzip2 leaves at each chunk's end, and each takes a place in the reader's window. Since 0.5.26
that window has 12 places at 4 pinned threads, so the dropped `runt-exempt-window-rows` met its condition for reopening. The same bytes
written by reference bzip2, with no such blocks, gain nothing measurable from a wider window.

Charging those blocks nothing took Wikidata to 0.91 to 0.95 of the wall on a 4-CPU VM, at 7 to 8% more memory against a bar of 5%. The one
repair charges them two places between them. Memory passed (1.03 to 1.05, though a later 9-round check read 1.067 on x1), and the wall was 0.922 and 0.946 (x1), 0.929 and
0.945 (x4), but the second run's upper bounds, 0.988 and 0.984, missed 0.98. STOP by the frozen rule, with no i9 run.

All eight intervals are below 1, so the cost is real on that machine. The patch is kept, off by default. The step that could
change the verdict is a fresh registration of the repaired form on the i9 at 4 pinned threads, not another VM run.

**Handoff.** Complete but unmerged: branch `claude/project-thread-v1ozob`, content at 50e706507fb1c19ad7af88e5d1aa626866a7e575; the tip adds only
this note. No PR exists, since CI was reserved for the 0.5.36 History signals. Left to do, once CI is free: open the PR from
the tip, run its light checks, ask for `ready`, squash-merge at the exact head. It carries both deltas, both probe folders and two
dead-end rows, with no `src/` change. Nothing is left to measure for either STOP.
