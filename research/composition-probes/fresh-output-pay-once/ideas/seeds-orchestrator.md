# Seeds written before the ledger, the model or any simulation (26 December 2026)

Kept apart so that the inventing passes stay independent. Nothing here is priced or checked. Guesses are guesses.

| id | relationship changed | guess |
|---|---|---|
| S1 | **Scratch belongs to the phase, not the worker.** A worker takes a decoder's scratch from a last-in-first-out list when it starts a plan and gives it back when the plan ends, so sets of scratch alive = plans running (about 6 to 7), not workers (10). Less in the shared cache between two uses of a line, fewer scratch pages to touch and free. | up to 4% if the shared-cache cliff is real |
| S2 | **Scratch pages become output pages.** The last output pages are made of memory the call already touched, so about 13,600 pages are not touched twice nor freed on one thread. | 1 to 3 ms |
| S3 | **The page tape lives in the block's own unwritten destination**, once its length and every earlier length are known, before the chase. | unknown |
| S4 | CRC tile smaller than L1 (32 KiB today equals L1). | under 1.5% |
| S5 | Pages zeroed by the idle hyperthread of the same core, just ahead of the writer, so zeroes land in the writer's own L2. | unknown; a closed route on a VM without idle siblings |
| S6 | System calls inside the epoch (`munmap`, `mprotect`, `mremap`) and the interrupts they send to the other nine cores: part of the unnamed 49 core-ms of kernel time? | unknown |
| S7 | 2 MiB pages: on a 20 MiB cache with ten writers the zeroes are evicted before they are overwritten, so traffic should triple. A paper kill to check. | negative |
