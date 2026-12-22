claim: release-0-5-35
by: release-0-5-35
outcome: done
evidence: recalibrate-0535-retuned/run-20261222T041351Z.tar.gz at 84cbabdf, SHA-256 c191933d70aa1a579a0c9ee71365b99aa30972e1e478d4ec4f33766b5bca41fb (checked against the bundle), attempt bench-recalibrate-0535-retuned/20261222T041346Z-f90814c81981, pin and commit.txt f90814c81981a79478f63ddde203ea283016a7bf (the 0.5.35 candidate: #3858, the retune #3873 and this sweep's registration #3874)

# 0.5.35 §5c sweep on the retuned candidate: no adoption; the release chain and Deploy accept it

`bench-recalibrate-0535-retuned` (registration `docs/journal/2026-12-22-recalibration-0535-retuned-registration.md`) ran on the i9-10900K from 04:13Z, exit 0, finished. Every family keeps its reference at every count: pinned 4, 6, 8 and 10; unpinned 4 to 20; the dispatch family. No VOID.

- **Unpinned at 10 threads**, the shipped 6/24 (#3873) against 8/32: Wikidata x4 0.9910 [0.9561, 1.0272], inconclusive (p 0.295); text 1.2413 [1.2105, 1.2728] and random 1.0104 [1.0014, 1.0196], both slower; memory 1.06 to 1.26 of 6/24's. 8/32 does not adopt back. The prediction (8/32 about 1.6% slower on Wikidata x4, no adoption) holds on the adoption; the Wikidata interval is wider than the 7dd82f53 run's.

## Acceptance for the candidate f90814c8

- `release_chain.sweep_evidence`: accepted (fresh: the measured commit is the candidate; a plain no-adoption).
- `release_preflight._check_recalibration_5c` (Deploy Release's verifier) with this sweep as the recalibration: no problems.
- `release_chain.plan` on the prepared declaration (candidate f90814c8, base v0.5.34, patch, this sweep, paired Benchmark run 50970119950, the preflight row, the claim pin): `ready-preflight`, prerequisites pass.
- Paired CI Benchmark 50970119950 at f90814c8 against v0.5.34: success. Every check on f90814c8: completed without failure.
