claim: decoder-composition--direct-prefault-128k-i9
by: antigravity
outcome: partial
evidence: PR #3882 (613b38cc364734b20f2e33ad3e56a37c51e70483), v0.5.35 pin de62367f42d7912b58bc93cbffe32e556aa2a11a, research/composition-probes/direct-prefault-128k-i9/results/checks.txt, research/composition-probes/direct-prefault-128k-i9/results/memlimit_checks.md, research/composition-probes/direct-prefault-128k-i9/B5_AUDIT.md

# Frozen three-arm i9 follow-up for `K1_chunked_mpw_128k` (`v0.5.35`)

- Opened research PR `#3882` for `research/first-call-output-memory` (Phase 1 decomposition + Phase 2 `K1_chunked_mpw_128k` KEEP / `K2_tile_nt_stream` STOP).
- Prepared frozen three-arm i9 follow-up `bench-direct-prefault-128k-i9` under `research/composition-probes/direct-prefault-128k-i9/` and `.just/direct-prefault-128k-i9.just` (zero edits to `src/`, `Cargo.*`, `research/whole-output-provisioning/`, or `.just/stage-counters-i9.just`).
  - Arms: `direct-plain`, `direct-mpw-block` (`#3871`), `direct-mpw-128k` (`K1`), one binary per build (`default` and `jcc32`).
  - `12` balanced rounds × `5` corpora (`wikidata-x4`, `wikidata-distinct-1200`, `text-x8`, `text`, `random`), separate `api_s`/`wall`, and separate unmultiplexed Comet Lake RFO/L2 `perf stat` pass (`counters_rfo.py`).
  - Frozen timing and RFO/L2 counter predictions committed in `PREDICTIONS.md` before any i9 data.
  - Structural reusable-buffer exclusion (`Decode::provision_mode` defaults to `0`, only set in `attempt_budget` on fresh `try_zeroed` with `capacity >= 16 MiB`).
- Completed VM verification and safety receipts (not i9 timing evidence):
  - `prov128::tests` `3/3`, `placed::contiguous::` `21/21`, `test_score.py` `10/10`, `test_workstation_queue.py` `12/12`, final `run.sh validate` PASS on both `default` (`7a7581f0…`) and `jcc32` (`65bf8ac9…`) builds.
  - `exact` `8/8` corpora; `reuse` (`try_decode_into`) `18/18` passes with `calls=0, bytes=0`.
  - `LD_PRELOAD` refusal: `EINVAL`, `ENOSYS` (sticky latch after 1 call), `ENOMEM`, `EFAULT`, and standalone `direct-mpw-128k` `REFUSE_AFTER=3` (`calls=67, bytes=393216, failed=64`, exact).
  - `1,200/1,200` malformed mutants on `text.bz2` exact; `RLIMIT_AS` parity (`384 MiB` OK, `512 MiB` abort).
  - Docker cgroup v2 zero-swap hard physical-memory limits (28 cases across `text-x8` and `wikidata-x4`, including tight limits and `ENOMEM` injection): identical exit codes, RSS, and exact outputs across all 3 arms; clean OOM kill `137` below working set.
- Miri is unavailable on this VM and remains explicitly noted as an open item before production promotion.

## Next Action

Independent exact-head `Verdict: FIT TO QUEUE` review and independent B5 review (`B5_AUDIT.md`), CI green (`ab-recipe-validation`, `no-ai-attribution`), wait for `release-0-5-35` and `#3871` readback, then queue behind release work through ordinary queue/signal rules. Open production PR only if i9 confirms a worthwhile first-call gain with guardrails intact.
