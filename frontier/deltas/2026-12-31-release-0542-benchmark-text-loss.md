claim: release-0-5-42
by: claude-code
outcome: partial
evidence: Benchmark runs 52914275690, 52905389612, 52897837030, 52881841808, 52869280679 (artifacts bench-pr-*)

# 0.5.42's paired benchmark reads text slower at one thread, and the loss stands

**Reading.** Head 970c8c7c against v0.5.41 (e2981453), Xeon Platinum 8573C, 10 paired rounds, outputs identical. `text` at one thread takes 2.4% [1.3, 3.5] more wall time and 2.2% [1.2, 3.2] more CPU, about 1 ms on 62 ms. No other cell is slower beyond noise in wall time. Wikidata is level: +2.2% [-1.1, 5.7], +0.4% [-1.8, 2.6] and 0.0% [-1.6, 1.5] at one, two and four threads.

**It is the second such reading on this CPU model.** The five hosted runs compare the same decoder change:

| run | CPU | `text` 1T | `text` 2T |
|---|---|--:|--:|
| 52869280679 | Xeon 6973P-C | -0.1% [-4.4, 4.4] | -0.4% [-5.0, 4.4] |
| 52881841808 | EPYC 9V45 | +1.5% [-1.0, 4.1] | +0.2% [-6.2, 7.1] |
| 52897837030 | Xeon 8573C | **+1.9% [0.4, 3.4]** | **+5.3% [0.1, 10.8]** |
| 52905389612 | EPYC 9V74 | -0.4% [-1.2, 0.3] | -0.8% [-6.7, 5.5] |
| 52914275690 | Xeon 8573C | **+2.4% [1.3, 3.5]** | +1.7% [-2.2, 5.7] |

**Correction.** `2026-12-31-release-0542-opened.md` and #4187's squash message call the first reading settled by the re-run. The re-run was on an EPYC 9V74, so it could not show whether the loss was particular to the Xeon 8573C. The loss has now shown again there, so under PERFORMANCE-POLICY section 2 it stands. The Benchmark is not run again.

**Policy.** The loss is above 1.5%, and the largest Wikidata gain (2.5%, on the i9) is below the 5% that the envelope for a larger `text` loss requires. Accepting it is reserved for Louis. His exceptions for 0.5.41 do not apply. The release is held.

**Cause, as far as it is traced.** The alignment of the compiled code, on a cloud VM with the same generation of CPU (research/v0541-10gbs/alignment/README.md). #4187 leaves the functions that this decode uses unchanged but moves them by 16 bytes within a 64-byte line. 0.5.41's own code, moved the same way, slows by 0.89% [0.51, 1.26]. 0.5.42 moved back matches 0.5.41: -0.04% [-0.41, 0.32]. The effect there is smaller than CI's 2.4%, so the full size of the loss is not reproduced.

**No repair is proposed.** The position is set when a program is linked, so padding this crate to suit one benchmark binary would not carry over to users' programs, and would be tuning to the benchmark. PERFORMANCE-POLICY counts such a difference as real cost, so the finding explains the loss and does not waive it.

**Not known.** Whether the i9 shows it: #4187's i9 run timed `decode_parallel` and not the streaming reader. The preflight would time it.

**State.** The sweep and the preflight are not signalled. No attempt of either is used.

**Next:** Louis's decision. The recommendation is to accept the loss for this candidate only and go on to the two i9 gates.

incidents: none
