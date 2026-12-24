# Does the reader inherit the new small-block problem?

**External change, 24 December.** After the reader comparison and registration,
[review 6495633106 of #3940](https://github.com/lmmx/mibz2/blob/3e28f5dbf0f0127ffd45c5b5cc27a22079e0b9ad/frontier/deltas/2026-12-24-front-ranks-small-blocks.md)
reported work paid twice on short blocks. The proposed producer moved from
c92ce3b1 through 9ffaf980 (same imported files) to 3e28f5db (different
`src/runs/ranks.rs`). The independent adverse case was bzip2 level 2,
1.145 on a fresh parallel output. The producer's owner is testing that
route. The following check is confined to our one-thread reader.

## Frozen before data

Do not change the original reader, add a third local repair or revisit a
frozen verdict. Test compatibility with two exact versions of the dependency.
No threshold tuning, layout selection, dispatch rule or workstation run.
No remeasurement of the old factorial or six-guard sweep.

* **B** and **P** are the original separate stock and lazy executables in
  [the disassembly record](results/machine.txt). **U** is that exact lazy
  source with the single upstream file replaced verbatim by the one at
  3e28f5dbf0f0127ffd45c5b5cc27a22079e0b9ad. Check the other constructor
  files are identical. Use the measured Cargo manifests to avoid bundling
  a package version bump with the new producer.
* Recompress the full, identical 209,700,196 decoded bytes once using
  Python libbzip2 at level 2 (**b2**). Test that adverse case, the standard
  Wikidata x1 (cost of the new space on a working path), and scale-16 text
  (the only guard that actually started a queue in P). Use no other timed
  inputs. Validate exact bytes in both layouts and compare the error
  transcript with stock. Audit queue exhaustion and bytes initialized by
  resize in separate instrumented builds. Measure no timings in those.
* One pinned CPU 4, unchanged reader probe including construction, every
  failed attempt, EOF and disposal. Fresh processes, release and JCC-32B.
  For each input and layout take 24 complete groups, each permutation of
  B P U once per six groups, followed within the group by its reverse.
  Alternate layout order. Every arm occupies every position equally often.
  No outlier deletion or extension. For each group sum the two observations
  of each arm, compare the sums. The original percentile bootstrap
  (10,000 draws, seed 2397) applies to the paired median. Report peak RSS,
  faults and absolute per-call differences. No substitution into any
  earlier scores.
* Predict P will exhaust queues on over half the b2 attempts and lose at
  least 5% against B. U should avoid that limit, gain on b2, and keep x1
  below B despite more clearing. Expect U text within 2% of B. The claim
  that the failure transfers needs actual exhaustion and P/B lower bound
  above one on b2. If either arm exhausts queues on over half of b2
  attempts, or shows a resolved loss there, withhold physical spending on
  that variant. Retain U for further consideration only if both b2 and x1
  have U/B upper bounds below one in both layouts, with no text lower
  bound above one or median peak rise above 10%. No second attempt. A
  favourable check does not qualify U for production. Its remaining
  guards, distinct prefix, independent review and target evidence would
  still be open.

## Why the question changed

A 200,000-row bound gives the old producer just 97 chunks of 2,048 bytes
before the reader has accumulated a longer buffer. A block may need one
partial chunk for each of 256 different byte values. The upstream change
adds exactly that much space and sizes the strip vector by the block
bound. In this reader the vector length on entry is the *last delivered
length*. Space retained in capacity is no substitute for initialized
length. The new version can therefore have to clear another 512 KiB at
every queued block, even after the first allocation. At the original 232
x1 attempts that is up to 116 MiB. The original x1 margin of 25.81 /
26.00 ms at 0.97 would buy those stores at about 4.7 GB/s, ignoring every
other change. A paired whole call must price them. Never import the
parallel producer's measured gain into this estimate.
