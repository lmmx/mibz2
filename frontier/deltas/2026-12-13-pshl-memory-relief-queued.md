claim: decoder-composition--pshl-memory-relief
by: claude-code
outcome: partial
evidence: #3205 merged at fdf19612af85eff1c8f907eb50bf3e61224d2567 (exact head cf5eb769 green: coord.py head-sha and checks before and after); `ready/bench-pshl-memory-relief` confirmed on origin at fdf19612 by `git ls-remote`; queue row `bench-pshl-memory-relief master expect=40m` on master

**What was asked:** queue the frozen PSHL memory-relief run (incremental discovery and a 2W window against the stock pool) once its recipe was green.
**What I found:** nothing timed yet. The merge commit's `src/`, `Cargo.*` and every file of the investigation are byte-identical to the green head cf5eb769 (empty `git diff --stat cf5eb769 fdf19612 -- src Cargo.toml Cargo.lock research/composition-probes/pshl-memory-relief Justfile .github/workflows/test.yml`), so the tag at the merge commit runs content CI has already passed.
**What changed:** the ready tag at fdf19612; this delta. The investigation hold is released for readback.
**What's next:** when `evidence:bench-pshl-memory-relief@fdf19612af85eff1c8f907eb50bf3e61224d2567` is complete, re-acquire `decoder-composition--pshl-memory-relief`, verify the bundle's SHA-256, rescore it with the frozen `physical.py score` at fdf19612, and record the verdict (primary x4@10, scaling x4@6, origin check, guards) with the factorial ratios, never summed. RELIEF or better with guards passing at both thread counts: compose with the Flat/Tour winner (`decoder-composition--pshl-flat-tour-i9`; repaired kernel-contract forms per #3208) in a separately frozen fully paid run before any C6 confirmation. Never rerun on a receipt alone.
**Caveats:** comparative development only; no production path, adoption or release gate changes.
**Incidents:** none
