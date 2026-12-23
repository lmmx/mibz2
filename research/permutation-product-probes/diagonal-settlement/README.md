# Reproducing delayed count edits

See the [atlas receipt](../../../frontier/atlas/products/2026-12-23-diagonal-settlement.md)
for the operation, proofs, budgets, limitations and disposition. All paths below
start at the repository root. Keep assertions enabled. Tested on little-endian
Linux x86-64, g++ 14.2.0, Python 3.12 with NumPy, Lean 4.37.1 (Std only).
Use a free logical CPU for the native diagnostic. Recorded trials used CPU 2.

```sh
set -eu
d=research/permutation-product-probes/diagonal-settlement
t=$(mktemp -d)
lean "$d/Delay.lean"
git fetch --no-tags origin refs/heads/bench-data
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 | tar xf - -C "$t"
python3 "$d/extract.py" "$t/windows/wikidata-20261019" >"$t/input"
echo "16c9871f7ccb7d59f3dc90e6b0218b1864bf4c949a7eb3196d6b45c0d0cc250d  $t/input" | sha256sum -c -
g++ -std=c++17 -O3 -Wall -Wextra -Werror -mavx2 -mpopcnt "$d/probe.cpp" -o "$t/probe"
"$t/probe" >"$t/small"
cmp "$t/small" "$d/small.txt"
"$t/probe" "$t/input" >"$t/counts"
cmp "$t/counts" "$d/counts.txt"
taskset -c 2 "$t/probe" "$t/input" bench >"$t/times"
g++ -std=c++17 -O3 -Wall -Wextra -Werror "$d/lift.cpp" -o "$t/lift"
g++ -std=c++17 -O3 -Wall -Wextra -Werror -DTERMINAL "$d/lift.cpp" -o "$t/terminal"
for impl in lift terminal; do
    "$t/$impl" "$t/input" >"$t/$impl.txt"
    cmp "$t/$impl.txt" "$d/$impl.txt"
done
python3 "$d/report.py" >"$t/results"
cmp "$t/results" "$d/results.txt"
```

The report reads frozen timing samples. A replay creates new raw times in
the temporary directory. The input is a sequence of six LE u32s (block,
primary, n, stored CRC, production Open flag, decoded length), followed by n
bytes of L. The timing columns are nanoseconds, seven alternating-order pairs
within each block, absent on non-Open blocks. In the lift tables missing fields
mean the cap refused. In lift.txt the probe counter is only copied on success.

The fixture reader handles these verified windows. It is a research harness
for trusted inputs only. It makes no decoder claim about hostile compressed
streams, scanner error ordering or randomisation.
