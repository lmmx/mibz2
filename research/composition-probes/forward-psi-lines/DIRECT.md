# Direct target-tile exits fail before construction

**STOP.** Protocol e14c74a02 and scorer 134ada410, preserved as written. [Matched calls](results/historical.tsv) · [all block rows](results/historical-blocks.tsv) · [group counts](results/counts.tsv) · [price](results/price.txt) · [method](METHOD.md).

There are 56 eligible blocks on journal text, 107 on e and 112 on pattern. All measured calls return the full lbzip2 bytes. The two historical implementations are a means of pricing the operands, with their original costs preserved. Five fresh paired serial processes, CPU 0, rustc 1.99.1, Xeon 8573C VM. C includes construction, E includes the walk and join. Units are component medians in ms of CPU across the matched rows in one stream. Ratios use paired log-t intervals and include the original historical column reconstruction.

| Input | Stock C / E | #195 from Runs C / E | Paired E ratio [95%] | Paired joint ratio [95%] |
|---|---:|---:|---:|---:|
| text | 68.12 / 175.73 | 389.72 / 175.21 | 1.073 [0.864, 1.333] | 2.399 [2.174, 2.649] |
| Wikipedia e | 114.43 / 357.89 | 649.15 / 321.04 | 0.921 [0.696, 1.217] | 2.041 [1.652, 2.522] |
| pattern | 34.56 / 283.59 | 41.10 / 256.90 | 0.924 [0.741, 1.153] | 0.958 [0.763, 1.203] |

The timing sensitivity is conditional on two changes. Replace the prior builder by one working from whole records. Remove the separate exceptions and per-step branch. With the direct builder target but **without** the 12% walk discount, the joint estimates 1.212 and 1.159 both miss. With the discount, the projected values 1.126 and 1.077 clear the timing hurdle. Text has 59.32 ms left of the 90 ms pressure sensitivity. The constructor would still have to beat 89.66 ms on text to break even locally, or 64.16 ms for 5% off the serial call. Its target is 120.34 ms, so the pressure assumption matters.

| Input | Maximum physical span in two-byte slots | Peak lines including exits | Charged bytes | Link saving |
|---|---:|---:|---:|---:|
| text | 64,032 | 31,627 | 2,349,526 | 32.83% |
| e | **66,016** | 31,692 | 2,354,192 | 34.19% |
| pattern | 54,496 | 30,673 | 2,286,562 | 36.23% |

The direct exit reservation fails on three of the real e blocks. The triples (rows, records, primary) are (896338, 266071, 137822), (891997, 229805, 611474) and (893181, 285027, 276616). They require 65,568, 66,016 and 65,600 positions. The largest excess is 480 positions, or 15 complete lines. A 16-bit offset can name exactly 65,536 positions. Deferring those blocks to stock would retain the ordinary table through other calls. That retention was absent from the projection, and the span requirement is hard. No implementation of the local per-anchor layout, no change of tile size, no repeat of the timing experiment and no held access.
