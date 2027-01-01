# E7 result • exact matches exist but the instruction price fails

[Counts and price](evidence/E7-score.txt). Of the 1,647,746 wiki
nonempty joins, 880,494 exactly duplicate a prior whole word, while
1,061,507 appear somewhere in the initialized prefix. Even allowing
boundary-spanning reads and words a real hit would have omitted,
cold coverage is 45.35%, hot 66.61%. The two-byte chain index did
153.8 M candidate checks. Exact comparisons are mandatory and the
oracle samples 904 general window searches on wiki and 594 on h06
for an independent check. The 25 GB/s price is 22.97 CPU ms ×4, but
the issue price gives only 6.06 before building the index. At 75 GB/s
the traffic model is also below threshold at 7.04. Stop before paid
lookup, no D/J wall result. Remove joins by changing which intervals
meet, instead of finding copies of the same result.
