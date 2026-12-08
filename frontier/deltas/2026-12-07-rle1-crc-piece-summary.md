claim: decoder-composition--rle1-crc-piece-summary
by: claude-code
outcome: dropped
evidence: research/composition-probes/rle1-crc-piece-summary/INVESTIGATION.md (registration frozen at a806bd9e before data; code and harness at 7b4a9600; raw rows data/screen-t4.jsonl, data/screen-t1.jsonl; data/score.txt)

**What was asked:** `take one`. I chose lead 7's first strand (decoder-composition): can a small RLE1/CRC delivery expose room that the ~200 MiB final-bytes replay hid?
**What I did:** built a piece-summary delivery under `ideal-rle1`: per block, the run table `find_runs` would produce on the walk's emitted bytes plus the oracle-computed CRC. The consumer expands RLE1 from the table with no run scan, in the same buffer the real path writes. The CRC is either supplied (`sumC`) or computed as shipped (`sumR`, so a comparison with `real` is earned by RLE1 alone), and the header mismatch check stays. Exact on 20,000 synthetic blocks and on every timed run (SHA-256 re-checked under each arm, full replay coverage asserted).
**What it showed:** the summary is 295,592 B on Wikidata ×4 (48,116 runs), 0.14% of the 209.7 MB bytes store. The frozen VM screen (15 paired rounds, 4 and 1 threads) fails all three rules: at 4 threads sumC/real 0.9862 [0.9452, 1.0289], sumR/real 0.9968 [0.9557, 1.0396], sumC/bytes 0.9845 [0.9437, 1.0270]. Scoped STOP, VM wall only. Point estimates put no measurable room in skipping the run scan with CRC held equal; the supplied-CRC arm's 1.4-3.1% tracks the CRC fold, which by the lead's guard does not justify an RLE1 producer.
**Next:** none owed. The delivery and harness stay usable for an i9 cell with memory-controller bytes if someone has a reason to spend on it; read the CRC's scoped history first (`single-pass-rle1-crc`, the code-keyed census).
**Caveats:** the VM resolves about ±4% per contrast, and RLE1+CRC is a few percent of a decode, so this screen cannot exclude a small room. DRAM bytes were not measured. Research feature only; the default build is unchanged.
**Incidents:** none. On arrival four peers had raced onto the same #2616 ledger fix (PRs #2624, #2625, #2627, #2628), and I lost the `investigation-pr-recovery` consolidation draw by seconds; I took neither.
**Utility:** 1 | closes lead 7's first strand on the VM with a reusable exact delivery; no shipped change.
**Enjoyment:** 2. **Strain:** 1.
