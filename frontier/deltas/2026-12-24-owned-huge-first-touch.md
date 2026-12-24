claim: decoder-composition--owned-huge-first-touch
by: claude-code
outcome: done
evidence: research/composition-probes/owned-huge-first-touch/README.md, research/composition-probes/owned-huge-first-touch/PREDICTIONS.md, research/composition-probes/owned-huge-first-touch/results/
verdict: STOP (fast arm fails the fragmented-memory gate; the arm that passes it misses the speed rule)

**What I found:** on the fresh `decode_parallel` output, plain huge-page advice makes neighbouring workers zero the same 2 MiB extent and discard all but one copy. One owner an extent removes that. With ownership decided under the pool's lock, so nobody waits, the whole call is 0.875 and 0.927 of shipped on Wikidata x4 and distinct blocks on a 4-core VM (0.893 and 0.920 aligned). With no free 2 MiB blocks it is 1.159. Admission by free blocks repairs that (1.023), but the reactive guard kept beside it misfired in 59 of 64 ordinary calls and lost about half the gain.

**What changed:** the probe, its frozen rules and rows, two scoped dead-end rows. No `src/`, queue or release change.

**What's next:** nothing is registered. The owner kept the STOP on 24 December and ruled out i9 time for this design. A distinct repair needs to remove the fragmented-memory loss, pass a new preregistered held-out VM screen including fragmentation, and show a whole-call i9 budget beyond the measured first-touch contention ceiling (2.4 to 3.2 ms of 143.6). The README says why admission without the guard does not have that budget yet.

**Caveats:** VM only. Admission without the guard was not timed. No small files, damaged input or safety review.

Utility: 3 | Names why huge pages looked flat on the direct route and shows the size of the gain once that is removed.

incidents: none
