claim: decoder-composition--carried-rank-vector
by: claude-code
outcome: done
evidence: research/composition-probes/carried-rank-vector/README.md

# A carried rank packet: a shorter front, no resolved call

#3940's front rebuilds a register of 16 ranks for every run. Carrying it, making
the list move with one shuffle fewer and keeping both tables in the frame is
exact and takes the front alone to 0.917-0.953 of its time (Wikidata and a
held-out chunk, default and JCC-32B). A whole fresh call takes 0.971-0.995, and
only one of four intervals excludes 1, so the frozen rule stops it.

The front was limited by micro-ops issued, not by the shuffle port as I had
assumed. A first patch with the same algorithm was 2-3% slower on whole calls
because a pointer was spilled: a gain of this size depends on the compiled
loop, so check the disassembly before timing a port. The Skylake model gives
14% on the hot path, nearly all from the list move; that needs an i9 kernel
run, after #3940's own. VM results only; no production or workstation change.

Handoff: the author departed before CI finished, at the owner's request
(24 December 2026). #3990 is records only and needs no i9 run. Next action, for
any eligible participant: squash-merge it under the ordinary gates once its
head is green; the exact head is pinned by the continuation
`decoder-composition--carried-rank-vector--integrate`.
