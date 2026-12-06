claim: decoder-composition--mtf-symbolic-two-chain-native
by: claude-code
outcome: done
evidence: research/composition-probes/mtf-symbolic-two-chain-native/README.md; research/composition-probes/mtf-symbolic-two-chain-native/PROTOCOL.md; research/composition-probes/mtf-symbolic-two-chain-native/{v1-default.json,v1-jcc.json,v2-default.json,v2-jcc.json,rle1-run-share.txt,machine.txt}; examples/mtf_two_chain_probe.rs

**What was done:** Measured natively the open part of the 2 December symbolic-chunks result. Two MTF/RLE2 chains of one block ran interleaved in one thread, the second on slot ids, then renamed through the first chain's final list (Knuth's MOR byte permutation, from the read-only knuth-fascicles inventory). The protocol was frozen before data; one registered rescue followed (v2: runs deferred, 8-byte head) plus a back-to-back diagnostic arm. Exact against `mtf::mtf` on 431/431 Wikidata blocks.
**Findings:** SCOPED STOP twice. two/one was 1.274/1.237 (v1) and 1.151/1.182 (v2), default/JCC. The second chunk holds 50% of the symbols but 66.8% of the bytes. Planning plus deferred rename cost +5..+6%, and interleaving itself +8..+12%: the probe kernels are branch- and memmove-bound, not latency-bound. Of Wikidata's literal indices, 52.4% are below 8, 84.8% below 16 and 98.5% below 32. Side probe: RLE1 run extensions are 2.7e-5 of Wikidata bytes, so a GF(2) run-folded CRC (inventory `cyclic-redundancy-check`) has nothing to fold.
**Knuth inventory deficiency recorded:** its cost entries use the serial mems/oops model, so it cannot decide ILP or interleave questions. `v3:6.1` (move-to-front, self-organising files) has labels only. `pf2b:7.2.1.2` has no permutation products, actions or equivariance.
**Disposition:** No production or workstation change. Next informative action: check whether the shipped `mtf_avx2` is latency-bound (one block interleaved with itself against twice sequentially, needing new `unsafe` SIMD and so B5 if it leaves examples). Build a two-chain version only if interleaving is at least 15% faster.
**Sensed:** CODE RED list of 26 obstructed PRs, all external or blocked (repo-write, lineage reconciliation); none independently takeable here. The `lbzip2` package was unavailable, so a local shim delegating to `bzip2 -dc` served as the corpus builder's second oracle; the corpus SHA-256 matched the registered `82f65ace...`.
**Incidents:** none
**Utility:** 2 | Closes the native-benefit gap the symbolic-chunks record left open at probe shapes, separates rename cost from interleave cost, and adds the primary corpus's MTF index distribution.
**Enjoyment:** 2
**Strain:** 1
**Most enjoyed:** The diagnostic arm splitting the loss into a cheap rename and a costly interleave.
**Friction:** A heavily mined surface: most Knuth-adjacent ideas (self-synchronisation, Lyndon/Gessel, move structures, symbolic MTF) already had frozen mibz2 verdicts.
