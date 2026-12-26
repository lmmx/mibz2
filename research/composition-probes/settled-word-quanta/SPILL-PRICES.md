# F28. What does accepting an overflow cost?

Start with [F27](DECLINES.md) and [the unchanged training split](results/f27/placements-train.json).
The [ranked ledger](results/f28/rank.tsv) prices 59 choices in
seven families. [Full prices](results/f28/prices.json) retain
the raw inputs, ceilings, paid charges, high, low and stress
scenarios separately for each layout. [Selection](results/f28/choice.json)
was fixed before the held replay and decoder changes.

| Best per strategy | Programs | Peak head bytes | Free x4 ms D / J | Added x1 CPU ms D / J | Incremental x4 ms D / J |
|---|---:|---:|---:|---:|---:|
| Heads1024 | 116 | 72,670 | 0.20257 / 0.20265 | 0.27124 / 0.29762 | +0.03281 / +0.02349 |
| OmitPair | 117 | 174,590 | 0.28937 / 0.28937 | 0.48251 / 0.51643 | +0.01891 / +0.00686 |
| Masked | 117 | 180,830 | 0.28096 / 0.28096 | 0.48552 / 0.51946 | +0.01188 / −0.00018 |
| Swap | 117 | 180,830 | 0.28096 / 0.28096 | 0.49155 / 0.52534 | +0.00979 / −0.00222 |
| Post | 117 | 180,830 | 0.28096 / 0.28096 | 0.49599 / 0.52978 | +0.00824 / −0.00377 |
| Stay | 117 | 180,830 | 0.28096 / 0.28096 | 0.50699 / 0.54117 | +0.00441 / −0.00773 |
| B96x2 | 117 | 180,830 | 0.28096 / 0.28096 | 0.55546 / 0.58947 | −0.01245 / −0.02453 |

All estimates include direct costs relative to [Offset](WINDOWS.md).
Positive means less time. The free column gives the unpriced
opportunity of admitting additional Programs, deleting returns
and avoiding physical appends where applicable. Costs use the
same output normalization as F18. The stressed *total* estimates
of the leaders on J are −0.938 and −0.987 ms. The model alone
cannot establish a win. No new physical measurement.

## Constraints and decisions

* **Heads1024** keeps the raw seal, editing and edit return.
  Each failed class placement already has an ordinary suffix
  address. Allow this address when no more than 1,024 physical
  heads are needed. All previous successful Programs remain
  eligible regardless of head count. The cap is on *new*
  admissions. It is knowable after the editor, without looking
  at future visits. Use the existing 128-byte head for a short
  overflow too. Pay the original 16-byte payload, fully
  initialized head and exact width, even for an unused slot.
  Under this cap the training peak actually reached is 559.
  There are 2,783 exceptional short visits and 2,740 on fast
  pages. The 512-head option is within 0.00018 ms on the
  weaker layout. Treat this distinction as highly uncertain.
* **OmitPair** keeps raw overflows and appends all edits except
  zero and one byte. When applying the edit, install the existing
  code 256 for the empty value or 512 + byte for a literal.
  Decrement the original capacity budget on every distinct
  edited row. A later capacity failure must occur on precisely
  the original row and restore prior edges. Retain the original
  recovery route. A physical hole and its head disappear for
  each alias. All other edits use their final suffix position,
  so there is no successful second walk of the edit list.
  Charge 4,710 short-head visits, of which 132 fall in exact
  spelling. This design must handle 2,274 skipped physical
  append pairs without changing acceptance.
* Moving a packed placement into the editor costs backups or
  staging when an edit can fail. Preparation is too late to
  change an already recorded code. Any deferred installation
  has to select a token earlier and carry the destination until
  setup. The paper charges both halves. Staying unconditionally
  with no alias costs more exits. Holding class space for future
  frequent words adds a threshold to every insertion. The
  exposure falls but the total price rises.

## Cost discipline

For each admitted set rebuild the F18 control twice. Give every
newly accepted Program ideal packing and charge the full new
work. Then account for its actual placements. This prevents
credit for the original attempted seal, discarded raw CRCs
or untouched stock fallback. Never increase a hypothetical
ceiling because a setup charge was listed twice.

Use F21 page paths and all actual transitions. Charge increases
in calls to the exact suffix, changes of exact long and short
visits, extra 128-byte writes at the normal copy rate and the
additional 130 bytes for every new raw head. An originally
nonreturning block had no packed-table pressure charge in F8.
Restore all positive increases in possible split loads and
congested source lines, computed across actual addresses. No
credit on a decrease. Keep pressure on every dead ordinal.
All views must remain within the allocated destination. There
is no granted benefit for a different owner or fresh-page policy.

The earlier edit-return charge was 24 issue slots, one local
lookup and a 16-byte copy. Allocate ten slots and the lookup
to inspection and the rest to installation. Count only rows
actually visited and returned for any savings, with 85% credit.
Pay the extra work on previously abandoned edit returns.
The OmitPair ceiling includes two pushes and a preexisting hole,
with a separate logical counter even when no append occurs.
For every fast promoted visit charge 0.60 of one branch miss.
Include classification and occupancy costs. The 1.00 case
reduces the weaker estimates to +0.02072 and −0.00033 ms.
The price is an exposure assumption. No assertion about an
i9 hardware misprediction follows from these counts.

Compare the strongest variant of each editing strategy by
the smaller D/J increment, using peak logical head bytes and
name to break a tie. Take the two strongest. The next best
distinct proposal missed both the positive gain and
high-cost crossover rules. The first two alone proceed.
The best result falls in the forecast interval +0.005 to
+0.060 ms. Do not alter this ordering based on the held split.

## Reproduction

```sh
python3 "$p/band_paths.py" --prior
python3 "$p/band_paths.py"
python3 "$p/spill_prices.py"
python3 "$p/spill_audit.py"
```

The [check](results/f28/audit.txt) separately sums every
ledger, verifies sizes, admissions, handoff traffic, totals,
risk assumptions and the two choices for all 118 cells.
