# Retained ranks across the decoder

20 December 2026 · [probe, rules and raw results](../../research/composition-probes/rank-gap-streams/README.md)

## Starting point

The i9-10900K completed Wikidata ×4 (838,800,784 bytes) in **101.13 ms**
with the worker kernels and parallel fused route (#3772, 8.29 GB/s).
Reaching 10 GB/s requires 83.88 ms. For the first comparison I use the
exact source of #3780, which adds #3778's split MTF and flat queues.
Its 95.79 ms default estimate is conditional. I charge each change against
that combination and keep the measured stack anchor separate.

The corrected W3 scatter cost (#3768) is **1.94 ns per eliminated row**
(2.22 streaming) for a budget of 1.12–1.68. The 1.6–1.8 row mean span
makes a producer of longer independent spans worth examining.
Two-step oracle selection has a non-local obstruction. No local predicate
will be credited with the oracle count.

The pinned Lean 4.37.1 cache and build succeeded. An axiom audit found no
dependency on `sorryAx` in the 1,023 declarations of the starting library.
The local corpus reconstructed from the pinned windows matches the
cost-map SHA-256. All local elapsed times below are screening data.

## 1. Split MTF → retained gaps → induction

In the split decoder the MTF loop already knows each thick strip's start
and how many thin rows of its byte came before it. Finalisation adds back
the thick prefix of that byte. Pass 1 adds the full byte base and builds
an index permutation. Induction gathers the absolute endpoints and
subtracts them again.

Instead keep the thin rank. In stable byte order, a strip at retained
rank `t` starts at full coordinate `t + h`, where `h` is the width of
all previous strips. Its preceding strip ended at `prev + h`. Their
gap has width `t - prev`. A scatter of (rank, node) pairs during
domain construction therefore suffices for a sequential image pass.
The same proof covers the last gap. The primary row has to become a
singleton *before* taking these ranks.

Closest control is the ordered narrow builder (#3501), which still pays
for absolute positions and the image permutation. Here the raw split
producer supplies the image prefix. This changes neither which rows
survive nor which words travel the tour. The comparison charges everything
from the end of the MTF loop through downstream consumption, including
layout effects on elimination.
