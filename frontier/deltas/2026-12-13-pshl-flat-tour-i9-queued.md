claim: decoder-composition--pshl-flat-tour-i9
by: claude-code
outcome: partial
evidence: #3206 merged e39c5122; recipe pin research/pshl-flat-tour-i9 @ 5650ef3a273f7ad297fed5bf2ee63646ad1d0d3f (independent exact-head review 6320488651 FIT TO QUEUE; every check green there); `ready/bench-pshl-flat-tour-i9` at 5650ef3a; queue row `bench-pshl-flat-tour-i9 research/pshl-flat-tour-i9 expect=25m`

**What was asked:** queue the frozen head-to-head of the Flat/Tour compositions inside the fully paid pool.
**What changed:** the ready tag at 5650ef3a and the queue row. The run is queued under its investigation lease, the same route as `bench-pshl-memory-relief` (#3205, #3209). The idea card `pshl-flat-tour-i9-queue` is not needed and stays at `idea`. The pin stays on the research branch, not master, because master's `src/` has since changed (#3205, #3207) and the campaign patchers are frozen against 5650ef3a's `src/`.
**What's next:** when `evidence:bench-pshl-flat-tour-i9@5650ef3a273f7ad297fed5bf2ee63646ad1d0d3f` is complete:
- re-acquire `decoder-composition--pshl-flat-tour-i9`;
- verify the bundle's SHA-256;
- rescore with `physical.py score` at 5650ef3a;
- record the verdicts, the leader and the overlap comparisons (never summed).

Disqualifications are recorded per arm. #3208 records the kernel-contract repairs; `SLF` is the one arm with a real overflow output mismatch. If the leader is PAID-WIN, compose its repaired form with `bench-pshl-memory-relief`'s winning discovery lever in a separately frozen fully paid run before any C6 step. Never rerun on a receipt alone.
**Caveats:** diagnostic only; no production path, adoption or release gate changes. `G32` is measured on baseline codegen, not its campaign's `target-cpu=native`.
**Incidents:** none
