claim: decoder-composition--owned-huge-first-touch
by: claude-code
outcome: done
evidence: research/composition-probes/owned-huge-first-touch/README.md, research/composition-probes/owned-huge-first-touch/PREDICTIONS.md, research/composition-probes/owned-huge-first-touch/results/
verdict: STOP (fast arm fails the fragmented-memory gate; the arm that passes it misses the speed rule)

**What I found:** on the fresh `decode_parallel` output, plain huge-page advice makes neighbouring workers zero the same 2 MiB extent and discard all but one copy. One owner an extent removes that. With ownership decided under the pool's lock, so nobody waits, the whole call is 0.875 and 0.927 of shipped on Wikidata x4 and distinct blocks on a 4-core VM (0.893 and 0.920 aligned). With no free 2 MiB blocks it is 1.159. Admission by free blocks repairs that (1.023), but the reactive guard kept beside it misfired in 59 of 64 ordinary calls and lost about half the gain.

**What changed:** the probe, its frozen rules and rows, two scoped dead-end rows. No `src/`, queue or release change.

**What's next:** the i9 decides whether any of this matters, and no run is registered. A successor needs a new frozen rule and fresh rows: P, H and R on the i9, recording free 2 MiB blocks. The never-run `bench-direct-output-hugetlb-i9` tests only the arm that duplicates the zeroing.

**Caveats:** VM only. Admission without the guard was not timed. No small files, damaged input or safety review.

Utility: 3 | Names why huge pages looked flat on the direct route and shows the size of the gain once that is removed.

incidents: none
