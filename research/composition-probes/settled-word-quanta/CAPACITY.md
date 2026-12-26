# F2. Which facts can the wire actually carry?

Reproduce with `python3 "$p/preedit.py"`, then
`python3 "$p/capacity.py"`. The [new observation](results/preedit.txt)
checks the F0 event file and every diagnostic byte again. It reads the
pre-existing rollback records only after a successful capture and writes
original IDs only for training. For each edited edge it checks the retained
row bits and sequential new code. Per layout the .ids file for each
training Program starts with the u32 band count and contains a u32 old
code per edit, all little endian. [Results](results/capacity.json)
include the SHA-256 of the ordered per-file binary digests.

The lower edge bits hold the rank and the all-ones payload denotes a
chase stop. The available payload is 14 bits on 23 training Programs,
15 on 93 and 16 on one. The largest pre/post dictionaries have 3,046
and 3,107 entries. This **meets** the forecast. Include all entries
even if the edit removed the last use.

| Encoding capacity only | Blocks before | After | Bytes after |
|---|---:|---:|---:|
| 12-bit ID and 2 class bits, one class reserved | 117 | 117 | 105,295,270 |
| 10-bit ordinal in 16 buckets, escape 0,16+ | 117 | 117 | 105,295,270 |
| 9-bit ordinal in buckets 0–16, 17–128, 129+ | 115 | 114 | 102,596,482 |
| Dense ID plus 4 bits, using spare edge bits | 93 | 92 | 82,797,158 |
| Dense ID plus 5 bits, using spare edge bits | 3 | 3 | 2,699,954 |

All blocks fit 1,023 per width bucket (forecast ≥85%), with a peak
of 657. Only 3 fit 1,023 total (forecast <40%). A count is not a free
new dictionary. A sparse 16,384-slot mirror would have a 256 KiB
capacity cost per pending job at 16 B per slot, plus writes, initialization,
reverse mapping for RLE queries and lookup locality. There are 398,488
bands to tag and 191,233 dictionary entries to consider on training.
Pressure can be relieved at the spelling end by giving only lengths
and a residue to a LONG's 8 free descriptor bytes. The ID on the page
need not change at all.

| Old → final width | 0–16 | 17–128 | 129+ |
|---|---:|---:|---:|
| 0–16 | 4153 | 15 | 0 |
| 17–128 | 62 | 516 | 0 |
| 129+ | 0 | 0 | 1624 |

All 6,370 appended codes occur exactly once (forecast >95%).
6,080 changed length and 2,128 became empty. Only 77 changed one of
these three classes, **1.21%, missing the ≥10% prediction**. Zero
observed changes at 129 cannot serve as an invariant. The safe boundary
for a size-dependent action is the final slot. Avoid an expensive
special case for one-use edits unless the saving pays for the extra test.

For 129+, a 1,024 B cap would cover 54,973,810 of 56,473,524 bytes
(97.34%, forecast ≥95%). Rejecting whole blocks because of the cap
would instead exclude 14. One block exceeds 4,096. A 16,384 B cap
covers all training entries. The busiest observed tile has 105 of
these words (forecast <200). Before the last page fewer than 32,768
bytes have accumulated. The last page has no more than 256 visits,
even if some emit zero bytes or many more than the nominal tile size.
Thus at most floor(32,767 / 129) + 256 = 510 actions are needed, or
760 for the 65 cutoff. Larger unsupported lengths must still be
spelled and folded exactly.
