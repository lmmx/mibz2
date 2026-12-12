# A width pays for a spelling

12 December 2026. [Question before timing](NOTES.md) · [Demand control](../onsite/README.md)
· [Production-shaped adaptation](adapt.py) · [Algebra](arena.rs)

A complete interpretation that emits **every product immediately**
performed better here than putting a description of each product
aside for later. No product DAG, evaluation stack, hash or content
equality test. The flat version even gives up early storage reclamation.
In one balanced ×4 comparison its ratio to the faster tour was 0.956
at three workers and 0.964 at nine on a Xeon VM. This is a local
lead. Actual BzReader needs a separate test.

## The change of variable

Count a live value once, independently of its width. Denote the
sum of lengths by B, and count the same lengths with widths by A.
A cell has positive integer width u and spells x. With a second
one (v,y), consume the lesser width w from each, making (w,xy).
A is conserved. If u=v there is no change of B. If u>v, x
survives, so B increases by |x|. If u<v the increment is |y|.
The formula includes empty values. It applies to **every** additive
nonnegative measure on words. One can also count the multiplicities
in the free commutative monoid on the original strips. A strict
operation is the introduction of an additional occurrence of each
atom of the surviving value. With no discarded cycles or additional
splits, B starts at the number of strips and ends at the sum of
unweighted final word lengths. Hence the **total survivor charge
is fixed by the final response**, independently of the intermediate
parenthesization whenever the same bands result. Explicit splits
without a join create the same debt. A discarded value subtracts
its length. A squared spiral stands for the repeated ordinary steps,
so one must count those separately or charge the entire repeated
survivor. This equality is not a count of all machine copies.

Thus a transferable value can be enlarged at once when its edge
loses. The wider value pays the copied piece. A tie permits either
side to grow, consuming both. Treat the two empty cases carefully.
When the winner is empty transfer the loser unchanged. When only
the loser is empty its replacement must not alias a writable
winner. The latter case is often invisible in an immutable DAG.

Two distinct interpretations of the archived induction are tested.

* **Flat.** Each product of nonempty operands goes into a common
  append-only buffer. Share on either empty input. For lengths
  m,n ≤16, fetch two guarded vectors and write at offsets 0,m,
  committing m+n bytes. Otherwise copy both intervals. Finished
  values are immutable. A short word is copied to a root slot with
  its terminal. A long one stays where it is, with the terminal
  **on its descriptor**. The reader adds one literal after its
  copy. One code per nonempty band, even if another word is equal.
* **Unique.** Apart from singleton constants each live word owns
  all the 16-byte pages intersecting it. At allocation, round the
  required length up and divide the spare bytes between the ends.
  Extend on the right into the final page of x if consumed and
  possible, else on the left into the first page of y under the
  corresponding condition. The boundary test needs only offset
  and length. Transfer on empty labels uses the rule above, including
  a fresh copy when necessary. Squaring uses fresh allocation,
  reserving both operands, with ordinary empty identities inside
  the exponentiation. No allocation page is reclaimed.

Each handle is one u32. Use 19 bits for the starting offset,
13 for length, with an escape to a four-byte length before a long
value at 8191. Never extend into such a header. The first 256
bytes hold singleton constants. Allocations are capped at 524,288
bytes plus 32 bytes of read and speculative store guards, per
worker, in the old spelling vector. An overrun latches failure
and supplies an empty value to finish the geometry. A failed block
is evaluated again on its pristine runs by the original Segmented
fallback, as are frames outside the implementation's admission,
sentinel and full-orbit conditions. This cap is important. Joining
successive letters to a growing word with fresh allocation can
take quadratic work even though B never exceeds n. The per-worker
reservation is additional to the tour and original node arena.
This build-specific experiment does not maintain the historical
census fields.

## Accounting on the pinned input

[Tally](tally.cpp) using the independent [slice](../slice/STATE.md)
construction without grouped edges. [Raw](tally.csv). Of 1,647,746
binary products just 238,492 have two or more actual uses before
attaching the terminal letter, with 3,421,602 bytes of spellings.
The sum of all product lengths is 32,908,218, maximum 313,142 in
one block. Two operands of length at most 16 suffice in 1,361,125
products. Terminal refinement subdivides 151 bands, adding 292
bytes of shared heavy spelling when counted independently per
final band. A subdivision may put both uses on the same id.

