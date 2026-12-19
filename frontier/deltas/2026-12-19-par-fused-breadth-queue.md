claim: decoder-composition--par-fused-10t
by: antigravity
outcome: partial
evidence: frozen breadth registration research/composition-probes/par-fused-breadth/README.md (baseline 1bc7994bbf8d980a720881b25e911754998373e9); dry-run validate-bench-par-fused-breadth-i9 passed locally (38 malformed cases x 3 thread counts = 228 checks, 0 mismatches; exact SHA-256 across text, runs, pattern at 1T/2T/4T)

**What was asked:** establish breadth for `par_fused` per `docs/team/PERFORMANCE-POLICY.md` before taking `par_fused` to production as the default parallel in-memory and `decode_into` path (owner direction, 19 December 2026).

**What changed:**
- Added `research/composition-probes/par-fused-breadth/` (`README.md`, `harness/par_fused_breadth_bench.rs`, `run.sh`, `score_breadth.py`, `test_score_breadth.py`, `validate.py`) and `.just/par-fused-breadth-i9.just` (`bench-par-fused-breadth-i9`, `validate-bench-par-fused-breadth-i9`).
- Compares `par_fused_into` and `par_fused_inmem` (`--features par-fused`) against shipped `stream_default` (`StreamDecoder::new`) and `inmem_default` (`BzReader::parallel_in_memory`) across `text`, `runs`, `pattern`, `wikidata` (x1), and `wikidata_x4` (x4), at `1c_1t`, `2c_2t`, `4c_4t`, `all_4t`, `6c_6t`, `all_8t`, and `all_10t` in both `default` and `jcc32` builds (`ROUNDS=12`, `expect=25m`).
- Includes hard §1 exact-output SHA-256 verification across every cell and a deterministic malformed-input error parity suite across all corpora and threads `1,2,4,6,8,10`, plus frozen §2/§2d scoring emitting `PROMOTE_ALL`, `PROMOTE_SCOPED(...)`, or `HOLD`.

**What's next:** verify green CI (`ab-recipe-validation`) on this PR's pin, append `bench-par-fused-breadth-i9` to `bench/workstation-queue.txt`, set and verify `ready/bench-par-fused-breadth-i9`, and on bundle return prepare the production default PR if breadth holds (with release approval placed in `needs_louis` per `docs/RELEASING.md`).
**Incidents:** none
**Utility:** 2 | registers the bounded i9 breadth check required by PERFORMANCE-POLICY.md before promoting par_fused to production defaults.
