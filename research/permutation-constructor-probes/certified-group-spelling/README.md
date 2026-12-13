# Spelling in certified mixed-winner groups at LIMIT 16

**All 1,647,746 births use entry handles.** Computing one record value per distinct ordered child pair per group can share 90,439 evaluations (5.49%), leaving 1,557,307 values to form. Each birth still writes its own 16-byte ordered slot, 26,363,936 bytes in all. The walk sees the same handles and rule contents. This is an exact trace opportunity with boundaries supplied. Discovery, buffering, lookups, copying and commit have no instruction receipt here.

| Event | Six admitted blocks | All 233 | Multi-cut groups in 233 |
|---|---:|---:|---:|
| Certified groups | 25,521 | 889,846 | 721,153 |
| Scalar cuts | 79,349 | 2,668,970 | 2,500,277 |
| Both children empty | 12,519 | 447,386 | 421,317 |
| Only left empty (return right) | 9,698 | 279,706 | 275,944 |
| Only right empty (return left) | 9,912 | 294,132 | 290,387 |
| Inline births, lengths 2–15 | 36,746 | 1,254,422 | 1,135,528 |
| Long births, lengths ≥16 | 10,474 | 393,324 | 377,101 |
| Uses of a result made in this group | 0 | 0 | 0 |
| Repeat of complete pair, inline | 2,801 | 89,178 | 89,178 |
| Repeat of complete pair, long | 39 | 1,261 | 1,261 |

A repeat counts each occurrence after the first in the same group, including nonadjacent occurrences. An ID includes a deterministic length grade in Open's handle. Comparing IDs is therefore equivalent to comparing full handles within one block. Equal bytes under different IDs do not make a repeat. The certificate puts every result's support below the removed suffix, so each child's rule ID precedes the group's first birth; the replay checks this for every cut.

**One fixed operand.** Across all births 448,261 left operands and 303,689 right operands recur on the same side in their group, including whole-pair repeats. After charging one evaluation per distinct pair, count same-side repeats separately within the inline and long classes:

| Residual repeated side | Left | Right |
|---|---:|---:|
| Inline | 224,437 | 136,999 |
| Of those, a rule payload rather than a literal | 156,470 | 43,357 |
| Long | 113,852 | 62,399 |
| Of those, a rule handle rather than a literal | 113,145 | 61,425 |

Within this sharing policy 199,827 logical short-payload fetches could use a held rule operand; literals derive directly from their handles. Both sides can recur in one new pair. The two side counts measure operands, not additional avoided joins. Long records store child IDs and length; their fixed sides offer no short-payload load credit. These counts give no credit for comparing payloads, changing IDs, or crossing groups. The prior one-slot [child-lifetime experiment](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/induction/absorb/README.md) answers a separate question about suppressing a dead slot.

**First obstruction.** The first two cuts of block 0, group 0, both join (35,126), writing the same bytes at different IDs 257 and 258. At scalar step 57 (one-based), the left child of rule 298 is 258. Returning 257 for the second birth would already change the ordered transcript. Sharing the value alone preserves both slots. Even reusing the whole value for a fixed right operand fails on the fourth cut in that first group. The right handle remains 126 but the left changes to 94. Rule 257 spells `"}` and rule 259 spells `]}`. Their first u32s are 32,034 and 32,093. The intervening third cut returns handle 35 unchanged.

## Reproduce

Base b6560c7e3d57b0a22ffc5780517de39795de5735. The unmodified [Horizon certificate and scalar reference](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon/README.md) were introduced at 0d329ebfac2d1c504b9ffcb9a0f46496d747a331. The [Rust observation](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/induction/absorb/REPLAY.md) checks source SHA-256 af11a800214aedc95892e0c90e84cdcd156dbfd1b3f3312bd31015125206bdfc and uses rustc 1.99.1 (58cf8f9c3). Use a little-endian host, Python ≥3.11, g++ with C++17, and the repo's pinned Rust environment. From repository root:

```sh
set -eu
p=research/permutation-constructor-probes/certified-group-spelling
d=docs/journal/2026-12-08-routing-and-spelling
work=$(mktemp -d)
mkdir "$work/windows"
git fetch origin bench-data
input=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
for i in $(seq -w 0 11); do
    git show "$input:windows/wikidata-20261019/w$i.bin" > "$work/windows/w$i.bin"
done
python3 -B "$p/replay.py" --six "$work/windows" > "$work/six.csv"
python3 -B "$d/allsup_symmetry/induction/absorb/trace.py" "$PWD" "$work/stock" "$work/windows" "$d/endpoint_tie_replace/tie_driver.rs"
python3 -B "$p/replay.py" --events "$work/stock/events.bin" "$work/windows" > "$work/full.csv"
python3 -B "$p/summarize.py" "$work/six.csv" "$work/full.csv" > "$work/summary.csv"
cmp "$p/summary.csv" "$work/summary.csv"
sha256sum "$work/six.csv" "$work/full.csv"
```

The six zero-based large-block indices are 0, 2, 85, 143, 207 and 210. The six CSV SHA-256 is 284e608401a578e00daef308dcb6661a191ffcb9af7723310978b3c5ded08e9f and the full CSV SHA-256 is 2e128cd1008a3a6c63f55348ff281db73615571fcf499a86d304ef4521ccd764. The checker preserves Horizon's scalar transcript, ordered-grammar and final-list assertions. It also matches every cut's tail widths, both graded input handles, result handle and every birth's four raw u32s against the Rust event stream (SHA-256 d7e690cafe0c994cbe8976a5a63971de2dfe6881bed6107b4c3f08ba9665a6cb). The stock run verifies every block CRC and the framed output hash. The 233 blocks are the large blocks that enter Open; 431 blocks enter the driver. No constructor or hardware screen was run.
