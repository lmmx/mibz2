# Changing only the live fields of a certified cut group

## Frozen control and scope

Use the horizon §2 checker unchanged as the source of group boundaries. At LIMIT 16 compare all scalar logical setters in the ordinary Rust elimination path with the minimum entry-to-exit changes on the same live nodes, sentinel included. Count links, strict width stores, and word-ID stores separately. A proper tie retires a node. A strict winner retains its prefix on both lists. Pop and opposite-list insertion must enter the trace before counting the final differences. Run the six admitted large-block IDs first and all 233 if available. Reject on any geometry, grammar-order or live-state mismatch.

The denominator is the pinned 667,574,083 inclusive induction instructions. The measured pop/insertion and extra-tie instruction ranges supply an optimistic ceiling on what can pay for discovery and link commit under replacement of those ranges alone. Count logical fields independently of packing. This trace makes no speed prediction, runs no paid constructor, and spends no workstation time.

## Answer for the exchange

The 721,153 multi-cut groups cover 2,500,277 cuts. On the shipped list representation, 9,084,320 live link fields differ across these groups. Scalar pop, insertion and tie removal write 18,651,098 link fields while processing those cuts. A scalar that already publishes only each individual cut's live changes needs 16,822,940 writes. Grouping therefore saves **7,738,620 further link-field updates** over that free one-cut control.

The pinned instruction receipt allocates 87,529,826 instructions to the multi-cut moves and tie regions. Saving 10% of inclusive induction leaves **20,772,417 instructions**, or **28.80 per multi-cut group**, for all discovery and link commit combined, if every instruction in those regions is replaced and all other costs stay fixed. For break-even the corresponding ceiling is 121.37 per multi-cut group. This is an optimistic account using supplied boundaries. There is no measured grouped kernel here.

## What the boundary has to publish

233 large blocks at LIMIT 16. The phase labels on the last two columns credit the final writer of a field. A pop, for example, can write a field that later gets overwritten by an opposite-list insertion.

| Multi-cut operation | Scalar setter calls | Changed live fields summed per cut | Changed live fields summed per group |
|---|---:|---:|---:|
| Pop loser on moving side | 5,000,554 | 4,998,836 | 1,768,730 |
| Insert loser after winner there | 10,001,108 | 8,174,668 | 4,924,710 |
| Additional removals on proper tie | 3,649,436 | 3,649,436 | 2,390,880 |
| Strict winner width | 1,587,918 | 1,587,918 | 780,566 |
| Loser word handle | 2,500,277 | 1,775,938 | 1,775,938 |

Of the 9,566,778 link writes elided against the original scalar setters, 6,432,135 are superseded by a later write to the same field, 1,500,323 are final writes to a retired node and 1,634,320 leave a live field equal to its entry value. A proper tie removes the winner from both lists, and 912,359 such ties occur inside multi-cut groups. The certificate reports 426,013 groups ending in a residual prefix. Each surviving strict-winner width and each opposite-list insertion is counted where its destination remains live and changed. A group may settle a previously shortened winner as a loser, so more width updates survive than there are residual prefixes. Word-handle writes give no extra cross-cut reduction here. The ordered grammar remains a separate obligation.

The remaining 168,693 singleton groups contain 74,513 proper ties and 94,180 residual prefixes. They account for 1,310,210 scalar link writes (1,159,406 changed live links). They contribute zero to the estimated instruction credit and can still impose discovery costs. Across the six admitted blocks, the 20,856 multi-cut groups cover 74,684 cuts, include 23,175 ties and end in 13,495 residual prefixes. Their 540,804 scalar link writes reduce to 258,878 live differences (494,364 if taken one cut at a time). There are another 4,665 singletons.

## Cost basis

The measured [instruction ranges](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/induction/README.md) cover 24 Ir per x-move (ties included) and 26 per y-move. The additional tie ranges cost 27,632,416 Ir on 986,872 ties, 28 per tie. Weighting 1,511,714 x-moves, 988,563 y-moves and 912,359 ties in multi-cut groups gives 87,529,826 Ir (13.11% of 667,574,083 inclusive). The old all-block and six-block range totals reconcile separately. At 10% the required whole-symbol credit rounds up to 66,757,409 Ir. Neither the superseded writes nor the live differences have a measured Ir-per-store price. The allowance grants the entire old covered ranges even where equivalent address, test or data movement work will recur. It excludes hypothetical gains elsewhere.

The trace replays the Rust ordinary path, including the sentinel's first and last links, using the scalar node numbering plus one. It logs six link setters per cut plus four per proper tie, one width setter per strict cut and one word setter per cut. Equal encoded handles follow from equal rule IDs and lengths under this replay. Fields on a retired node may retain any value since nodes are never recycled during elimination. The trace applies just the last changed value of every exit-live field to a second state and checks it against the sequential state. All live nodes and both orders are checked against the original scalar node vectors at the end. The original certificate also checks each scalar tail width, child ID, ordered rule and final peer coordinate. The optimistic count is the entry/exit Hamming distance with fixed scalar node identities and the same sentinel representation. Machine stores can pack or split fields. An alternate representation could have a different count.

## Reproduction

Baseline source tree b6560c7e3d57b0a22ffc5780517de39795de5735, initial freeze b3be72c0af1366f291ca0954c4bfb85fbbdcc321. Horizon certificate blob ce372326c8b485d890242c1379383a16c8660695 and Rust endpoint blob ecd1457c45ad05a03d768cfb4925b9bf7b4a3fc5. Inputs and large-block numbering follow the [horizon reproduction](../../../docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon/README.md). The original checker supplies group boundaries and independently verifies geometry. GCC 14.2.0, C++17 and Python 3.12.14, assertions on.

From the repository root:

~~~sh
git fetch origin refs/heads/bench-data
tmp=$(mktemp -d)
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -x -C "$tmp"
p=research/composition-probes/certified-group-link-delta
python3 "$p/run.py" --six "$tmp/windows/wikidata-20261019" > "$tmp/six.csv"
python3 "$p/check.py" "$tmp/six.csv"
python3 "$p/run.py" "$tmp/windows/wikidata-20261019" > "$tmp/all.csv"
cmp "$tmp/all.csv" "$p/blocks.csv"
python3 "$p/check.py" "$tmp/all.csv"
~~~

Per-block rows in blocks.csv use phase 0 pop, 1 insert, 2 extra tie, 3 width and 4 word. Group and cut counts repeat for each phase. Column x includes ties, residual counts the carried suffix-boundary prefix, per_cut grants scalar cuts the same last-write and liveness filter, and publish is the group-exit count. The six admitted block indices are 0, 2, 85, 143, 207 and 210. Input hash checks, block CRC checks and both stored instruction-receipt partitions run as part of reproduction.
