# Full reader screen before whole-reader measurements

The grouped builder frozen at cb32aa9ae71ed4a081c8e8de7b0a0c6ceb238ac8
cleared both held-out tests. Against dates + LF32 and dates + LF16,
construction CPU was .759 and .744 on random, .712 and .730 on
records. Complete stage CPU was .752 [.720,.786] and .781 [.749,.815]
on random, .751 [.704,.801] and .760 [.702,.822] on records.
The 71 blocks matched through all 63,200,162 links and raw bytes.

Stage eight separate release builds at a206616f69a716ac055a99a61214fd660d80010a.
Only the version strings in Cargo.toml and Cargo.lock changed since the
earlier measurements. No flags, profile, dependency or input substitutions.
Use default cargo release settings in all eight. Freeze source before
measuring. In the order used for coding the counterbalanced grid:

1. stock at the released decoder
2. recency, #3505
3. dates, #3510
4. dates-lf, #3510 and #3509
5. dated16, #3510 and #3513 on eligible columns, fully paid
6. group, the new 64-move schedule emitting ordinary bytes and counts
7. group-lf, the same schedule with #3509
8. fused, the complete grouped carried-code decoder

The two 16-bit routes start only on the ordinary noncooperative column
path at >=131072 compact symbols, using the #3505 sample and ISA tests
from #3510. Keep the original fallback on other blocks. Use the ordinary
release kernels for all run records in these two builds. The separate
group controls test whether just the new schedule with conventional
bytes can deliver the effect more cheaply.

Use the same four inputs, reference files and public ab child mibz2
contract as #3510. Check every binary and width against full SHA-256
before timing. Each process pays for the compressed scan, scratch
initialisation, MTF, BWT, RLE, CRC, delivery through the default consumer,
hash and completion. Keep wall as primary, CPU, peak RSS and last byte.
Require successful exit and exact length and streaming hash every time.
One warmup per arm then 24 paired rounds, random case order and three
shuffled eight-arm Williams squares per case. CPU 2 for one thread and
0–3 for four. Do not run other compute experiments here at the same time.
Every sample stands, two-sided 95% paired log t intervals with 23 df.

The primary claim is fused on 1T random and records. Require both upper
limits below 1 against stock, and against each dated control require at
least one interval below 1 and both point estimates below 1. A clear wall
regression against stock or dates at any input or width blocks transfer.
Flag CPU or median RSS increases over 10%. Report group and group-lf
separately using the same test, plus direct comparisons among all three.
If the simpler build matches the fused build without a clear loss and
uses no more memory, prefer it. This is a VM screen, no adoption claim.
No re-run, changes to the rule, or workstation authorisation.
