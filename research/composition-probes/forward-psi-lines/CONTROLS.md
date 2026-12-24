# Admission to held streaming

The [training decision](results/train.txt) passed. Frozen held comparison at 15b6e2424, one ten-round panel with the additional clean control. The unclocked binaries have digests [078a4e57 and bbbc0ec7](results/stream-kernels.txt). Both have the release AVX2 fill and room walk. Only the second has the compact scatter and forward walk. [The uninstrumented damage check](results/unclocked-checks.txt) reproduced the same 195,127,494-byte transcript in both.

## Paired text uncertainty

At ten explicit workers, text wall and CPU were 0.855 [0.628, 1.164] and 0.869 [0.664, 1.137]. The A/A CPU ratio was 1.162 [1.0003, 1.349]. The two stock runs also disagree on six-worker text. There is no confident text speed claim. The [memory ratios](results/resources.txt) are much more precise here. Text w10 peak RSS was 0.759 [0.734, 0.785] and minor faults 0.761 [0.728, 0.795]. RSS includes the complete output, retained workspace, thread costs and all other process storage. It does not isolate cache behaviour. At ten on e the wall ratio was 0.920 [0.863, 0.982] and at ten on pattern it was 0.746 [0.607, 0.918]. These are VM observations.

## Held correctness before the next clock

All [122 whole blocks](results/reserved.txt) from the 13 candidate and supplemental windows matched the windows example's decoders with checked CRCs. Each aggregate contains 114 of them, 107 eligible. Keep the registered v04 overlap in mind when using the original v. The clean aggregate replaces it with v12 before concatenating the independently re-framed windows. The nested journal uses 1,206 files, 13,049,420 bytes repeated as four compressed streams.

[Both differential builds](results/held-checks.txt) ran each input serially and with ten workers, checking the LF relation before and after every eligible call. The 24 processes checked 1,184,120,564 real entries per verification pass and delivered 2,274,631,504 bytes. These include repetitions. All 1,448 eligible calls built successfully. Each matched its own independent column, reconstructed every output row and delivered all expected bytes. The serial and parallel key digests use encounter and sorted order respectively.

| control | eligible calls per process | checked rows | delivered bytes |
|---|---:|---:|---:|
| nested journal | 60 | 52,125,296 | 52,197,680 |
| registered v | 107 | 95,752,231 | 97,200,000 |
| clean v | 107 | 95,792,614 | 97,200,000 |
| phase | 88 | 52,360,000 | 52,360,000 |
| random | 0 | 0 | 60,000,000 |
| Wikidata | 0 | 0 | 209,700,196 |

The last two rows are controls for reader effects outside the eligible path. Their clocks can bar a pass under the registration. They cannot supply a positive claim for this inversion.
