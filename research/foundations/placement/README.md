# One output byte, two sites

Independent foundations inquiry · 12 December 2026

A formula for a physical quantity which can change arbitrarily **without changing the computational instance**. Two sites know which compressed bits each has, all fixed bits, and the promises below. They have unrestricted local computation and communicate adaptively. Measure worst-case transmitted information in bits for site II to report the answer.

Family | Placement | One specified decoded byte | Entire message
:---|:---|---:|---:
Switches, m = 1,562 | one cut | 1,562 | 1,562
Same files | two ranges per owner of the variable bits | 1 | 1,562
Selectors, m = 2,249 | one input vector per owner, striped within instructions | 2,249 | 2,249
Same files | complete instructions, split between owners | 1 | 1

These are exact optima on two sets of **standard BZh9 files**, with the same header length, primary, CRCs, payload length and answer length within each family. The queried byte is a binary inner product. The second example has only two possible answers. The whole data payload is fixed, including the last code. Everything that varies lies inside the selector tape. The very **first** output byte distinguishes the answers. A masked word operation on that tape computes the byte directly in 750 reads under the promise.

The [communication law](LAW.md) gives the exact costs for **any** placement of the individual bits, even with replication, and the randomized error bound for the large separation. [Check](CHECK.md) includes an independent search over interactive protocols and the direct bit operation. [Switch](SWITCH.md) embeds reversible networks as files. [Selectors](SELECTORS.md) gives the two-answer construction. The latter family can carry *all* width-five programs on even permutations. Seven selector moves using 23 bits can act as any of the sixty permutations.

[Computational scope](SPACE.md). With the numerical block limits scaled, a question about one fixed output bit can already express any deterministic logarithmic-space computation under projections. The promise problem lies in L. With polynomial advice it is complete for L/poly under nonuniform projections. Even choosing between the two strings with a common data payload can encode arbitrary nonuniform $\mathrm{NC}^1$ computations. The ordinary finite bzip2 format is bounded. I make no priority claim relative to the literature.

Neither information cost nor a circuit classification is an i9 timing prediction. These invented families isolate a distinction. Even with the proposed answer fully known on either branch, what a deciding bit costs to obtain depends on where its operands are initially present. Conversely the price of just that observation can fall without any saving in the communication for the full rendering. Areas worth examining on the real file include decisions between operations, addressing and retirement. Is the party receiving evidence also the cheapest party to take the decision?

## Reproduce the checks

Python 3.11 with NumPy and the standard bz2 module. Use the adjacent [lastbit](../lastbit) helpers. The examples also check the three-thread API and the serial decoder from [0.5.24](https://github.com/lmmx/mibz2/tree/b292a2add4cf6718ae054369fb510fead4fc6c84). Tested with Rust 1.90.0. From the repository root, using that checkout for the first rustc when reproducing the exact decoder comparison, then returning here for the other steps.

~~~sh
set -eu
d=$(mktemp -d)
rustc --edition=2021 --crate-type rlib --crate-name mibz2 src/lib.rs -O -o "$d/libmibz2.rlib"
cd research/foundations/placement
rustc --edition=2021 ../lastbit/readpair.rs --extern mibz2="$d/libmibz2.rlib" -O -o "$d/readpair"
export PYTHONPATH=../lastbit
python3 -B placement_check.py > "$d/placement_check.txt"
cmp "$d/placement_check.txt" placement_check.txt
for a in switchfile selector_file
do
  python3 -B "$a.py" --verify "$d/readpair" --save "$d" > "$d/$a.txt"
  cmp "$d/$a.txt" "$a.txt"
done
bzip2 -t "$d"/*.bz2
sha256sum "$d"/*.bz2
~~~

For just the Python and libbz2 checks omit the Rust commands and the --verify option and its argument. The finite audits build and check individual streams, including their sorted rotations. The full families are proved by construction, with exhaustive tests only at the small sizes. No production parser, workload timing or change to the reader contract.
