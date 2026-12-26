# F11. Is the final spelling address available at seal?

The current upstream control is `1e842bc17d6df7b4390ad546ab805a904e9376f2`.
Its reader change affects the front call machinery. Rebuild and check
the actual path from source before carrying any old ledger forward.

## Control change

In [both layouts](results/f11/code.jsonl) the instruction operands
after normalizing addresses agree with the starting pin for
`Program::emit`, `spell_inline_long_avx2` and `crc::clmul_update`.
The ordinary short cycle takes 11 instructions. The 64-byte CRC
cycle takes **31**, missing the 26–30 forecast. The 27-instruction
cycle belonged to the feature-enabled comparison. In particular the
default uses two-operand CLMUL. Keep those controls separate.

All [eight corpus/layout comparisons](results/f11/counts.jsonl)
reproduced every old TSV column and each ordered trace byte. A new
seal observer checks work on the first 117 Wikidata Programs only.
The other Programs and corpora establish that the old and new paths
agree. They supply no inputs to the next price ranking.

## Upper bounds before writing the dictionary

A live piece of a node is contiguous. The endpoint walk intersects
the node partition with at most 256 alphabet intervals. Every
boundary can split one piece, giving at most `e.nodes + 255` bands.
The sentinel and dead nodes in the allocation counter only weaken
the bound. Allow 256 extra. Every nonliteral band contributes at
most one new word. With 17 classes of 512, a sparse prefix consumes
8,704 addresses. A comparison against

```
stop = min(65535, u32::MAX >> ceil(log2(retained)))
```

before writing any code proves enough room through the raw seal.
This is the native bound. Testing against 65,535 instead is enough
for the seal's u16s. It needs a second native check before using the
codes and a cold return to dense numbering on failure. Both designs
still have to respect the distinct route decision based on the
**ordinary** word count and recover from later edit exhaustion.
The exact retained count itself offers zero coverage as the bound
on the number of inserted words. There are far more ranks than words.

For width w from 1 to 16 use `ceil(w / 4)` four-byte cells per
address. Store all 16 bytes during construction. A later store may
overwrite the previous unused suffix. It cannot touch the first w
bytes. Requiring the last store to fit entirely within its 512-cell
class permits at most `1 + floor(508 / ceil(w / 4))` addresses,
including the 256 literals in class one. Zero-length words can
share an unused slot after editing. Count every ordinary slot
including literals even when a code is never visited.

| Test on training | Attempted | Qualify | Reseal or retry |
|---|---:|---:|---:|
| Native plus width | 113 | 110 | 0 |
| u16 plus width | 117 | 113 | 0 |

[Seal census](results/f11/seal.json), [joint counts](results/f11/guards.json).
Native preflight alone admits 113/117, much more than the ≤50%
forecast. The true band bound admits all. Of 115 fitting the width
limit at seal, two overflow in edits. Both thresholds clear the
109-Program joint floor. Zero observed retries give no permission
to drop the cold path.

## Work under the bound

The 398,488 bands contain 223,292 literal, 124,220 short and 50,976
LONG bands. All 30,691 distinct raw LONG flags agree with direct
equality. Of 3,349,797 raw LONG bytes, 2,240,281 are in 8,006 words
over 128 bytes. These pay 173,310 of the 262,730 actual 13-byte
windows (65.96%). Only 61 stop with an interior quartet (0.76%).
Both shares were in range. These words need 143,438 vectors,
including 7,579 partials. The extra 1,624 long-enough edits cost
649,729 bytes and need their own final seed. A raw seed alone would
describe the wrong word on a changed code.

A block-specific maximum rounded up to 64 bytes is ≤4,096 on
116/117 Programs. Keeping that maximum plus 4,096 real destination
bytes at each entry covers every possible short prefix of a
256-code page and the full following LONG. Eight-code groups
under the native test give 10,836,300 short visits versus
10,844,045 under the old 4,224 test (−0.0714%). The u16 counts
are 11,250,248 versus 11,260,095 (−0.0875%). No continuation was
actually clipped with either test. The cost of the old check is
the hot control flow and keeping the cold copy reachable, even
when it never runs. A stricter proof can change that lowering.
The old threshold and u16 test reproduce the entire F10 fast count.

## Reproduction

Keep the F0 and F10 fixtures, controls and admissions in SQ_DIR.

```sh
python3 "$p/latest.py" code
python3 "$p/latest.py" counts
python3 "$p/seal_census.py"
python3 "$p/reservation.py"
```
