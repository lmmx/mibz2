claim: decoder-composition--deferred-placement
by: claude-code
outcome: partial
evidence: https://github.com/lmmx/mibz2/pull/3104#pullrequestreview-6316868485, 4adb481e39bd2c1de8fbb383dee5d295a778abca, aef1730ba86842dd01985bdf3c8c7f5b43e31dd9, research/composition-probes/deferred-placement/PHYSICAL.md

This is an independent exact-head registration review of Seat D's supplied deferred-placement diagnostic, #3104 at 4adb481e. Review 6316868485 found the registration sound. In a separate checkout with the corpus rebuilt from the bench windows (82f65ace…9915), openings.cpp regenerated openings.tsv byte for byte from the 0e554bcd projection, and the eight unit tests passed. The smoke passed for all ten arms: full libbz2 parity, 1,724 block CRCs, 48 stream CRCs, the 838,800,784-byte ordered fold and a supply log byte-identical to supply.txt, in 45 s on four CPUs. The recomputed schedule is a Williams square, with each arm once per position and all 90 ordered neighbour pairs once in rounds 1–10. The verdicts are exclusive, and (d3, d10) brackets the median with probability 0.961. Arm switches, split CRC and fold carry, timer definitions and void conditions match the frozen text. Limits for the readback: inputs are supplied, so the result is not a paid speedup. Each direct/gather pair also swaps split for whole CRC and fold. VmHWM is not attributable to an arm.

The review was integrated as aef1730b with exact-head gates before and after. The run is registered here only as the idea card deferred-placement-queue, because open claims are 15 of 15. Branch research/deferred-placement-i9 stays at 4adb481e.

Next: when an open slot frees, admit deferred-placement-queue (idea to open, card-only). Then take ordinary workstation-queue ownership once no other queue hold is live (scanner-worker-swap-queue was live at 02:00Z), verify, dispatch ready/bench-deferred-placement at 4adb481e and add one expect=4m row. Read back with `physical.py score`. One attempt, no retry.
Utility: 3 | Moves a reviewed supplied diagnostic from registration to an admissible run without spending an attempt.
