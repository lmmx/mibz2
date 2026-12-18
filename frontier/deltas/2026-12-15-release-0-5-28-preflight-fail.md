claim: release-0-5-28
by: claude-code
outcome: blocked
evidence: attempt `bench-release-preflight/20261215T015046Z-6a1a0d5aa507` (queued at 6a1a0d5a, candidate 2a34e81643d2ff2b4bc2e042ab7a68a6290efd24 against py-0.5.27 ea0bbacc1cbfcb5c03529b6dd688798c67143fc4); evidence `release-preflight/20261215T015051Z.tar.gz` at evidence commit ac13180d, sha256 `272f6f056e7c872b00980c7949c12222410d45f592df47e3c09c022033d6c10b` (re-verified); `release_preflight.py judge` re-run locally

**Frozen verdict: VALID FAIL.** "primary wall regression: Wikidata wall loss beyond noise (never delegated; Wikidata has precedence): wikidata 20T 1.0150 [1.0003, 1.0299]". The bundle is valid with byte parity. It has no secondary, memory or recovery failures.

| cell (i9-10900K, 12 rounds) | wall | CPU | peak RSS |
|---|---:|---:|---:|
| Wikidata 1T | **0.7397** [0.7183, 0.7617] | 0.752 | **0.591** |
| Wikidata 2T / 4T | 1.0072 [0.9844, 1.0305] / 1.0154 [0.9970, 1.0341] | 1.005 / 1.001 | 1.016 / 0.998 |
| Wikidata 8T / 10T / 12T | 1.0018 / 1.0004 / 1.0050 (all within noise) | ≈1.00 | 1.042 / 0.996 / 0.986 |
| Wikidata 16T | 0.9992 [0.9334, 1.0696] | 0.996 | 0.995 |
| **Wikidata 20T** | **1.0150 [1.0003, 1.0299]** | 0.999 | 0.993 |
| text 1T–20T | 0.9704–1.0350, every interval covering 1 | | ≤ 1.019 |

**Reading.** 0.5.28's one `src/` change runs only in the one-thread `Seq` path (`BzReader::new`, `decode`, `decode_blocks`). At 20T the default decoder is the parallel plan; it never constructs `SeqRouted`, and its CPU ratio is 0.999. The 20T loss's lower bound is 0.03% above one. It is one of 16 primary cells, which is the 0.5.27 pattern (16T 1.0131 [1.0011, 1.0252], waived in #3380). This is an explanation, not a disposition. The frozen verdict stands, and §3.5 reserves an exception to the owner.

**Not done, by rule:** no revert (the change cannot run in the failing cell, and reverting would discard the measured one-thread gain), and no repeat to chase a pass. The separately required preflight of the superseded candidate `bb6d710c` (#3047 + #3394; pin superseded at 02:10Z, before this result at 02:18Z) was queued at 839a0b34. It was declared before data not to override this verdict, and its result goes to the owner's decision.

**Owner decision requested** (`needs_louis` on the card): a RELEASING §3.5 exact-pin waiver to publish 0.5.28 at `bb6d710c4f` against py-0.5.27, as for 0.5.27. Recommended: grant it. The single 20T cell is +1.5% on a path the release does not change. The release delivers Wikidata one-thread wall −26% and peak RSS −41% on the i9 (−17% / −40% on CI's EPYC), plus −36..−45% peak RSS for Python whole-output reads.

**Incidents:** none
