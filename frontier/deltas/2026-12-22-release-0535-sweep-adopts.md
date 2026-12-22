claim: release-0-5-35
by: release-0-5-35
outcome: partial
evidence: recalibrate-0535/run-20261222T003532Z.tar.gz at b76f0ecd, SHA-256 423225c717f4001385bec632a598ce1b2647fcc515fb10f40b595ac158ee3e09 (checked against the bundle), attempt bench-recalibrate-0535/20261222T003527Z-7dd82f53c5ea, pin and commit.txt 7dd82f53c5ea4aa477bbfb821487083e19020d2f (worker-cost inputs identical to the candidate be447b48), input digest e9c0eaf9...

# 0.5.35 §5c sweep at the candidate: one adoption, unpinned at 10 threads

`bench-recalibrate-0535` (registration `docs/journal/2026-12-21-recalibration-0535-registration.md`, 0.5.34's frozen design) ran on the i9-10900K from 00:35Z to 01:51Z, exit 0. It replaces the 8f0c0224 run, which the release chain and Deploy Release reject as stale for the candidate (#3870 records the failed setup attempt in between).

- **Unpinned family, 10 threads: ADOPTS `mibz2-occ-6-24`** (lazy 6 workers, 24 blocks in flight) over the shipped `mibz2-occ-8-32`. Wikidata x4 (gain family) 0.9841 [0.9795, 0.9888], one-sided p 6.91e-06, rejected under Holm over the family's 25 main-corpus cells; text 0.8202 [0.7935, 0.8479], faster; random 0.9917 [0.9786, 1.0049], inconclusive; peak memory 0.896, 0.814 and 0.857 of 8/32's. No cell slower.
- **Every other count and family: the reference stays.** Unpinned 12, 16 and 20 threads keep 8/32; pinned 4, 6, 8 and 10 keep their trims; the dispatch family keeps `mibz2-inmem` over `mibz2-mem` (Wikidata x4 1.2089 at 10 threads, slower).
- The 8f0c0224 run pointed the same way at 10 threads unpinned (0.9562 [0.9209, 0.9929], p 1.2e-02) without reaching Holm; this run's tighter interval does. The verdict is frozen as it stands; nothing is re-run.

## Disposition

RELEASING §5c: the retune ships in this release as a C6 adoption with one independent review, then a §5c sweep the release chain accepts for the retuned candidate, then the §3.5 preflight on it. The retune (this PR) runs lazy 6/24 at exactly 10 threads asked on ten shared cores (`shared_workers_at`); 11 to 20 threads keep 8/32 and other core counts keep `shared_workers`. The streaming reader (`BzReader::parallel`) and every stream-decoder fallback at that cell change; the in-memory reader's pool and `decode_parallel`'s direct route do not.

The release chain cannot reuse this sweep for the retuned candidate: its check counts any `src/parallel.rs` change as a worker-cost change (Deploy's verifier exempts only the named trim constants' values, which this retune's shape is not). A sweep at the retuned master follows the merge, with `tests/recalibrate_arms.rs` naming 6/24 as the shipped arm at 10 unpinned.
