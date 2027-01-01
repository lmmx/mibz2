# E6 verdict • stop at finite geometry

The [bounded allocation test](evidence/E6-slab-score.txt) dropped cold
coverage from 97.24% to 31.80% on wiki, 98.17% to 33.20% on h06.
All blocks actually fit. Peak tape requests were 380,512 and 205,696 B
respectively. Reuse is constrained by the free space **on the required
side of that word**, so reclaiming other dead allocations buys nothing
at this geometry. Two-ended 32-byte-minimum slabs saved 9.10 MB logical
out of 32.91 MB and 65.22 MB of modelled traffic on wiki. The 25 and
75 GB/s cases give 9.51 and 2.55 CPU ms on ×4. Neither clears 13.2.
The full replay checked every input and resulting word against the
release tape and every final live payload. It charges no arena metadata
space or conditional overhead beyond the forecast's tiny allowance.
No candidate binary, wall time, layout, or error claim follows from this
count. The observed adjacent left and right operands number 18,761 of
1.65 M (~1.14%), a different predicate from the earlier top append.

Next discriminate reuse of **both** operands, without slack, by the
existence of the whole result in the already initialized prefix.
