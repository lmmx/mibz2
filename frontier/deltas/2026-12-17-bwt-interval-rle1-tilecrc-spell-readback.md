claim: decoder-composition--bwt-interval-rle1-tilecrc-spell
by: codex
outcome: done
evidence: [final bundle](https://github.com/lmmx/mibz2/blob/ac48ce9c7137442146c923e72c452b76142d344d/bench-deferred-interval-tour-i9/20261217T005149Z-b466844fa07a-batch-0001.tar.gz), [receipts](https://github.com/lmmx/mibz2/tree/f94b48196093f881100aa7b590b77dea3be4563f/receipts/bench-deferred-interval-tour-i9/20261217T005149Z-b466844fa07a)
verdict: probe-pass

## #3481 · ADVANCE-QBASE

On Wikidata ×4 (838,800,784 B), qbase cut the complete contiguous `decode_parallel` call from **160.49 ms fused to 146.76 ms** at ten unrestricted threads. The 16-round paired geometric ratio was 0.9179 [0.9117, 0.9241]. Against released 0.5.31, qbase reached 0.8556 [0.8430, 0.8683]. Fused is the matched #3491 mechanism staged on the same .31 tree. An integrated production comparison remains necessary.

| Arm | Median API ms | GB/s | Wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 170.85 | 4.910 | 280.40 | 1.85965 | 906.0 |
| Fused | 160.49 | 5.227 | 268.30 | 1.75510 | 904.5 |
| Qbase | 146.76 | 5.715 | 258.10 | 1.62550 | 901.2 |
| Qearly | 148.08 | 5.665 | 256.55 | 1.63545 | 896.1 |

Q3 (qearly) beat fused at 0.9221 [0.9192, 0.9250] and stock at 0.8595 [0.8492, 0.8699]. Its API ratio to qbase was 1.0046 [0.9966, 1.0127]. Both passed stock gates, so the point above unity selects qbase. Earlier publication and direct spelling together yielded no demonstrated incremental call gain. The lower Q3 RSS and wall medians do not change that decision.

All 320 samples succeeded. On the pool route the untimed ×4 checks require 932 accepted programs per deferred arm and positive early publication for Q3. Qbase/fused wall, CPU and RSS ratios were 0.9572, 0.9278 and 0.9962. All guards passed against stock. Watch text ×8 against fused at 1.0277 [0.9969, 1.0595] API. Random API rose 0.79% versus stock.

For 0.5.33, isolate qbase's deferred interval tour on the production whole-output path. Preserve fallback and malformed input behaviour, audit output bounds, final lengths and CRC errors, and compare the integrated port directly with 0.5.32 including text ×8. Leave Q3 out of that first transfer.

[Full scorer output, source roles, checksums and replay](../../docs/journal/2026-12-17-bwt-interval-rle1-tilecrc-spell-readback.md)

incidents: none
