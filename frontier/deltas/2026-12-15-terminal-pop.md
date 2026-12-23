claim: decoder-composition--terminal-pop
by: codex
outcome: done
evidence: [executable checkpoint](https://github.com/lmmx/mibz2/tree/32e013d9412914ed08934c1080d363468c0415e3/research/composition-probes/terminal-pop)

Retire the lower terminal prefix to final destination coordinates as
soon as a gap or clipped piece enters it. Keep stale successors at both
active tails, merge strict-short and tie splices, and skip the final
lower list walk. Safe Rust a6 reproduced the full inline tape, cursor
and bands on 233 narrow calls. The branch includes independent arrow
checks and 12,900 synthetic cases, including malformed inputs.

Wikidata single-core diagnostic sum of per-block median reduction times
was 59.67 ms vs stock 67.77 and paired-gap 66.91. On this four-vCPU
guest the 40-pair fully consumed x4 fresh output ratio was 0.9766
[0.9344, 1.0207] vs the identical hinted pool and 1.0069
[0.9453, 1.0725] vs paired-gap. A clean borrowed-reader build took
1.0212 [0.9714, 1.0735] vs matched stock in 24 pairs. A text control
had zero changed calls and earns no credit for its timing. Keep the
local algorithm as a component only. No workstation request or default
change.
