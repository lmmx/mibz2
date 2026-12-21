claim: release-0-5-35
by: release-0-5-35
outcome: done
evidence: release-0535-apis-r2/run-20261221T214003Z.tar.gz at 5f9c225c, SHA-256 82397a7c08cea9135186d63ac9ce51ca668ac3ad7e3971594eb6078f648cfd2f (checked against the bundle), attempt bench-release-0535-apis-r2/20261221T213958Z-11f684fcbc71, pin 11f684fcbc71582033cd770a44cf5d801adeb94a (PR #3858)

# 0.5.35 gate (b), second registration: PASS

`bench-release-0535-apis-r2` (registration `docs/journal/2026-12-21-release-0535-apis-r2-registration.md`) judged every public decode API of the release head against v0.5.34 on the i9-10900K: 10 unrestricted threads, 12 paired rounds, exit 0, byte parity on every corpus, no validity problem. `verdict.txt`: **VERDICT=PASS**; every API passes §3.5's rule and the required gain holds.

## The owner's bar (Wikidata x4, wall ratio candidate/base [95% CI])

| API | buffers | x4 | x1 | bar | result |
|---|---|---|---|---|---|
| `BzReader::parallel_in_memory`, lent | recycled | **0.9274** [0.8956, 0.9604], 139.65 to 131.35 ms | 0.9076 [0.8721, 0.9445] | gain | met |
| `decode_parallel` | fresh | 0.9939 [0.9746, 1.0136], 261.55 to 256.95 ms | 0.9727 [0.9560, 0.9897] | no loss | met |
| `BzReader::parallel` (streaming), read | recycled | 0.9584 [0.9215, 0.9968], 153.35 to 150.85 ms | 0.9879 [0.9371, 1.0415] | no loss | met |

The other APIs, Wikidata x4: in-memory read 0.9518 [0.9264, 0.9778]; streaming lent 1.0079 [0.9735, 1.0435]; file to file through the streaming reader 1.0062, through the in-memory reader 1.0008, through `decode_parallel` 0.9911 [0.9855, 0.9967]. No secondary-corpus or RSS failure.

## Reading

- The pooled routes carry S*: the in-memory reader gains 5-7% on Wikidata (lent x4 -7.3%), in line with the first run (0.9493) and the factorial (-4.1%).
- Restoring the deferred interval tour removed the first run's `decode_parallel` loss: x4 is now level (0.9939) and x1 gains 2.7%. File to file through `decode_parallel` moves from a 1.5% loss to a 0.9% gain.
- Streaming read shows a small x4 gain this time (0.9584), against 1.0027 in the first run; the registration held it only to no loss, and the two runs' intervals overlap.

## Next

The §5c sweep (`bench-recalibrate-0535`, #3868) measured 8f0c0224. Both the release chain (`release_chain.sweep_evidence`) and Deploy Release's verifier (`release_preflight._check_recalibration_5c`) treat it as stale for the candidate: `src/placed/contiguous.rs`, `src/open/out_tail_tour/program.rs` and `src/parallel.rs` changed after it, and they are worker-cost paths (the trim-file exemption does not apply). A fresh sweep runs on the merged master candidate before the release chain is armed.
