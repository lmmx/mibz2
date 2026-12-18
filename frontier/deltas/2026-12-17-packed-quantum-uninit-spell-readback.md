claim: decoder-composition--packed-quantum-uninit-spell
by: codex
outcome: done
evidence: [final bundle](https://github.com/lmmx/mibz2/blob/a76c65fcaacf4f7a8d77a70388e484c09392a19d/bench-packed-quantum-uninit-spell-i9/20261217T003320Z-dcdbfb27896b-batch-0001.tar.gz), [receipts](https://github.com/lmmx/mibz2/tree/b6b2afb35c1867e9339072cdc69f13255ffdf934/receipts/bench-packed-quantum-uninit-spell-i9/20261217T003320Z-dcdbfb27896b)
verdict: stop

## #3501 · RETIRE-COMPOSITION against post-#3577 production

On Wikidata ×4 (838,800,784 B), the three candidates all ruled out the registered 2% gain on the complete, fresh-vector `decode_parallel` call at ten unrestricted threads. All three lower interval bounds exceed 0.98. The stock source matches #3577 (`631ac4bf1da8`). There were 16 paired rounds per corpus and 320 successful samples.

| Arm | Median API ms | GB/s | Paired API / stock | Wall ms | CPU s | Median peak MiB |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Stock | 160.570 | 5.224 | 1 | 274.30 | 1.76495 | 904.69 |
| Uninitialised output | 161.251 | 5.202 | 1.00607 [0.99384, 1.01845] | 273.75 | 1.77595 | 904.69 |
| Plus ordered induction | 160.866 | 5.214 | 1.00249 [0.98685, 1.01837] | 274.75 | 1.77190 | 904.84 |
| Plus packed traversal and self-describing spelling | 160.922 | 5.212 | 1.00251 [0.98544, 1.01988] | 272.40 | 1.76760 | 905.47 |

The last step together measured 1.00003 [0.98261, 1.01776] against ordered induction. The grid cannot separate packed traversal from spelling. The packed arm's paired wall ratio was 0.99905 and CPU ratio 1.00296. The largest guard API increase was ordered induction on random at 1.02431 [0.98126, 1.06925]. No guard triggered a conflict, though that interval extends above 1.05.

The child requires four distinct executable hashes and an untimed exact ×4 check on each. The standalone staging patches the fused settlement entry, selecting uninitialised settlement for U and UO and packed settlement for PUSO. Eligibility and slot readiness can still select fallback paths. The archives contain no per-block activation counters. Retire this composition for this route. Neither the result nor the guard data justify porting the unsafe initialisation or packed machinery. Smaller effects and conditional path coverage remain unresolved.

[Full scorer output, source roles, checksums and replay](../../docs/journal/2026-12-17-packed-quantum-uninit-spell-readback.md)

incidents: none
