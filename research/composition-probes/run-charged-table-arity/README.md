# Huffman tables chosen for the codes and runs they serve

A bzip2 block's header fixes everything a decoder needs to choose how to decode it: the code
lengths, and how often consecutive 50-symbol groups share a table. Production looks at one number,
the shortest code. If it is at most 5 bits, the 10-bit root packs up to three symbols an entry.
This probe prices the choice from the whole header and adds a third way to decode.

**Verdict: STOP for adoption, by the rule frozen in [CONTRACT.md](CONTRACT.md).** The scan rule passes on
held-out files. The whole-decode guard does not: 1.024 on Wikidata at one thread and 1.017 on text at
four, against a limit of 1.010. Those readings are noise-wide; the other build reads
Wikidata at 0.968 but text at 1.021, and the rule judges medians. Nor could it pass the
[production policy](../../../docs/team/PERFORMANCE-POLICY.md), which requires a gain on Wikidata or text: every
symbol of both stays on the packed table. The patch is kept in [port/production.patch](port/production.patch).

## What was tried

1. **Arity from yield and run length.** A code of `l` bits is taken to occur once in `2^l`, which gives
   the symbols a packed lookup should return. That estimate reads up to 7% above the true yield on mixed files. Each
   selector run on a packed table is charged 18 lookups for its variable tail. Alone this is
   worth 3% on a font file and 1% on photos.
2. **Lengths by comparison.** On a one-symbol table the step-to-step chain is shift, root load, shift.
   In a canonical code the lengths occupy consecutive ranges of the left-aligned bit buffer, so
   two comparisons tell three consecutive lengths apart without the load. The root is still read, off the
   chain, for the symbol and to check that the entry is one symbol of that length. If any of a batch's five
   entries fails, production's loop decodes the batch again from its saved start. Long codes, the end
   symbol, symbol 256 and invalid prefixes all fail the check, so they take the old path unchanged.

No table grows. The added state is one length and two limits a table. The code has no new `unsafe`.

## Scan time (header, choice, tables and symbols)

Production's scanner against the patch in one process, median of 11 alternating rounds on one
shared Xeon VM at 2.1 GHz nominal. The last three columns are the shares of symbols decoded each way.

| file | set | default build | JCC-32B build | packed | one symbol | compared |
|---|---|--:|--:|--:|--:|--:|
| random bytes | held out | 0.778 | 0.940 | 0.000 | 0.007 | 0.993 |
| Chromium `resources.pak` | held out | 0.798 | 0.923 | 0.045 | 0.069 | 0.886 |
| MRI volumes (NIfTI, BRIK) | held out | 0.884 | 0.950 | 0.448 | 0.279 | 0.273 |
| Rust `libstd` rlib | held out | 0.973 | 0.977 | 0.598 | 0.402 | 0.000 |
| ICU data | held out | 0.984 | 0.972 | 0.663 | 0.325 | 0.012 |
| Wikidata, odd blocks | held out | 0.996 | 0.986 | 1.000 | 0 | 0 |
| `typescript.js` | held out | 0.998 | 1.000 | 1.000 | 0 | 0 |
| JSON API description | held out | 0.996 | 0.999 | 1.000 | 0 | 0 |
| text ×8 | development | 0.992 | 0.978 | 1.000 | 0 | 0 |
| Groovy jar | development | 0.824 | 0.798 | 0.010 | 0.182 | 0.808 |
| CJK font | development | 0.965 | 0.963 | 0.501 | 0.499 | 0.000 |
| photographs, raw RGB | development | 0.986 | 0.981 | 0.783 | 0.217 | 0.000 |
| ELF shared library | development | 1.001 | 0.988 | 0.795 | 0.195 | 0.009 |

The frozen verdict uses the earlier probe arm in [results/heldout-arm.txt](results/heldout-arm.txt), which gives
`pak` 0.804 and 0.800, `mri` 0.903 and 0.890, `random` 0.776 and 0.894, and guards from 0.999 to 1.007. The table above times the
ported patch. Its JCC-32B round ran while the VM was slow (production took 110 ms on `pak`, against 81), so its
`pak` and `random` rows are the least reliable.

## Whole decode

Fresh processes, 60 rounds a file (30 for `pak`, Wikidata and text), CPU ratio, patch over production.

| file | 1 thread, default | 4 threads, default | 1 thread, JCC-32B | 4 threads, JCC-32B |
|---|--:|--:|--:|--:|
| `pak` | 0.964 [0.907, 1.024] | 0.960 [0.919, 1.002] | 0.982 [0.934, 1.032] | 0.963 [0.927, 1.000] |
| `random` | 0.958 [0.919, 0.998] | 0.994 [0.969, 1.019] | 0.963 [0.920, 1.009] | 0.960 [0.940, 0.981] |
| Wikidata | 1.023 [0.969, 1.080] | 1.014 [0.982, 1.046] | 0.968 [0.923, 1.015] | 0.990 [0.969, 1.011] |
| text ×8 | 0.954 [0.898, 1.013] | 1.017 [0.991, 1.045] | 0.998 [0.956, 1.042] | 1.021 [0.988, 1.056] |

All files, with wall time, are in [results/whole-summary.txt](results/whole-summary.txt). The first 16-round screen, in which `js` read
1.083 at one thread, is in `results/whole-screen.jsonl.gz`.

## Exactness

- Symbols, symbol-256 positions, end bit and errors equal production's on every block of 13 files,
  and on 4,149 truncated or bit-flipped blocks that end in an error, in both builds.
- The patch's unit test compares 6,000 random codes (complete, incomplete, oversubscribed, 258 symbols)
  on input that can end mid-run, and requires over 100 of each kind of table.
- On an error the partly filled symbol buffer can differ in length, as staged bytes flush at different points. The scanner
  drops it. The comparisons above check the error, end bit and overrun instead.
- Both arms are BMI2 builds with no `vzeroupper` ([results/machine-code.txt](results/machine-code.txt)).

## What it leaves

- Real programs, fonts and photos gain little because few of their tables have most of their codes in three
  consecutive lengths. A wider window (four lengths, three comparisons) was slower on the jar and level elsewhere.
- What would reopen this is a decision to weigh compressed and binary payloads as a target in
  their own right, then an i9 run of the patch. No such run is registered.
- Not tested: i9, AMD or Arm; hardware counters; Miri on the patch.

`cargo run --release -- check|time ARMS FILE..` runs the arms (`A`, `S1`, `T2:1800:100:65:900`).
`port/build.sh` rebuilds the side-by-side binary from the pinned production files and the patch.
