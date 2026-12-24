#!/usr/bin/env python3
"""P11.2 ledger: realised F2 consumer K (x1 ms pf, i9) from the VM measurement (lz_vm*.csv / lz_v*.csv).
Two transfers, both labelled: (C) cycles: best measured cycles/record x z / 4.881 GHz (the frontier clock) + i9 miss
penalty for sources beyond 256 KiB (VM L2 is 2 MiB/core, i9 256 KiB): 655,644 x 3.12 ns (mlp_open_l3 - l2,
i9p:4968/4961); (R) ratio: (consumer / Open invert_runs, same blocks, interleaved) x Open's i9 Runs->T share
(Runs->Output 188.90 pf - OPL settle 14.66).  Settle: OPL fused model 14.66; floor CRC 9.40 (R6 frontier) + RLE1
in-place fix-up 3.63 (rle1 stage 0.0173 ns/B) = 13.03; VM separate kernels 0.33-0.37 cyc/B -> 14.2-16.0."""
Z, GHZ, FAR = 5_824_154, 4.881, 655_644
cyc = (22.56, 24.52)            # best rounds: lz_decode (lz_vm.csv r5, lz_v1.csv r6); variants v2/v3 no better
ratio = (0.2285, 0.2443)        # lz/open over all runs of lz_decode
open_T = 188.90 - 14.66
settle = {'floor 13.03': 13.03, 'OPL fused 14.66': 14.66, 'VM kernels 14.2-16.0 (hi)': 16.0}
copyC = [c * Z / GHZ / 1e6 for c in cyc]
copyR = [r * open_T for r in ratio]
far = FAR * 3.12 / 1e6
print(f'copy loop (C) {copyC[0]:.2f}-{copyC[1]:.2f} ms + far-source {far:.2f}; (R) {copyR[0]:.2f}-{copyR[1]:.2f} ms')
for k, v in settle.items():
    print(f'  settle {k:26s}: K(C) {copyC[0] + far + v:.2f}-{copyC[1] + far + v:.2f}   K(R) {copyR[0] + v:.2f}-{copyR[1] + v:.2f}')
for line, K in (('closes last window (R7 N1)', 38.6), ('keeps window alive', 34.0)):
    room = K - far - 13.03
    print(f'{line}: K <= {K} needs copy loop <= {room:.2f} ms = {room * 1e6 * GHZ / Z:.1f} cyc/record (measured best {cyc[0]})')
print(f'A_10 = 119.16 - K: {119.16 - (copyC[0] + far + 13.03):.2f} (optimistic corner) .. {119.16 - (copyR[1] + 16.0):.2f}')
