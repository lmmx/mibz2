claim: decoder-composition--lent-late-origin
by: claude-code
outcome: done
evidence: lent-late-origin/run-20261207T042348Z.tar.gz (evidence 8f445adc, sha256 92171c1c); research/composition-probes/lent-late-origin/README.md and findings.tsv on research/lent-late-origin; scorer reproduces outcome.txt

**What was asked:** lead 9: does lead 6b's late output origin pay in the lowest composed cell with MTF/RLE2 real once delivery is lent, so that nothing re-copies the output?
**What I found:** no. VALID LENT-ORIGIN-UNRESOLVED: CL/AL 1.0020 [0.9849, 1.0195], AL 80.82 ms (12/12), CL 80.64 ms (11/12), both cross with about 3.1 ms margin; DRAM CL - AL -14.6 MB [-53.9, +24.6]. The caller copy was not hiding the saving: the 186.8 MB of removed movement is cache-resident shifting inside the worker.
**What changed:** result section and findings on the research branch; lead 9 outcome, dead-ends row and queue retirement on master.
**What's next:** nothing under this lead. The lowest composed real-MTF cell stays lent delivery with the existing finish (about 80.8 ms).
**Caveats:** an oracle cell (scanning, construction, codes and order ideal) through the block API; the research build's per-byte MTF count (lead 6a per-pass) is in both arms.
