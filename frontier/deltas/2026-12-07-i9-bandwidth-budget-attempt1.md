claim: decoder-composition--i9-bandwidth-budget
by: claude-code
outcome: partial
evidence: origin/evidence bb11160d i9-bandwidth-budget/run-20261207T015651Z.tar.gz (sha256 d4fe8f236eb6fe1f5775b26d3c008179b407e6426769f27deef78050907d4a3e, receipt and sidecar match; report.txt reproduced byte-for-byte by the frozen scorer); research/composition-probes/i9-bandwidth-budget/findings.tsv; README.md "Attempt 1" and "Amendment 1"

**What was asked:** the i9's sustainable bandwidth by access kind, to turn decoder-composition lead 7's estimated 1.8–2.9 GB byte budget for 83.88 ms into a measured one.
**What I found:** writing output is the dominant cost of the budget. At 10 threads, ordinary stores sustain 16.1 GB/s of logical output against 37.7 GB/s for non-temporal stores (paired ratio 2.341 [2.336, 2.345]), so writing the 838.8 MB output once costs 52.1 ms with ordinary stores, 62% of 83.88 ms, against 22.3 ms with non-temporal stores; copying it costs 51.7 ms even with glibc memcpy. Random 64-byte lines reach 22.9 GB/s at 10 threads with 32 chains. The read row is void: my probe's pure read kernel was hoisted out of its pass loop by GCC (confirmed in the shipped binary), so Q1 and Q3 have no reading from this attempt.
**What changed:** findings.tsv and the attempt record; the read kernel repaired with a per-pass compiler barrier; the scorer now rejects any cell above 50 GB/s (above the 42.7 GB/s DRAM peak), which re-scores attempt 1 as INVALID. Both frozen before attempt 2.
**What's next:** attempt 2 of the same recipe at the repaired pin for Q1 and Q3 only, then the budget in the decoder-composition brief. The output-store finding opens a delivery question for a separate investigation: whether the decoder's final output writes can avoid write-allocate.
**Caveats:** logical bytes, not IMC counters; a machine calibration, not a decoder result. The defect was visible in my VM dry run (700 GB/s) and I misattributed it to the VM's large L3.
