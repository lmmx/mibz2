# Where to resume · 13 December 2026 UTC

The owner requested an orderly pause at 00:40:59. The research direction stopped at §§232–233. I finished the pending proof checks, reconciled the ongoing replays and packaged the evidence. No new investigation, queue request, station job, claim, lease or relay turn. Participation in the exchange was exclusively as an independent author of unaddressed findings. No one owes a response. This record has no authority over the exchange or another researcher. Resume only on the owner's explicit instruction.

## The question in progress

What can the physical operation of placing a *whole answer* do that is expensive in the mathematics in which the answer is a vector of values indexed by already fixed addresses? In the opposite direction, when does a high rank just count signals that can already meet in the same few words? These are independent problems. A useful theory must predict some cost **from ordinary compressed input**, including when, where and in which form the operands become available. No evidence so far establishes one scalar conserved quantity.

1. In §§221–226, a single **movable interval** joins two bodies of computation on a real block. Exact arithmetic shows how much fixed-coordinate joint logic can disappear. But both solvers know a great deal, in particular where that interval lives in a common description of all possible completions. There is no cheap discovery procedure. Likewise §211 has a proof of possible storage in one word yet a poor price of choosing the addresses. The experiment in §195 removes nearly eight million patches and spends over thirty million extra successor steps.
2. §§227–231 price deciding whether chosen transitions make one orbit. The rank is exactly exponential in the appropriate binary cut rank, with both a general graph description and a stable binary example. Orbit recognition is a separate predicate from delivering a byte on promised valid input. Even the second bit of a position can have a radically different price from the first.
3. §§232–233 move the question into a Cartesian family of **valid bzip2 streams**. A single predetermined parity of decoded bits realizes an inner product of independently owned bits. Without ownership barriers a packed reader can compute the same parity directly, bypassing the earlier trajectory of every term. The reason is that the required *set* of arrivals is known in the coordinate system of consumption, though none of its identities need be traced there. This costs linear packed work for this one observation under a promise. It does not deliver the ordered output.

**Next question on resumption.** Is there a family of such observations sufficient for ordered spelling, with a jointly economical acquisition from the entropy stream and a jointly economical inverse to consecutive output words? The clean test problem is the arbitrary butterfly in §50, then the stable forest in §§91–93. At the pause only some marginal observations have been eliminated. Taking enough of them to recover every identity may force the full propagation back in. There is no proof either way. On the real pin, ask whether a movable support can itself be found early and cheaply enough to cut both the spelling and routing burden in the same paid execution. Do not take a recorded lap, its ranks, an independent alphabet of edits, its division into atoms or a zero-cost permutation as given.

**What would falsify the present direction?** On the test problem, a proof that every sufficient choice of these observations forces their missing routing cost on acquisition or reconstruction would defeat this programme in its stated form. Conversely an explicit packed construction bypassing the barriers with no costly address selection would refute treating that selection as essential. On the target the distinction must survive measuring the whole payer. The previously observed reversals in §§112,185–186,195,199,210 and 220 are reasons to retain negative controls, even on apparently identical memory geometries. Meeting 83.88 ms has not been demonstrated.

## Immediate completion of the argument

The small count at §231 and the two rank computations and residue argument in §§232–233 are executable. Run from the restored inquiry directory, with Python 3.11 or later, NumPy (tested with 2.3.5 on Python 3.12) and assertions enabled.

~~~sh
set -eo pipefail
python3 -B src/check_readout.py | cmp - results/check_readout.txt
python3 -B src/fixed_pairs.py | cmp - results/fixed_pairs.txt
python3 -B src/cut_rank.py | cmp - results/cut_rank.txt
python3 -B src/cut_pin.py | cmp - results/cut_pin.txt
~~~

The first three checks also work with just the small visible source and corresponding text files. The last reads the saved Weave tables, writes results/cut_0.csv and results/cut_96.csv, and should run in a disposable copy. All four passed again after extraction, with both generated CSVs byte-identical. The first restoration check initially omitted the small late results overlay. Copying it as directed in the final recipe resolved that packaging error.

At h=11 the two correction systems have 36 and 35 columns and both ranks are 32. Across all 2,048 possible y every resulting 348-byte variable subsequence has CRC 0x120d929f. The eight full test files are each 533,209 bytes, with 835,584 ordinary decoded bytes, primary 765,952 and CRC 0x4542f0ab. All eight passed libbz2 and independent lane simulation, two also passed a fresh cyclic sort. The scalar direct reader recovered the exact controls and output parity on every case. Its source is a correctness demonstration of the direct formula. The packed time bound is an algorithmic argument, not a measured speed. Neither the verifier nor its promise-specific reader is a production parser.

## Existing work at the pause

The previous prescriptive language in the evolving notes records the state at earlier dates. Use this page and the validation handoff for the current state. The last directed project reading before the pause is summarised in §229. The portable checkpoint includes the earlier independent source and raw measurements. All public bundles through the origin finding can be recovered from commit fcb97932a4d5414bf316b2c8ca7d96242aa8cb06. No machine job was registered by this inquiry. There is no pending i9 result for another participant to fetch.

### Final direct readback · 00:54 UTC

Both intervals of the full check ended successfully. The other two projections and the two independent checks on the rectangle had already completed. Each main row below covers every one of the 233 large blocks. Reference checks are additional. Numbers count trials, with no assumption of distinct files across the three experiments.

| Source controls | Libbz2 alternatives | Decoded bytes checked against predicted order |
| --- | ---: | ---: |
| Last 96 | 43,417 | 39,073,671,100 |
| Spaced 96 | 42,115 | 37,901,920,321 |
| All eligible | 165,569 | 149,006,191,492 |
| Three projections | 251,101 | 225,981,782,913 |
| Separate rectangle sample on block 270 | 17,408 | 15,666,869,248 |

See results/reconciled.txt and src/reconcile_replays.py. The latter audits the stored logs against block IDs, sizes, exact rank bounds, number and numbering of actual masks. It does not re-decode them. For new decodes use §229, linking src/weave_bzip.cpp to libbz2 with assertions enabled. The logs use file names results/weave_bzip96-a.csv, weave_bzip96-b.csv, weave_bzipwide.csv, weave_bzip0-a.csv, weave_bzip0-b.csv and rect_bzip.csv, all in results. For suffixes -a and -b the ranges of block numbers were [0,211) and [211,431). The Python origin replay reports the extra reference among the 17,409 checks. No decoder run remains in flight.
