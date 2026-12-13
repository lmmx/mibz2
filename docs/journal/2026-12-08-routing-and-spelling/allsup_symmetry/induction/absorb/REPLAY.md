# Replaying the rule lifetimes

Use the pinned Rust 1.99.1 toolchain, Python 3, a C++17 compiler with 128-bit integer support, and the local twelve [Wikidata windows](../../../../../../bench/wikidata.json). Keep assertions enabled on a little-endian host. These commands run from the repository root. Use an empty scratch location. The source snapshot is [1eb714a3b](https://github.com/lmmx/mibz2/commit/1eb714a3b38ef8c327d5d96b7fc24b581beb2a3e) plus this journal entry. The script also accepts the path of an identical local `tie_driver.rs` as its fourth argument.

```sh
set -eu
q=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/induction/absorb
v="$(mktemp -d)"
python3 -B "$q/trace.py" "$PWD" "$v/run" "$windows"
g++ -std=c++17 -O3 -Wall -Wextra -Werror "$q/check.cpp" -o "$v/check"
mkdir "$v/projected" "$v/six"
"$v/check" "$v/run/events.bin" "$v/projected" > "$v/blocks.csv"
python3 -B "$q/summarize.py" "$v/blocks.csv" "$v/run/events.bin" > "$v/summary.csv"
for file in blocks summary; do cmp "$q/$file.csv" "$v/$file.csv"; done
for j in 0 2 85 143 207 210; do
    cp "$v/projected/block-$j.L.bin" "$v/six/"
done
python3 -B "$q/absorb.py" "$v/six" > "$v/results.txt"
cmp "$q/results.txt" "$v/results.txt"
python3 -B "$q/absorb.py" "$v/projected"
```

[trace.py](trace.py) checks source, driver and window hashes and instruments a temporary copy of shipped Open. It records both tails, widths, operand and result handles, the four raw words of every new rule and each input to band coding. Joins with an empty operand allocate no rule. All 233 calls used Narrow without spirals or coincident tails. It checks each decoded CRC and the framed length/CRC/bytes hash across all 431 decoded blocks against the [previous pinned control](../REPLAY.md). The event stream is an observation of eager construction. No candidate code runs inside Open.

[check.cpp](check.cpp) verifies actual handles, node continuity, grades, lengths, rule IDs, the complete short payload including padding and length, the two children and sentinel of each long rule, and total band coverage. It replays every proposal separately against the recorded stream, then checks each omitted child's full use history. Root uses are logged before any reuse could hide a dictionary demand. Birth order is preserved even in a policy that leaves an assigned ID unwritten. Projection to the prior classifier is optional. Saturated lengths there can be replaced by exact lengths since both are long.

[summarize.py](summarize.py) checks the event hash and compares each block's visits, steps, ties, rules, short rules and bands with the independent [C++ replay](../streaks/README.md). The event checksum is `d7e690cafe0c994cbe8976a5a63971de2dfe6881bed6107b4c3f08ba9665a6cb`. Blocks in [blocks.csv](blocks.csv) are zero-based, steps are one-based. Peak columns of [summary.csv](summary.csv) are maxima. Other totals sum over blocks. The checker also matched the complete result under AddressSanitizer and UndefinedBehaviorSanitizer with leak checking disabled.

The input and trace files are not included. No elapsed-time result, code generation claim or extrapolation to wide, spiral or untrusted blocks is intended.