[Flat](study.csv) and [unique](own.csv), x1, on the 233 large blocks.
These are actual constructor counts in the diagnostic decoder.
The geometries agree. For widths we have 2,668,970 steps including
986,872 ties, B initially 755,021 and finally 11,244,463. The
increment was exactly 10,489,442, independently observed again
by the multiplicity tally in the other construction.

| Metric | Flat | Unique |
|---|---:|---:|
| Logical bytes copied inside product operations | 32,908,218 | 29,242,100 |
| Bytes allocated including initial constants and padding | 32,967,874 | 38,102,912 |
| Largest occupied end | 313,398 | 342,496 |
| Append into spent left side | 0 | 355,757 |
| Prepend into spent right side | 0 | 399,442 |
| Extra allocations on empty operand | 0 | 92,214 |

The copied row counts logical lengths. Speculative overlapping stores
and writing terminal slots are extra. [Model trials](model.txt) with
[overflow checking](model.rs) exercise arbitrary consumption flags on
each join, check all live strings after every successful operation,
test the page disjointness invariant, compare every terminal slot,
force large lengths by doubling, and reach the capacity refusal. Each
variant ran 8,000 trials. The exact draws diverge after refusals.

## Paid outcomes

[Pool protocol](../replication/parallel.py), [aggregate](parallel.txt),
[raw](parallel.csv), [paired comparisons](ratios.txt), generic builds
and the same VM as the tour reproduction. Updated programs perform
both acquisition and output. Ordinary RLE1, both CRCs, lending and
ordered fold. Faster counts refer to the tour comparison.

| Workers | Tour / stock | Flat / stock | Unique / stock | Flat / tour | Faster | Unique / tour | Faster |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 3 | .9276 | .9046 | .8979 | .9562 | 14/16 | .9697 | 10/16 |
| 1 | .9173 | .8787 | .9123 | .9497 | 5/8 | 1.0110 | 2/8 |
| 9 | .9307 | .8636 | .9150 | .9640 | 8/8 | .9794 | 6/8 |

Medians of paired wall ratios. At three workers the flat / tour
range was 0.734–1.109, median CPU ratio including setup 0.963.
[Full release certificates](cert.txt) verify every x1 file and every
x4 block length and byte at all three worker settings. No pool
fallback. [Generated and damaged streams](altered.txt) give the same
bytes or error display.

Callgrind 3.24, inclusive Ir in millions, one copy through the
three-worker validation driver, external comparison to reference.

| Arm | Total | Inverse | Induction | Order | Write |
|---|---:|---:|---:|---:|---:|
| [Tour](../onsite/tour.ir) | 3893 | 2439 | 678 | 336 | 681 |
| [Flat](flat.ir) | 3805 | 2352 | 581 | 336 | 681 |
| [Unique](unique.ir) | 3854 | 2400 | 632 | 336 | 681 |

In these experiments the management of mutable space has its own
price. There is no evidence favouring it over the simple tape. The
new lead **increases** the quantity of spelling stored to avoid
needing to traverse the product graph later. It retains every
request in the order calculation. The next full-path question is
whether this result survives a different build and reader, and the
mathematical question is whether the final reader needs to execute
all the many short requests at all.

## Reproduction

As for [the previous comparison](../onsite/README.md). Use a scratch
path w, data containing wiki.bz2 and blocks, control from the
replication. The copied segmentation code can cause an adapter
visibility warning. The tally uses g++ 14.2 and the pool rustc 1.99.1.

~~~sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
mkdir -p "$w"
g++ -std=c++17 -O3 -Wall -Wextra -Werror -I"$inc" -mbmi2 -mavx2 -mpopcnt tally.cpp -o "$w/tally"
"$w/tally" "$data/blocks" | diff tally.csv -
python3 total.py tally.csv
bash build.sh "$w"
bzip2 -dc "$data/wiki.bz2" > "$w/gold"
python3 check.py "$w" "$data" study own
for arm in flat unique
do
    rustc --edition=2021 -A unused --cfg "$arm" -O -C overflow-checks=true model.rs -o "$w/test"
    "$w/test"
done
bash run.sh "$w" "$data" "$control"
python3 stats.py parallel.csv
bash profile.sh "$w" "$data"
~~~
