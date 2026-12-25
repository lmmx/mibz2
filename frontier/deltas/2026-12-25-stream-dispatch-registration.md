claim: decoder-composition--stream-source-pool
by: claude-code
outcome: partial
evidence: PR #3923; research/composition-probes/stream-source-pool/dispatch/README.md; origin/evidence stream-pool-predict-i9/run-20261225T001810Z.tar.gz (#4047)

**What was asked:** the two costs left open by the ADMIT of 25 December (15.5% on Wikidata followed by text; five decodes 110 to 130 ms too long), then the production change to `BzReader::parallel`.
**What I found:**
- The feeder already holds the headers of the next blocks. A run of 16 that do not suit the pool now passes the chain to the stream decoder at the run's first block, before any of them is started. On a 4-CPU VM `mixed` took 0.983 [0.962, 1.005] of the stream decoder, the sum of its parts. The i9 has not measured it.
- The same look at the first segment replaces the 4 KiB read ahead of the reader. Nothing is read on the caller's thread, and slow, failing and panicking sources behave as before.
- The slow decodes carry the same excess whatever the file, with every thread busy and the pool's counts unchanged. A spell of low clock fits that; no counter was recorded, so it is a guess. Four hundred decodes on the VM showed none. Over the three runs the stream decoder's 0 in 1,236 against the pool's 5 in 1,332 happens by chance about one time in 27.
- The release-scaling contract pins up to 10 threads to one CPU a core. The admitted placements are unrestricted, so the change can move that contract only at 12, 16 and 20 threads.
- Review 6502986746 of 5d454375 (not fit to queue) found two faults, both fixed: off the ten-core i9 text was given a decoder of more threads than `StreamDecoder::new` plans, and a source that returned no bytes once was taken as ended.
- The fixed cost on `pattern` at 10 threads on the VM (1.058 [1.041, 1.073] over 120 rounds) was glibc's: its mmap threshold rises only when a mapped buffer is freed, and the pool freed none until the end, so 53 block buffers were each mapped anew. With the threshold fixed by environment for both arms the loss was gone. Freeing the 1.3 MB read buffer (982e9901) cured part of it: 1.018 [1.002, 1.032] here, 1.055 [1.033, 1.078] and 1.073 [1.051, 1.095] for the reviewer (6503214416), since the workers' 3.6 MB buffers were still mapped anew. The hand-over now frees an untouched 4 MiB first, as large as the old reader's: the same mappings as the stream decoder, and 1.006 [0.991, 1.019] over 200 rounds.
- A single short text file costs 1.5 to 2.5 ms more on two 4-CPU VMs at 10 threads (1.021 and 1.035), cause not established. The contract judges it at 12, 16 and 20 threads.
- 96cca5bc passed review and CI but carried no row for its recipe in its own queue file, so `run-signal` refused it and nothing ran. This head carries the row, and master with #3992, which leaves the blocks that the open kernel refuses as they were.
- The base is master after 0.5.37, whose pinned 10-thread default (6 workers, window 24) is the one the pinned question is asked against.
**What changed:** `BzReader::parallel` takes the pool from 8 threads on a shared affinity of eight cores or more. The hold on back halves and its feature are removed; they stay in history at 5b0a6b66. `bench-stream-dispatch-i9` is registered: the contract, then x1, x4, distinct and mixed input at 8 to 20 threads, pinned 8 and 10 as a separate question, and cycle counts for every decode.
**What's next:** independent review of the exact head, CI, a queue row after the 0.5.37 preflight.
