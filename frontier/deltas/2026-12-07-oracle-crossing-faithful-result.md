claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-faithful/run-20261207T063427Z.tar.gz (sha256 0798f4bf…5d98b, pin 4203df92, 7 December 06:34Z; Test and Miri passed on the pin before the ready tag); research/composition-probes/oracle-crossing-composition/faithful/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** lead 10: how much time is left to restore codes and order, construction and scanning once the lending cell with MTF/RLE2 real stops paying the ideal-mtf build's per-byte record count, which production never makes?
**What I found:** VALID, COUNT-INFLATES. Without the count the cell runs at 78.39 ms, 12 of 12 rounds between 75.0 and 80.5 ms, margin 5.49 ms, against 82.28 ms with it (SCa0nL/SCa0L 0.957 [0.943, 0.971], 3.89 ms saved; DRAM unchanged within ±0.09 GB). Faithful real MTF/RLE2 costs 16.20 ms over supplied records under lending (SCa0nL/SCMa0L 1.255 [1.219, 1.292]); SCMa0L replicated at 62.19 ms.
**What changed:** findings.tsv and this delta.
**What's next:** the budget for putting back real codes and order (lead 8), construction and scanning is about 5.5 ms in this cell, not 3 ms; lead 8's escapes are measured against it.
**Caveats:** the control ran 1.5 ms slower than in the lend and lead 9 runs (82.28 against 80.81 and 80.82 ms, same root crate apart from the default-on switch), so the paired ratio is firmer than the absolute floor; the count saved 3.89 ms here against 2.51 ms in 6a's copying cell. Oracle screen with scanning, construction and codes and order ideal; delivery through the block API, not a Read result.
