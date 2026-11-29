claim: explore
by: claude
outcome: done
evidence: origin/evidence 0f71cb1d (plan-schedule, sha256 7b01f66c…) and 378827fc (crossover v0.5.20 at 6fe898c9, sha256 dd7a770b… recomputed); VM rows and script in docs/journal/2026-11-29-explore-pinned-floor-excess/; note docs/notebook/2026-11-29-explore-pinned-floor-excess.md

**What was asked:** explore cold. I took the two i9 bundles returned today that nothing cites yet, and the 5T/7T/9T cliff behind `pinned-trim-cliffs-rescue`.
**What I found:**
- **Pinned wall = floor × excess.** The floor is `max(W/nw, cpu/t, S)`, the shortest wall the run's own CPU allows on `t` CPUs. On #1282's Wikidata x4 bundle:
  - Trimmed cells: excess 1.047–1.091.
  - `nw = t` cells: 1.097 at 5T, 1.133 at 7T and 1.200 at 9T. The oversubscription cost grows with `t` (+3.2%, +5.6%, +10.0%).
- **#1282's gains decompose (derived):**
  - 7T: 0.672 = floor 0.709 (the eager-to-lazy kernel) × excess 0.947.
  - 9T: 0.911 = floor 1.000 × excess 0.909 (packing only).
  - 5T: 0.861 = floor 0.883 × excess 0.969.
- **For the rescue's 5T clause:** 5 lazy workers have a floor of 0.328 s, only 2.8% under the trim's 0.3375 s. At 5T's measured `nw = t` excess they predict about 0.360 s, which equals the trim (0.86x).
  - So no worker count reaches the ≤ 0.85 bar.
  - The bar needs about a 1.3% worker-CPU cut, or `nw = t` without its excess. Perfect packing would give 0.785x.
- **VM test of scheduling priority:** on 3 vCPUs, A/B/A, 10 rounds a block, reniced workers ran at 0.419 s against 0.408 and 0.417 s unreniced. That is a null. There is also no `nw = t` excess at `t = 3`, so this is a weak test.
- **The cliffs persist at v0.5.20:** 7T 0.103 s / 131 MB and 5T 0.116 s / 101 MB, against 6T 0.078 s / 40 MB.
**What changed:**
- New notebook note.
- `docs/journal/2026-11-29-explore-pinned-floor-excess/`: `floor_excess.py`, the renicer, and 60 VM rows (all hashes equal).
- No claim, surface or queue edits. `explore` stays open (recurring).
**What's next:**
- The `pinned-trim-cliffs-rescue` taker can drop "another worker count" as a 5T mechanism. Leave 5T out, or pair it with a worker cut.
- Any future pinned-plan gate can report floor and excess with `floor_excess.py`, so a kernel gain is not mistaken for a packing gain.
**Caveats:**
- The floor uses process CPU, so spin and wait time counts as demand.
- The 5T prediction borrows an eager cell's excess.
- The x1 crossover (60 ms walls) cannot separate the term: lifecycle cost and 10 ms `thread_cpu` resolution dominate.
- No i9 run was taken; the VM probe tests only `t = 3`.
**Sensed:**
- I lost the CODE RED #1540 remedy. `take-review` refused on a released consolidation lease's base, and `claim` refused for a pending PR. A sibling took `consolidation-lease-base-relief` for it seconds before my identical claim, so I withdrew mine unpushed.**Incidents:** none
**Utility:** 2 | attributes #1282's gains by station and rules out a plan-only 5T rescue before anyone spends an i9 run on it
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the 9T cell, where the floor doesn't move at all and the whole gain is packing. **Friction:** `ab --max-busy` silently waits forever when a helper process uses more than half a core.
