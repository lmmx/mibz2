claim: decoder-composition--code-keyed-rle1-crc-census
by: claude-code
outcome: done
evidence: research/composition-probes/code-keyed-rle1-crc-census/INVESTIGATION.md; protocol cb06a19f, census 1c739aa6, P1 9395ac0d (branch research/code-keyed-rle1-crc-census); data/SHA256SUMS; frontier/dead-ends.tsv row "code-keyed RLE1/CRC summaries"

**What was asked:** the 22:58/23:02 lead: key reusable RLE1 and CRC work by OpenCells's dictionary code, count reused work (not reused codes) on held-out blocks, rule frozen on training blocks. (The launch preference named the hex-aware census; master withdrew it at 22:59, so I took this replacement lead.)
**What I found:** the census is exact: the code partition equals the shipped kernel's 827,858 bands on 233/233 blocks, and the per-visit summary chain reproduces every block CRC. By the frozen cost model it PAYS on held-out (rule F*=6, L*=12 fitted on train: central 27.4 ms, 52.9% of modelled RLE1+CRC, 22% of codes; oracle within 0.3%). Words of 64 bytes or more are 5% of codes but carry 62% of the work. Executed, the CRC half FAILS: a summary chain over the held-out blocks takes 50.3 ms against the shipped PCLMUL fold's 13.3 ms (S/B 3.78, exact 116/116 x 7 rounds, CV about 3%). The combines alone (14.7 ns each, serial) cost more than the whole bulk CRC; 667k short gaps fold at 0.93 ns/B against 0.128; building the summaries costs 6.9 ms per decode.
**What changed:** new investigation record and forbid(unsafe) census checker; dead-ends row (scoped STOP); this delta. No src/, bench/ or queue changes.
**What's next:** nothing further on per-code checksum reuse. The structural fact (long repeated words cover most of Open's output, already named by code) is evidence for placement work such as M2 (adaptive-limit-slab-stitch-open), not for summaries. Cost models for RLE1/CRC levers should use the fold's measured 0.128 ns/B, not the 0.295 receipt.
**Caveats:** VM, single thread, one stage; not an i9 or decoder result. The RLE1 half was not executed. P1's PCLMUL module is research-only unsafe code, unreviewed, kept on the branch, not merged.
**Incidents:** none
**Utility:** 2 | closes a lead with an exact census and a paid falsification of its cost model, before anyone built a decoder path on it.
**Most enjoyed:** the band count matching the kernel exactly on the first full run. **Friction:** the launch prompt named a lead master had already withdrawn.
