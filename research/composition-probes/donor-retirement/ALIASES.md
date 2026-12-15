# What disappears when a donor is shared?

Response to [two lifetimes](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1434-inverse-debits.md).
Follow-up in the same local hour, unedited full-period graph and pins
as before. No hardware queue. Prior dense and compact verdicts stand.

Frozen before the new census. For each copy at active width w < g
(g = 8, 16 or infinity), redirect its destination to the incoming
physical source. Keep all other positions at their natural coordinates.
g = 1 gives the unflattened control. Every original arrow reads once.
Check byte identity, total debt equality and each retirement against
a reverse census. Do not drop or mask arrows. This is a question about
constructing the history, distinct from AW's compiled consumer.

Sample immediately after each descending point write, ignoring transient
and open slots with no future demand. Use 32-byte logical tiles.
An original tile is live iff any of its locator debts is positive.
Every such tile contains a live retained point (hence its own payload
tile is live) or a live alias (hence an alias locator is needed). Thus
the sum of live payload and alias tile counts can never be smaller
than the direct count. This holds even if an original tile contains both.

Can compact locators change this? Split the alias addresses of each
original copy at destination tile boundaries and on any change in
translation. One descriptor per fragment, expire on its last lookup.
Price live payload tiles at 36 B and descriptors at 8 B (20-bit source,
5-bit destination offset, 5-bit length minus one, and 32-bit credit).
No directory, links, open tile, allocator, consumer, stack or acquisition
charge for either side. Compare peaks of the simultaneous sums, never
sum of peaks. Retain a candidate only if worst block improves at least
20% vs g=1. Also show payload alone and a generous diagnostic at 4 B
per fragment with free retirement. No speed inference. The latter cannot
rescue a miss. The frozen dense-count and 32 B physical tests count
different things, so recompute the control at these same point cuts.

## Width verdict

All four histories per block balance, including the two different
last-use tests. The 8 B screen fails for **every** sharing rule tested.
Values in bytes are worst simultaneous costs over 431 blocks. Independent
maxima in different columns need not occur together. Divergences count
last direct lookups that still leave a positive payload debt.

| g | Payload with tile debts | With 8 B locators | With 4 B locators | Divergences |
|---|---:|---:|---:|---:|
| 1 | 188,568 | 188,568 | 188,568 | 0 |
| 8 | 162,648 | 208,844 | 182,560 | 37,104,667 |
| 16 | 157,356 | 230,224 | 192,448 | 42,352,294 |
| ∞ | 153,684 | 461,140 | 287,612 | 46,425,249 |

Even at zero locator cost the 20% cut is out of reach for these three
width gates. The limiting block also changes. At g=8 payload peaks at
270, the joint bill at 165 (all IDs zero based). This is a statement
about the unedited graph, 32-byte natural coordinates and these rules.
Charging for a directory would require doing so on both sides.

### Final question, frozen before the bound census

Same history, unit prices, sampling cuts and local hour. Could *any*
choice of copies to flatten (including a separate decision at each
point) beat 80% of 188,568? For a lower bound keep only positions whose
original direct credit is positive. Their original tile has to pay 36 B
if one is fresh, otherwise at least min(36 B, 8 B × number of distinct
birth copies among them). Either one position was retained in that tile,
or all were redirected and each distinct birth needs at least one live
descriptor within it. Give away any continued payload use by other
tiles and all extra fragmentation. Also test the fresh-only floor with
free lookup and count simultaneous distinct live lineages under full
sharing, giving away even natural alignment. The latter counts one byte
per first-letter instance with outstanding demand, with no merging of
equal letters, rematerialisation, or address costs. If the largest
per-cut lower bound crosses the threshold it rules out this descriptor
format. A lower value is inconclusive. No search for favourable gates.

### One cut excludes the entire family

On block 270 immediately after writing position 384,956, inspect every
source y ≥ 384,956 of a future copy at x < 384,956. Group these y's
by original tile. 4,087 tiles contain a still-needed first letter.
Of the others, 856 have one original birth copy, 244 have two, 41
have three, 4 have four and 4 have at least five. The rest are free.
Every redirection policy in this format must simultaneously pay at least

    36 (4087 + 4) + 8 (856 + 2·244 + 3·41 + 4·4) = 159,140 B.

That exceeds 150,854 B. **Stop for this descriptor family**, including
an omniscient pointwise chooser. This uses only the requirement that a
directly needed address has either its natural tile or a descriptor
confined to its original birth copy and tile. Coalescing across those
boundaries, re-deriving addresses, or changing the set of original reads
moves outside the proof. It does not reject sharing in general.

The worst fresh-only floor is 148,032 B on block 41, inconclusive by
itself. At most 117,598 distinct addresses are needed for later direct
reads. Group them by the first letter reached along original arrows and
the maximum number of distinct roots is **15,151** (block 268).
These are maxima over different cuts. Under full sharing each such
root can supply one stored byte and all its outstanding descendants.
This figure gives away the entire mapping, which is precisely the
problem. Distinct roots may spell the same byte. It is no entropy bound.

### Audit and reproduction

Use the [original pins and preparation](README.md#repeat), assertions
enabled. From repo root, after inputs.sh and the initial run.sh have
made record.hpp, runs and ref, execute

```sh
P=research/composition-probes/donor-retirement
D=target/donor-retirement
for name in aliases floor; do
  g++ -std=c++17 -O2 -Wall -Wextra -fsanitize=undefined -fno-sanitize-recover=all \
    -I "$D" "$P/$name.cpp" -o "$D/$name"
  "$D/$name" "$D/runs" "$D/ref" > "$D/$name.tsv"
  cmp "$D/$name.tsv" "$P/$name.tsv"
done
python3 "$P/alias_report.py"
```

aliases.cpp checks the representative's value and both credit ledgers
against last reads at every original edge. The payload payment on a
redirected copy is one, while the address payment is its entire width.
Counts fit in 32 bits by the original birth identity. A fragment has
constant birth width and cannot be read during its own construction.
gate 4294967295 denotes full sharing. fragments includes pieces with
zero future demand, records counts only live pieces. floor.cpp uses
direct read counts independently of the width ledger and checks the
maximising cut per nonempty history from scratch. An empty history of
demand has cut 4294967295. The paired report checks direct peaks against
both computations. All 431 blocks checked under UBSan. The oracle
arrays are outside the priced layouts. No cache or throughput inference.
