# Parallel widths from the delimiters already in the block

The PDEP mask for one run of k bits consists of k consecutive ones.
For a group of literals, put consecutive masks at increasing byte
offsets. A terminal one is already present at each literal, so PDEP
of the nonzero bitmap into that mask recovers the widths in parallel.
The rank bytes are the PEXT of the untransformed symbols with byte
masks derived from the same delimiter pattern.

First executable screen. Use Rust 1.99.1 on x86-64 with BMI2, AVX2,
BMI1, LZCNT and POPCNT. From here, with W the verified Wikidata file
and master plus branches physical-invention and research/retained-rank-events
fetched, choose an empty output directory.

```sh
d=$(mktemp -d)
for x in "given 16 95381" "word32 24 311229" "ahead 24 849321"
do
    set -- $x
    python3 -B stage.py "$d/$1" micro "$1"
    taskset -c 2 "$d/$1/probe" "$W" "$2" "$3" >"$d/$1.log"
done
python3 stats.py "$d"/*.log
```

Given supplies dense literal ranks and widths. It charges the exact
MTF state transition and downstream scatter. Both word and plane are
oracles only, respectively interleaved words and separate arrays.
Stock is the production compact decoder and Slot8. Gap is #3461.
All runs measure through the first pass, with reused scratch, and
verify the induced edges and raw output before timing. This excludes
entropy and the rest of decoding from all stage measurements.

## Charged producers

Word32 groups by ending delimiter. In the first slot of each nonempty
group the preceding rank and the carry crossing the group boundary are
recovered explicitly. Its hot loop spills both masks and multiple
cursors on this compiler. Ahead groups by starting delimiter. The
following group's first set bit, possibly the implicit EOB, determines
where the final width ends. All earlier widths fit in bytes. Clip to
the next delimiter, shift off bits before the first literal and deposit.
The low bytes of eight widths and eight extracted ranks interleave and
widen in one vector. Patch just two high bytes in the last occupied
lane. Even this patch has a valid address when there are no literals
in a group. The access then touches only the speculative suffix.
One running integer, the cumulative number of literals, gives the
output address. There is no cross-group bit carry or dependence on
the MTF state. The native loop uses PEXT, PDEP, VPUNPCKLBW and
VPMOVZXWD and no stack traffic. In both designs normal MTF replaces
the rank byte, simultaneously summing all widths. The normal symbol,
feature, size and injectivity guards of gap apply.

Fused removes even the writeback of the transformed rank and the
subsequent read. A separate vectorizable sum of widths marks one
256-event chunk. Locate the event containing the primary only there.
Stop the first section of the scatter after that event, when the
first byte of the MTF stack is the marked byte. The retained count
less the remaining distance back to the primary is the mark for a
thin run. A thick primary uses the original split logic. Continue
the next section with the very same stack.

```sh
python3 -B stage.py "$d/fused" micro fused
taskset -c 2 "$d/fused/probe" "$W" 24 123344 >"$d/fused.log"
python3 stats.py evidence/*.log
for v in ahead word32 fused
do
    python3 -B apply.py "$d/t-$v" check "$v"
done
```

## Measurements and verdict

One shuffled warmup, then 16 rounds for supplied inputs and 24 for
each charged screen.
The columns are round, arm, front ns, first-pass ns and their sum.
Linux KVM, Intel Xeon Platinum 8573C, CPU 2. Stock and gap run in the
same binary as each reported arm. The host was variable. Keep all
rounds and compare within each screen, with paired log-t 95% intervals.

|Screen and arm|Front ms|Scatter ms|Combined vs stock|Combined vs gap|
|---|---:|---:|---:|---:|
|given, word (oracle)|33.844|41.061|0.7347 [0.6695,0.8062]|0.8280 [0.7274,0.9425]|
|word32|61.971|47.018|0.9973 [0.8712,1.1415]|1.1785 [1.0473,1.3262]|
|ahead|72.600|53.608|0.9517 [0.7634,1.1865]|0.9845 [0.8247,1.1752]|
|fused screen, ahead|51.320|43.468|0.8920 [0.8311,0.9574]|1.0074 [0.9432,1.0759]|
|fused screen, fused|17.575|83.240|0.9368 [0.8987,0.9765]|1.0579 [0.9994,1.1199]|

**Stop.** The charged result needs a 5% saving over stock and a
favourable point estimate against gap in the same comparison. The
first lookahead screen missed the first test, its repeat the second.
Fusing MTF with scatter puts the rank dependency inside the stores,
raising that stage to 1.9882 [1.8722,2.1114] of gap. No paid whole
timing, release or workstation request. The width extractor is a
working way to supply dense ranks and widths to another consumer
when its job needs to be independent of MTF.

## Exactness and scope

All screens matched 755,021 strips, 26,567,581 edges and 209,697,662
raw bytes on 233 Open blocks. The charged producers matched gap
event for event. The fused consumer received exactly the original
rank and width pairs. In each decoder build a scalar check generated
523,076 cases (4,769,610 reference events), including every string
of ten ternary symbols at each of eight alignments, plus long
and invalid runs. The owned route compared with shipped code on
13,100 synthetic blocks including malformed input and boundary marks,
8,891 with successful CRC rechecks. 7,855 accepted cases totaling
311,014,305 raw rows also had direct inverse byte comparisons.

The checked feature dispatch and padding of production's compact
bitmap constructor stay in place. New unchecked reads use initialized
words and the final two zero words, plus complete eight-byte input
groups. A maximum of one opening and one event per symbol and eight
trailing speculative lanes are reserved before using the raw output
pointer. Each accepted input publishes only initialized events. A
decline uses unchanged compressed symbols. This is a private x86-64
overlay and needs full B5 before any production port. The scalar
and differential evidence is only part of that obligation.
