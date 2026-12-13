# Reproduce the T118 screen

Use a clean checkout with the decoder at [58da72a93](https://github.com/lmmx/mibz2/commit/58da72a9323f9baacf2ea247636acd872a5b5ac5) and this journal directory. No decoder files changed in the journal commit. Use the local [six columns and manifest](../CHECKS.md) and the twelve `w00.bin` through `w11.bin` files matching [bench/wikidata.json](../../../../../bench/wikidata.json). Set `columns` and `windows` to those directories. Use Python 3 with assertions, g++ with C++17, x86-64 Linux, rustc 1.99.1 (58cf8f9c3), GNU binutils 2.44 and Valgrind 3.24.0 with Callgrind and Massif. Use the default locked release profile.

Run from the repository root. All builds, disassembly and raw profiles are disposable. Allow space for three scratch builds.

```sh
set -eu
unset ONE_ARM RUSTFLAGS CARGO_TARGET_DIR CARGO_ENCODED_RUSTFLAGS FORCED
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry
i=$d/induction
work="$(mktemp -d)"
python3 -B "$i/streaks/run.py" "$windows"/w??.bin > "$work/streak.csv"
cmp "$work/streak.csv" "$i/streaks/streak.csv"
python3 -B "$d/open/measure.py" "$columns" "$work/isolated" > "$work/base.csv"
python3 -B "$i/controls/link_probe.py" "$work/isolated" "$work/small" > "$work/links.csv"
python3 -B "$i/controls/full.py" "$PWD" "$work/full" "$windows"
python3 -B "$i/receipt.py" "$work/full" "$work/isolated" "$work/links.csv" "$work/results"
(cd "$work/full/build" && cargo test --lib open::)
```

The inputs to `receipt.py` are a completed full-window comparison, an isolated stock build, the six-block comparison CSV and a fresh output directory. Add `--read` to reuse its six existing raw files and traces in `$work/full`. The last build in `controls/full.py` is strict. This run also tested strict separately using `ONE_ARM=strict` and combined its `strict.cg` and `strict.log` with the other runs before scoring. Use the same settings for all six.

## Checks and scope

1. [The scalar shadow](streaks/README.md) checks links, widths, rules, spellings and bands. Its block numbers start at 1. The isolated column IDs and `phases.csv` use zero-based large-block indices.
2. [The isolated stock harness](../open/measure.py) constructs the same capped run representation and checks pre-RLE1 bytes against a dense inverse. [The matched six-block controls](controls/link_probe.py) check every variant against the [pre-RLE1 SHA-256 values](../input.csv). They toggle collection on `price_open_build` and extract the inclusive `induced_with` call. The whole six-block build for stock costs 49,416,036 Ir. The `six_build_Ir` field includes caller-side costs such as sizing the arena.
3. [The full control driver](controls/full.py) checks input hashes and collects only `induced_with` and callees. It uses the unchanged [driver](../../endpoint_tie_replace/tie_driver.rs) for profiling and a separate audit executable for bytes. There are 431 decoded blocks, of which 233 call this symbol. The fold is `ea01be46014b9a05` over 209,700,196 bytes. In each audit the per-block CRC must match the header. The concatenated little-endian u64 length, little-endian u32 CRC and decoded bytes for every block in driver order hash to `60db0e4a26c0b08973c2b9b6db38f41a274bb873c5b420564842d4844e1da075` (SHA-256). This is the prior pinned four-lane output. All six builds passed. The strict build also passed 52 Open library tests with one ignored (`open::b5::scratch_search`).
4. [The attribution](attribution.py) uses `nm` and `objdump` on the unmodified Narrow binaries with instruction positions and call arcs from Callgrind. D1 is 32 KiB, eight-way. LL is 256 KiB, four-way. Both have 64-byte lines. LL is a simulated L2-sized level. No PMU or timing data enter the result.

## How to check the attribution

The stock symbol has size `0x3652`. The script checks the offset and mnemonic signature through `+0x2e00`, plus the source hash in [variants.py](controls/variants.py). If the code shape changes, review the ranges again. Never port them just by changing the signature. Use `nm -nS -C`, `objdump -d -Mintel` and `addr2line -afiC` on the corresponding binary, adding the symbol base to each offset. The partition follows the loops and inline call sites. Optimisation moves address arithmetic, spills and guards across semantic boundaries.

The generated `addresses.csv` records region, line, instruction or inclusive child and nine event counts. Calls pay their own instruction plus the child once. The sum must equal the entire collected cost for every event. The script checks every PC count inside both straight-line moves. The frequencies of the step, rule creation, short payload, equality, side-1 move and band entries must agree with the independent shadow. On six, thick strips, surviving nodes and initial nodes must also match the earlier [Rust graph counters](../rounds/stock/open.csv). No growth of the elimination arena or spiral path executed in the stock profiles.

Use [phases.csv](phases.csv) for the stock partition and [arms.csv](arms.csv) for matched control deltas. The full-window stock Ir is 667,574,083 in each. The isolated stock totals are 19,543,936 for direct collection and 19,543,593 for the nested call in the six-build comparison. Repeating direct collection at another path gave 19,543,601. The 10,200,297 loop Ir and move counts were identical. Process layout, allocation, library calls and cache conflicts can change incidental counts. Compare controls within each harness, preserve the structural checks and require exact output bytes. The cache simulation omits real overlap between loads and execution.
