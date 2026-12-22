claim: decoder-composition--direct-prefault-128k-i9
by: antigravity
outcome: partial
evidence: PR #3882 merged (79d45962b0d8e77739f75e0ea83cafea92ad0f3e, head 613b38cc364734b20f2e33ad3e56a37c51e70483), v0.5.35 pin de62367f42d7912b58bc93cbffe32e556aa2a11a, research/composition-probes/direct-prefault-128k-i9/results/miri.txt, research/composition-probes/direct-prefault-128k-i9/results/checks.txt, research/composition-probes/direct-prefault-128k-i9/results/memlimit_checks.md, research/composition-probes/direct-prefault-128k-i9/B5_AUDIT.md

# Frozen three-arm i9 follow-up for `K1_chunked_mpw_128k` (`v0.5.35`) — Miri & >16 MiB malformed complete

- Merged research PR `#3882` at exact head `613b38cc364734b20f2e33ad3e56a37c51e70483` (`79d45962b0d8e77739f75e0ea83cafea92ad0f3e`).
- Merged `origin/master` (carrying `#3883`'s `0.5.35` History queue rows and `#3882`) into `research/direct-prefault-128k-i9` (no force-push).
- Moved recipe definitions out of `Justfile` into `.just/factorial-sstar-guardrail-followup-i9.just` (zero edits to `Justfile`, `src/`, `Cargo.*`, `research/whole-output-provisioning/`, or `.just/stage-counters-i9.just`).
- Silenced `Buffer::finish` staging warning via `#[cfg(test)]`: both `default` (`2ae4cfb0…`) and `jcc32` (`94cdcc38…`) release builds emit zero warnings.
- Completed VM pre-promotion receipts on staged stamp `85273e12179a` (not i9 timing evidence):
  - Nightly Miri (`results/miri.txt`): `6/6` `prov128::tests` PASS (`114.30s`, zero UB).
  - Unit tests: `prov128::tests` `6/6`, `placed::contiguous::` `21/21`, `test_score.py` `10/10`, `test_workstation_queue.py` `12/12`.
  - `exact` `8/8` corpora; `reuse` (`try_decode_into`) `18/18` passes with `calls=0, bytes=0`.
  - `LD_PRELOAD` refusal: `EINVAL`/`ENOSYS` latch after 1 call; `ENOMEM`/`EFAULT` fail cleanly once per block; standalone `direct-mpw-128k` `REFUSE_AFTER=3` (`calls=67, bytes=393216, failed=64`, exact).
  - Exact error-string malformed parity: `1,200/1,200` on `text.bz2`; `16/16` targeted above-16-MiB on `text-x8.bz2` (`calls=[0, 913, 7383]`); `16/16` targeted above-16-MiB on `wikidata-x4.bz2` (`calls=[0, 13418, 93919]`).
  - `RLIMIT_AS` parity (`384 MiB` OK, `512 MiB` abort `189678928` B); Docker cgroup v2 zero-swap hard physical-memory limits (28 cases, identical exit codes/RSS/exact outputs across all 3 arms; clean `137` below working set; clean `ENOMEM` fallback).

## Next Action

Obtain independent exact-head `Verdict: FIT TO QUEUE` and `B5 Verdict: ACCEPT` review on `#3884` at green CI, wait for `#3871` readback and `#3883`'s four `0.5.35` History runs, then queue behind them through `queue_rows.py` / `run-signal.yml`.
