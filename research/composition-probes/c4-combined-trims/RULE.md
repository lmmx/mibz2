# Rule, written before the combined build was counted or timed

**Question.** Is the trims plus drain compaction, on 0.5.43, worth one i9 run?

**What an i9 run can resolve.** `bench-v0541-c4-i9` used 128 paired rounds in each of two layouts. On
Wikidata x4 its pooled 95% interval was 0.9718 to 0.9774, a half-width of 0.28%. That is a standard error
of about 0.13%, so the same plan detects a true saving of 0.38% in about four runs of five.

**Price.** Cachegrind, two threads, 256 KiB 4-way last level as on the i9, windows w00 and w05.
Cycles saved = 0.30 x instructions + 18 x conditional mispredictions + 30 x level-2 read and write
misses. Low: 0.25, 15 and 10. High: 0.35, 20 and 45. The base is the i9's 1,002 core-ms for x4 at 5.05 GHz,
scaled by decoded bytes.

**Decision.** Register an i9 run if the combined central price is at least 0.4% of core time on both
windows and the low price is above zero on both. Otherwise keep the combination on record and do not
queue it. VM timings are reported. They decide only if they show the combination slower than the base
beyond noise on x4 in either layout at four threads, which stops it.
