# Near-identical questions at programme entry: a replay of every investigation lease

Claim `programme-entry-question-overlap`. Decision rule frozen in the claim's `stop_test` before
this replay: a refusing guard is adopted only if it refuses the later acquisition of each recorded
collision and refuses no pair whose own records show different questions; otherwise the advisory
listing alone.

**Input.** All 162 `hold/<programme>--<slug>` leases on origin at master `f842fa96a5`
(`leases.json`, 2026-12-07T00:40Z), each with its recorded question, mechanisms, claim time and
expiry. For every acquisition, the leases live at its claim time are what it would have seen:
2,632 ordered pairs. Duplicates were labelled by reading the questions (`CLUSTERS` in
`replay.py`): 12 clusters, 22 ordered pairs. Three were recorded before (incident 5d70b8 and run
20dde1's lead doubles); one formed during this session (four peers entering the #2616 ledger fix
through `decoder-composition` and `explore` within 31 s); eight were unrecorded, including a
four-lease cluster on selective contraction with an Open fallback (2 December) and two pairs
acquired more than two hours apart.

**Measure.** Tokens of the question (and, separately, of slug plus mechanism ids), lower-cased,
split on non-alphanumerics, a short stop list, digits dropped and a four-suffix stem. Jaccard of
the two sets. Implemented once as `frontier.question_overlaps`; `replay.py` calls it.

**Refusing guard (question Jaccard >= t).**

| t | duplicate pairs refused | clusters caught | distinct pairs refused |
|---|---|---|---|
| 0.30 | 21/22 | 11/12 | 9 |
| 0.40 | 15/22 | 10/12 | 1 |
| 0.50 | 8/22 | 5/12 | 1 (two different PR dispositions, 42 s apart) |
| 0.51 | 7/22 | 5/12 | 0 |
| 0.52 | 6/22 | 4/12 | 0 (misses incident 5d70b8 at 0.519) |

Only t in (0.50, 0.519] meets the frozen rule's letter, a band 0.02 wide found after seeing the
data, catching 5 of 12 clusters. Paraphrase moves a pair across that band easily (the duplicate
range is 0.26 to 0.70). Not adopted.

**Advisory listing (question Jaccard >= 0.25 or name Jaccard >= 0.5).** All 12 clusters are
surfaced to the later acquirer; 25 of 2,610 distinct pairs are also listed; 0.29 listings per
acquisition, at most 3. Adopted: `claim PROGRAMME --investigation` still grants as before and then
lists similar live investigations in any programme, with holder, time and question, and the exact
`release` command if the question is the same. `table.tsv` holds every listed, duplicate or
>= 0.30 pair.

**Limits.** Labels are one reader's judgement from the recorded questions. The listing cannot
help two acquisitions in the same second (none in this set was under 7 s apart) and cannot make
a peer release; it makes the duplicate visible at the one moment it is cheapest to undo.
