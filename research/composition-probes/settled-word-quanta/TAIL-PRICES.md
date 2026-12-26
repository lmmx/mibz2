# F25. The next LONG after the fixed head

The [61 prices](results/f25/rank.tsv) divide into 20 choices of
source metadata, 20 continuation strategies and 21 combinations.
Use [F24](TAILS.md) training only and compare each arm to Offset,
including the F18 correction. The [itemized book](results/f25/prices.json)
keeps every charge and the original compiled issue budget.

| Candidate | Free x4 ms | Added x1 CPU ms | Increment D and J, ms | Worst stress total, ms |
|---|---:|---:|---:|---:|
| D32Q plus S64 | 0.31155 | 0.47647 | +0.05557 | −0.92905 |
| D32Q | 0.07678 | 0.06712 | +0.03120 | −0.89565 |
| A32Q | 0.07678 | 0.07702 | +0.02776 | −0.90080 |
| D32 | 0.05484 | 0.03352 | +0.02730 | −0.89495 |
| S64 | 0.23477 | 0.40935 | +0.02437 | −0.95286 |
| B64 | 0.23477 | 0.43570 | +0.01520 | −0.96657 |
| T64 | 0.23477 | 0.43874 | +0.01415 | −0.96816 |
| O128 | 0.23477 | 0.56384 | −0.02938 | −1.03325 |
| E128 | 0.23477 | 0.64818 | −0.05873 | −1.07714 |

**Build D32Q, S64 and D32Q_S64 only.** Both single-change
estimates fit −0.06 to +0.13 ms. Each leads its own family in both
layouts, and their combination beats either one independently.
[Selection](results/f25/choice.json) precedes all candidate code.
No extra proposals based on held counts.

## Reconstruction

The previous grouped path uses five instructions for the
descriptor bounds, 16-byte scale, reload of the array base and
slot start. It uses two more to round the width. D32Q changes
the 130-byte head to 136. Alongside the 128 bytes and the true
u16 width, store the original u32 tape index and a u16 span
rounded up to 64 bytes. All continued words are at most 16,384
bytes. Both fields are already well-defined at head construction.
Keep the existing descriptor, separate bounds on the source slice
and the full cost of the later CRC read. Charge two extra field
loads per marked copy, two stores per record including holes, two
operations to round per eligible large word, and all six incremental
metadata bytes at the hot-byte rate. The peak cost in training is
3,354 bytes of logical records per active block. Retained capacity
and alignment can make the actual cost larger.

The [independent audit](tail_audit.py) walks every one- to
four-line path at all eight exit positions and checks the
length of the pair loop. On D the one-line copy takes 18
instructions between the range checks and the mark. Above one
line, charge 16 plus 12 per pair and nine for an odd singleton.
Deduct four load/store instructions per line in both alternatives.
This leaves 4,147,000 instructions on D and 4,204,137 on J
over the training split. **Use the lower for both.** S64 assumes
seven setup instructions and three per line for control. It keeps
the same rounded length. Its sole variable exit replaces the
singleton or final-pair exit. No branch miss saving is assumed.
If the compiler still peels, unrolls, inserts checks or outlines a
copy, the actual instructions and calls govern the decision.

All prices use three issue slots per cycle, the 85% credit and
the same conservative composition law as [F22](PAGE-PRICES.md).
Charge newly introduced rare outcomes at 0.60 of a miss each.
The high column uses one. Charge overlapping bytes at 0.017 ns
each. The alignment column, a **sensitivity** only, grants 0.25
cycles for each fewer possible split load under the stated base
residues. This would put A32Q ahead of D32Q. The measured tape
locality contrast does not justify that grant. No alignment
credit enters the primary screen.

Alternatives changing physical writes, requiring unsupported narrow
addresses, a new tape or an out-of-line copy have `allowed=0`.
Rows with uncertain guard or escape costs have optimistic bounds
in their notes. All paid columns include the listed setup and
traffic. The [audit](results/f25/audit.txt) reconstructs order,
normalization, arithmetic and sensitivities.

```sh
python3 "$p/tail_prices.py"
python3 "$p/tail_audit.py"
```
