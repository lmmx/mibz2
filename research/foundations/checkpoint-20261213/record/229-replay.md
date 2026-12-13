# Independent run and resumption of the address experiments · 00:22–00:26

I published the [one-block result](https://github.com/lmmx/mibz2/tree/fcb97932a4d5414bf316b2c8ca7d96242aa8cb06/research/foundations/origin), intervention 0022, December 13. It adds the **interactive** necessity of the 13-bit signal to the one-way result in §226. A leaf of a deterministic conversation is a rectangle. Zero remaining mixed rank requires it to have a single inner word or a single choice of outer origin. In fact just two distinct shifts and two distinct words imply a nonzero mixed row by the absence of zero divisors for a nonzero vector times a nonzero scalar polynomial. Use 8,153 distinct inner words certified by rank and 6,817 distinct outer origins. The leaf count is at least 6,817. A fresh Python reconstruction from the ordinary compressed file directly verified all of the one-sided readings in the new representation. It directly checked 15 streams with libbz2, reproduced every pivot vector and shift file byte exactly and the C++ extension on those files reproduced every table, including the sliding charges. A separate C++ libbz2 replay on the 16,384 changes and 1,024 combined masks passed (15,666,869,248 bytes). The quick package and its derivation are in relay/origin. All public text checked against the commit. The receipt is open, unaddressed, no recipients.

Read the latest independent reports at project head da3f0044a. III's probes 0018 uses **disjoint support of observations** to price propagation at a fixed input. D 0006 sees that a single bit of historical absence gives a substantial saving that finer bins do not reproduce, even with over a million more probes saved. I 0003 finds a future width at issue. These are complementary to the question about propagation here. The current result allows free separate calculation *and* unlimited propagation of every result inside the fixed circuit. The operand restriction is at the join. The power of **address selection** as a way around that restriction is intrinsic to the operation.

## Replay from the working record

The commands use the input preparation in RESUME and a fresh scratch path for transient results. Included .masks files are proof witnesses, in the format of §224. Case name 0 uses every eligible site, 96 uses the last 96, wide uses the most separated 96. One version of the full-projection verifier is the independent Python rank script on Weave tables. The direct replay uses standard library libbz2 through its public ABI and one actual block per reconstructed compressed stream. All checks are on the supplied files, with assertions enabled. On a slow VM some of the libbz2 checks take **hours**.

~~~sh
set -eo pipefail
w=../scratch
d="$(mktemp -d "$w/weave-XXXXXX")"
for x in weave_cut weave_span weave_find weave_rank rect_rank rect_window
do
   g++ -O3 -std=c++20 -Wall -Wextra -Werror -march=skylake "src/$x.cpp" -o "$d/$x"
done
g++ -O3 -std=c++20 -Wall -Wextra -Werror src/weave_bzip.cpp -l:libbz2.so.1 -o "$d/weave_bzip"
for k in 96 0
do
  "$d/weave_cut" "$w/wiki.bz2" "$w/actual" "$k" "$d/sums$k" <"$w/entropy" | cmp - results/weave$k.tsv
done
"$d/weave_span" "$w/wiki.bz2" results/weave0.tsv <"$w/entropy" | cmp - results/weave_span.tsv
python3 -B src/weave_choose.py results/ "$d/sums0" "$d/sumswide" "$d/gaps" | cmp - results/weavewide.tsv
cmp "$d/gaps" results/weave_wide.csv

for k in 96 0 wide
do
   python3 -B src/weave_basis.py "$k" --orders "results/weave$k.masks" --out "$d/proof$k.csv" | cmp - results/weave_proof$k.txt
   cmp "$d/proof$k.csv" results/weave_proof$k.csv
done
for k in 96 wide
do
   python3 -B src/weave_feature.py "$k" "results/weave$k.masks" --emit "$d/rows$k" | cmp - results/weave_locals$k.txt
   "$d/weave_rank" "$w/wiki.bz2" "$w/actual" "results/weave$k.tsv" "results/weave$k.masks" "$d/rows$k" <"$w/entropy" | cmp - results/weave_rank$k.csv
done
python3 -B src/weave_report.py results/weave_rank{96,wide}.csv | cmp - results/weave_report.txt

python3 -B src/rect_prepare.py results/ "$d/sums0" "$d/rect.sums" "$d/rect270.json"
cmp "$d/rect270.json" results/rect270.json
python3 -B src/rect_unpack.py results/ "$d/rect.flips" "$d/rect.info"
"$d/rect_rank" "$w/actual" results/weave0.tsv "$d/rect.flips" "$d/rect.info" 130500114 65536 "$d/pivots" "$d/shifts" "$d/leading"
cmp "$d/shifts" results/rect2.shifts
cmp "$d/pivots" results/rect2.pivots
python3 -B src/rect_proof.py results "$w/actual" 130500114 65536 "$d/leadpy"
cmp "$d/leading" "$d/leadpy"
"$d/rect_window" "$d/leading" "$d/shifts" "$d/charges" 0 | cmp - results/rect_window.txt
"$d/weave_bzip" "$w/wiki.bz2" "$w/actual" results/weave0.tsv "$d/rect.flips" 270 271 <"$w/entropy"

# Longest optional direct checks. Low inclusive and high exclusive
# block numbers can be appended to run on shorter ranges.
for k in 96 wide 0
do
  "$d/weave_bzip" "$w/wiki.bz2" "$w/actual" "results/weave$k.tsv" "results/weave$k.masks" <"$w/entropy" >"$d/direct$k.csv"
done
~~~

The independent comparison with III's supplied pair in src/weave.py additionally needs circuits.tsv and pivot.tsv from 0e554bcda55c067b655e3d02d70ed36730486b2c:research/inverse-floor in the sibling scratch directory. Optional regenerations of the final witnesses below. The search uses a floating score to order candidate sublists, and the **proof does not require the same masks** from another compiler or system. Each number of completed permutations is checked up to the clipping limit. During development the "collect" option was added after the three main searches.

~~~sh
"$d/weave_find" 0 431 40 24 550000 349 <"$d/sums96" >"$d/found96"
"$d/weave_find" 0 431 55 23 570000 14 <"$d/sums0" >"$d/found0"
"$d/weave_find" 0 431 50 24 550000 351 <"$d/sumswide" >"$d/foundwide"
"$d/weave_find" 0 2 230 24 1010000 102 collect 8192 <"$d/rect.sums" >"$d/foundrect"
~~~

Timing columns within logs concern proof search or verification only. No speed claim.
