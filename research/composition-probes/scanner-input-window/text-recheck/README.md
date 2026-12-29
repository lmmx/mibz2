# Text at two threads, measured once more

Claim: `scanner-adaptive-seam-composed`. The code is unchanged.

`bench-scanner-input-window-i9` returned STOP on 25 December 2026 because of one cell: text at two
threads, 1.096 [1.013, 1.186]. Wikidata was faster beyond noise in 14 of 16 cells and slower in
none. That STOP stays as recorded. PERFORMANCE-POLICY section 2 allows a flagged primary loss, and
`text` is a primary corpus, one re-run: "if it shows again, it stands". This is that re-run.

## Why 16 rounds could not settle it

The decodes fall into two groups with the same CPU time: about 16.5 ms, and about 20.5 ms. The late
group held 11 of 16 rounds with the change and 5 of 16 without. At two threads the benchmark confines
the decoder to two CPUs, where two workers, the scanner, the feeder and the reader share them. A
4 ms gap is one scheduler tick at 250 Hz. That is an inference: the i9 record holds no scheduler
trace, and its tick rate was not read.

On a 4-CPU VM (250 Hz) the late decodes appear in both builds when they are confined to two CPUs. Over
2,500 rounds in rotated order:

| build | wall against master | late |
|---|---|---|
| a second copy of master | 0.998 [0.993, 1.003] | 542 of 2,500 |
| the change | 1.008 [1.002, 1.013] | 614 of 2,500 |
| master | 1 | 586 of 2,500 |

So the VM shows a cost near 1%, not near 10%. It does not show what the i9 does.

## Registration (frozen before its data)

`bench-scanner-input-window-text-i9`: the first run's pair, build, file, placement (`--spread`), 1 s
settle and 100 ms spin, at two threads only. 640 paired rounds in eight batches, about 35 minutes with their settling. At the
first run's spread (0.15 on the logarithm of a round's ratio) the 95% interval is about ±1.2%.

`score.py` puts this cell in place of the first run's and keeps that run's other 23 Wikidata and text
cells (`first-run.json`). `bench/primary_tradeoff.py`, the policy's own definition, judges them together.

- **CLEARED:** no primary loss beyond noise, or one inside the delegated envelope. With these Wikidata
  gains, that is a loss of at most about 1.8%.
- **STANDS:** a larger loss. #4025 then merges only if the owner accepts that loss, or after a repair.
- **UNRESOLVED:** the interval's half-width is over 1.5%. It goes to the owner as it is. There is no third
  run.
- **INVALID:** a missing, repeated, failed or unregistered run, or hashes that disagree.

The late share is printed and decides nothing.

CLEARED does not turn the STOP into an ADMIT. It answers the policy's question about the flagged loss, and
the merge is then judged under sections 1 and 2 with both runs reported.

**Prediction:** 1.01 (1.00 to 1.03), with late decodes in both builds.
