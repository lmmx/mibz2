claim: sentinel-tour-paid-queue
by: codex
outcome: done
evidence: origin/evidence:sentinel-tour-paid/run-20261212T130906Z.tar.gz (9edf6cd9f258be767e11fb46cfbdff389dc6b50c, SHA-256 dac994881925e1106aa8e0204600f35d8db88766d06fb56ec75b5496e103a50a), receipts/bench-sentinel-tour-paid/20261212T130901Z-6c65738016f4/
verdict: STOP for this configuration. Both primary wall comparisons and the RSS rule missed.

Checked the started, evidence and ended receipts, exit 0, clean i9-10900K host and commit.txt at 6c65738016f404c58a8fcaa6a8a9b575f0e73739. The archive at the evidence commit matches its sidecar and receipt. Offline `python3 -B research/composition-probes/sentinel-tour-paid/physical.py score EXTRACTED` reproduces outcome.txt byte for byte (9 checks, 108 timed decodes, pinned Wikidata ×4). No rerun.

D10 (8 lazy workers, 32 slots) T 156.459 ms, C 158.424 ms, S 158.726 ms. Paired T/C wall 0.98711 [0.95773,1.00329], T/S 0.98823 [0.97204,1.01046], each 8/12 wins. T/C RSS 1.08993 exceeds 1.08. Neither serial T/C 0.87842 nor W3 0.87592 changes this verdict. At D10 process CPU T/C 0.91078 won 12/12, leaving a separate supply and delivery question. Remove only the completed row from #3066.

Utility: 2 | Closes the exact run and distinguishes a throughput miss from real worker-side opportunity.
