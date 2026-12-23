claim: decoder-composition--interval-rle1-tilecrc-production
by: codex
outcome: done
evidence: [final bundle](https://github.com/lmmx/mibz2/blob/eac66b135a82fc50a32f3679af8269ea46b23ddd/bench-interval-rle1-tilecrc-i9/20261216T233751Z-f7ade6543baf-batch-0003.tar.gz), [receipts](https://github.com/lmmx/mibz2/tree/85778248953b4f3c789f4d23425706a615cb0d4d/receipts/bench-interval-rle1-tilecrc-i9/20261216T233751Z-f7ade6543baf)
verdict: probe-pass

## #3497 · DEVELOP-EW on released 0.5.31

On Wikidata ×4 (838,800,784 B), ten unrestricted threads, the combined EW arm returned a fresh contiguous vector in **162.266 ms (5.169 GB/s)** against 169.111 ms (4.960 GB/s). The paired API ratio over 12 rounds was 0.95822 [0.94538, 0.97124]. The child repeats the compressed Wikidata input four times before the API clock and checks the length after hashing. The grid contains 576 successful measurements across both routes.

| Whole-output arm | Median API ms | Process wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | ---: | ---: |
| Stock | 169.111 | 284.35 | 1.87745 | 921.96 |
| W, wide spelling | 166.978 | 280.20 | 1.85250 | 920.16 |
| E, interval RLE1 and tile CRC | 163.144 | 275.30 | 1.81470 | 919.07 |
| EW | 162.266 | 274.75 | 1.80875 | 921.96 |

E carries most of the benefit. EW beat W at 0.96782 [0.95799, 0.97775], while EW/E was 0.99731 [0.98734, 1.00738]. The factorial cannot split interval RLE1 from tile CRC. CPU and wall improved, RSS stayed flat. Random whole-output API rose 2.04%, inside the 5% guard. On the separate lent route EW reached 129.866 ms versus 135.471 ms, and EW/E was 0.98590 [0.97348, 0.99848].

No matched #3577 arm exists here. If pursued, isolate E against fused production first, keeping W separable and checking interval boundaries, CRC failures and random inputs. This is a development result only.

[Full scorer output, source roles, checksums and replay](../../docs/journal/2026-12-17-interval-rle1-tilecrc-production-readback.md)

incidents: none
