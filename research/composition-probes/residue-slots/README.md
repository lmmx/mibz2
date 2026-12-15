# Reserve the residue and cancel at a strip

**Stop both representations.** The four-byte version cut scatter time
14% against Slot8 and added 23% to move-to-front. Together they were
5% slower at the point estimate and 11% behind the maximal event
control. No public reader timing or workstation request.

## Construction

In [the previous rank trial](https://github.com/lmmx/mibz2/tree/7876bc7d4d6a8ab87cf90a2b098c6eb292cea078/research/composition-probes/retained-rank-events),
a per-letter ordinal removed the dependence on a mutable scatter
cursor. The front paid to classify widths twice. Eliminate conditional
counting altogether. Give every maximal run of width w a provisional
charge of w mod 32 and reserve the sum of those charges per letter.
This is exact on retained widths 1 through 16.

Let q be the charge before this run, and d the sum of charges already
cancelled for its letter. A retained run writes starting at q − d
relative to its bucket plus one if a previous strip of this letter
contained the marked row. Maintain only the byte offset of the base
minus 2d plus that one adjustment. The base can be negative when
represented alone. Wrapping addition recovers the exact valid index
before any slice is taken. A strip cancels only its own low five bits.
The per-letter counts at a 16-bit cut follow from the last event and
the corrected base. Corrections and the scatter use checked Rust.
The producer inherits the earlier guarded AVX2 kernel and its unsafe
load and spare-capacity obligations. Independent B5 is required for use.

The wide trial uses one word of 64 bits per event. The compact
alternative stores 8 bits of letter, 16 of provisional rank, 8 of width.
A width of 240 or above replaces the rank by a 20-bit full width with
tag 15. A strip can read the real end left by the last retained event.
A later thin run still needs only its ordinal and the base. A per-letter
total reaching 65,536 declines to the original decoder. Both forms
keep a 34-byte guard per letter, reject impossible bounds and use
the original compact symbols on refusal.

## Evidence

[Rule](PROTOCOL.md). Rust 1.99.1, native, one codegen unit, CPU 2 of
a Xeon Platinum 8573C VM. Sixteen shuffled paired rounds per form.
Times in ms are medians. Ratios are geometric means of paired joined
times with 95% t intervals on log ratios. Each row has its own same-binary
controls. No attempt to compare across runs by absolute time.

| Trial | Front | Scatter | Joined | / Slot8 | / #3488 | / #3461 |
|---|---:|---:|---:|---|---|---|
| [Wide](data/live.scores) | 61.59 | 43.33 | 105.57 | 1.058 [.903,1.239] | 1.082 [1.002,1.169] | 1.008 [.886,1.146] |
| [Packed](data/packed.scores) | 60.56 | 38.52 | 98.72 | 1.050 [.971,1.136] | 1.088 [1.008,1.174] | 1.109 [1.030,1.194] |

The narrow event halves event traffic. Compared with #3461 its scatter
ratio was 1.009 [.952,1.069] and its front ratio 1.184 [1.081,1.297].
It still does a per-run indexed counter update, and that extra work
buys no resolved saving in the next stage. Abandon this approach.
The wide test has broad intervals. Keep [wide](data/live.tsv) and
[packed](data/packed.tsv) intact, including their warmups.

The preliminary check [refused block 23](data/refusal/wide.log).
The allocation estimate had been used for the admission cap. A strip
charge consumes bucket space but no ordinary retained row. Deduct
strip charges in the existing exact count pass over ambiguous blocks.
Both resulting readers matched every strip, edge and raw byte on all
233 Wikidata Open blocks, 209,697,662 rows and 26,567,581 retained
positions, before timing.

The original [differential run](data/differential-first.txt) matched all
13,100 results per build and 8,891 CRC rechecks. Packed failed the
prior harness's separate minimum coverage assertion. It took 1,322
instead of more than 1,400 synthetic inputs. The 16-bit reservation guard
declines large queues. Keep that failure. [A supplementary check](seams.rs)
added 210 boundary cases, testing both sides of 65,536 and the primary
inside and outside a strip. It checked exact admission separately for
both forms and preserved every old case and assertion. [Results](data/seams.txt).

## Replay

Use cargo's rustc 1.99.1 and the commits in [stage.py](stage.py), plus
e9f255e4af2f7f17ead002e5950a1e179af57c16 for #3461. W is canonical
Wikidata SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.

~~~sh
d=$PWD/target/residue-replay
cd research/composition-probes/residue-slots
python3 -B stage.py "$d/wide"
python3 -B stage.py "$d/packed" --form packed
taskset -c 2 "$d/wide/probe" "$W" 16 688271 >"$d/wide.tsv"
taskset -c 2 "$d/packed/probe" "$W" 16 579817 >"$d/packed.tsv"
python3 -B stats.py "$d/wide.tsv" "$d/packed.tsv"
python3 -B check.py "$d/extra" --add-seams
# Reproduce the original packed coverage assertion as well
python3 -B check.py "$d/original"
~~~
