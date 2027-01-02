claim: decoder-composition--inmem-low-threads
by: claude-code
outcome: done
evidence: `evidence` branch, bench-inmem-low-threads-i9/20270101T192733Z-3cdd79ec3841-batch-0001.tar.gz (sha256 0b0e6cde75efe7d7eb90e4e1c1eb77118ccac4f9643e63e9ae0dbefe3028b821); PR #4258, pin 3cdd79ec3841d6a39e3aba74bb92c7c3b8523daf, candidate 59b02717db9fc0468e6593fe649908b6a36175f0 on b51541890e385a26c55fa3d588abd122cd8e0a99; registration digest 884c59eece4702b4487ed90bf8bbb55b2d4fbb48a6ad4b24e99c8607dc15da6b; independent reviews 6584985368 and 6585156655; research/composition-probes/inmem-low-threads/readback/verdict.json

# The in-memory pool's joined front end at low thread counts: PASS on the i9

**What was asked:** the first successor of `bench-inmem-lent-delivery-i9`'s LOSS: keep the two-thread gain on Wikidata, and remove `pattern`'s two-thread loss first.

**What I found:** PASS. Wall time of the lent reader against the master it is built on, pooled over two code layouts:

| file | 2 threads | 3 threads | 3 pinned | 4 pinned |
|---|---|---|---|---|
| wikidata | 0.854 [0.847, 0.861] | 0.864 [0.856, 0.872] | 0.857 [0.853, 0.861] | 0.864 [0.862, 0.866] |
| wikidata-x4 | 0.852 [0.850, 0.853] | 0.858 [0.855, 0.862] | 0.849 [0.846, 0.853] | 0.858 [0.855, 0.862] |
| pattern | 0.984 [0.971, 0.998] | 0.964 [0.951, 0.977] | 0.960 [0.950, 0.970] | 0.951 [0.942, 0.960] |

`Read` gives 0.864 to 0.873 on Wikidata. No cell of the ten files is slower beyond noise, and every forecast range held. Peak memory rises by at most 4.8 MiB.

**Why `pattern` lost before:** start-up, not decoding. Both builds execute the same work on that 314-byte file; c72a380f makes its workers wait for each other after the scan. This candidate keeps the shipped pool's thread arrangement, adds only the front end, and scans inputs under 4 MiB on the calling thread.

**What changed:** the in-memory reader reads blocks with the joined front end where its pool has three or four threads. A caller that caught a panic from its own input and read on could wait for ever, before this change as well; that is closed, with a test.

**What's next:** a release. Its i9 comparison must cover ten threads, where the candidate takes the old path and this run has no cell. A ten-thread candidate is separate work: #4243 is slower there on `json-x16`, and its caller's hash hides its gain on Wikidata (`2027-01-01-wait-reasons.md`).

**Caveats:** one machine, one attempt. Cores pinned in other ways are not timed.

**Incidents:** the first plan would have shipped the pinned counts untimed and could have failed by chance at ten threads. Review found both before the run.
