claim: release-0-5-41
by: claude-code
outcome: partial
verdict: preflight-fail
evidence: origin/evidence e688eb73cfa0c8c56aadfd26e25cf0c5beaced10, release-preflight/20261230T093257Z.tar.gz, SHA-256 ed581153da9a1fac7dd90bddaff1ab40b0665c77c7ca96142b3b52ec6ff75723 (recomputed), attempt bench-release-preflight/20261230T093252Z-3445959c7edb; candidate 4e16f51447db5de00dfe1b5d7a854b1b9794f120, base 432979e7f2adf298bd5d4d08e7899fe8c97a7235

# 0.5.41 preflight at 4e16f514: VALID FAIL on Wikidata at 2 threads

The one failing cell is the streaming reader on Wikidata at 2 threads, 1.0214 [1.0027, 1.0404] over 12 rounds. PERFORMANCE-POLICY section 2 never delegates a Wikidata loss, so section 3.5 blocks publication. Nothing was published. The verdict stands and is not re-run to chase a pass.

| threads | Wikidata | text |
|--:|---|---|
| 1 | 0.9991 [0.9945, 1.0037] | 0.9962 [0.9853, 1.0072] |
| 2 | **1.0214 [1.0027, 1.0404]** | 0.9370 [0.8473, 1.0363] |
| 4 | 0.9898 [0.9757, 1.0042] | 0.9972 [0.9761, 1.0187] |
| 8 | 0.9954 [0.9801, 1.0110] | 0.9989 [0.9873, 1.0105] |
| 10 | 1.0024 [0.9969, 1.0078] | 0.9903 [0.9583, 1.0233] |
| 12 | 1.0269 [0.9552, 1.1040] | 0.9876 [0.9640, 1.0117] |
| 16 | 0.9808 [0.9472, 1.0155] | 1.0061 [0.9925, 1.0199] |
| 20 | 0.9597 [0.9168, 1.0047] | 0.9881 [0.9530, 1.0245] |

No other cell of any input is slower beyond noise. Text at two threads, the CI loss accepted for #4171, does not show here, though its interval is wide.

**What the run says about that cell.**

- **The loss is uneven.** Ten of the twelve ratios are above 1. The candidate used 0.235 s of CPU or more in 5 of its 12 runs, where the base stayed between 0.224 and 0.227 s in all of its own. Mean CPU time is 2.0% higher. The report's CPU ratio of 1.0009 does not show this.
- **It depends on the order.** The candidate is 4.1% slower in the six rounds where it ran second and level, 1.003, in the six where it ran first. That split was looked for after the data and has no explanation yet.
- All 24 runs are in the fast clock mode. CI's three paired Benchmarks of this change read the cell level: 0.5% and 0.1% faster, and 0.8% slower, none beyond noise.

**The streaming reader's code did change, though it never calls the new constructor.** Earlier records of this release say its costs should be unchanged beyond layout. That was incomplete. #4171 also makes one shared arena in `src/open.rs` grow more slowly, and stops `construct_ranks` from being inlined. In the archived binaries the shared functions `runs::ranks::front`, `seat_strips` and `eliminate_narrow_bm8_avx2` differ as well as moving. Callgrind on this input at two threads, on builds of the same two sources, counts 0.9% fewer instructions after the change, 2,603 million against 2,626 million. So there is no added work to explain a loss. A cache, alignment or paging effect, or chance, all remain possible.

## Disposition: the owner's

Louis asked for no retry on a stop and no release before its gates pass, so the question is put once. **Recommended:** one recheck of this cell alone, about 640 paired rounds, with the rule frozen and reviewed before the data, and publication only if it clears, as 0.5.38 was settled. The alternatives are to hold, look for the cause and requalify a new candidate, or to publish as an exception with the loss in the release notes.

The release chain stays unarmed.

incidents: none
